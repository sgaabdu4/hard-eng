"""Old findings recorded at install or update, which each later PR shrinks by a tenth of the total."""

import json
import re
import subprocess
import sys
from collections import Counter
from collections.abc import Callable
from pathlib import Path

from gate_config import DEBT_FILE, SOURCE_FILE, WAITING_ASK, Gate, Group
from project_files import GIT_LISTING, read_project_file
from scan_findings import SEMGREP_FELL_BACK, SEMGREP_NO_SUMMARY

WORD_CHARACTER = re.compile(r"\w")
DIGIT_RUN = re.compile(r"\d+")
COUNTED_WORDS = re.compile(r"(?<!\w)N((?: \w+){1,2})")
WORD = re.compile(r"\w+")
SPACE_RUN = re.compile(r"[ \t]+")
TIME = re.compile(r"(?<!\w)N(?:\.N)?(?:ns|[µu]s|ms|s)(?!\w)")
RULE_FOLDER = re.compile(r"[\w.-]*hard-eng-rules\.")
CODE_FRAME = re.compile(r"[> ]*(?:N[ ]*)*[│|]")

SUMMARY = re.compile(r"\W*Some (?:errors|warnings) were emitted while running checks")
# Ruff's fix advice for a finding, and its count of fixes: they change with the code near an old finding.
RUFF_HINT = re.compile(
    r"help: |note: |- |N \+ |N (?:\w+ )?fix |\[\*\] N fixabl|No fixes available"
)
GATE_OUTPUT_LIMIT = 8000
DEBT_LINE = re.compile(r"(?m)^DEBT (\S+) @ (\S+):.*$")
# Failing tests, broken installs and leaked secrets are never old findings to keep.
NEVER = {"tests", "lockfiles", "secrets-files", "secrets-history"}
NEVER_FINDINGS = re.compile(
    r"next-frame-call-(?:javascript|dart)(?![\w-])|(?<![\w-])avoid_frame_deferral(?![\w-])"
)
# Rule headers about secrets and switched-off checks; the empty header is a setup step.
NEVER_RULES = frozenset({"HE-NO-SWITCH-OFF", "CI secret upload", ""})
PRS = 10
ADOPT = "`python3 .hooks/hard-eng.py adopt`"
DIGITS = "0123456789"
CONFLICT_MARKS = ("<<<<<<<", "=======", ">>>>>>>")
MISSING_SUITE = "HE-PERFORMANCE-SUITE"
SKIPPED_PERFORMANCE = "Performance tests must not be skipped"
PERFORMANCE_REPORTS = frozenset(
    {
        "performance-junit",
        "performance-dart",
        "performance-xcode",
        "performance-budget",
    }
)
ANSI = re.compile(r"\x1b\[[0-9;]*[A-Za-z]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)")
RUNNER_LINES = re.compile(
    r"^(warning: (The `UV_|`VIRTUAL_ENV=)|mise |(Downloading|Downloaded|Installed|Uninstalled"
    r"|Resolved|Prepared|Audited|Building|Built) )"
)


def osv_findings(path: Path) -> list[str]:
    report = json.loads(path.read_text())
    return [
        f"{item['package']['name']} {item['package']['version']} "
        + ",".join(
            sorted(vulnerability["id"] for vulnerability in item["vulnerabilities"])
        )
        for result in report["results"]
        for item in result["packages"]
        if item.get("vulnerabilities")
    ]


def semgrep_findings(path: Path) -> list[str]:
    report = json.loads(path.read_text())
    return [
        f"{result['check_id']} {result['path']} {result['extra'].get('lines', '')}"
        for result in report["results"]
    ]


def jscpd_findings(path: Path) -> list[str]:
    report = json.loads(path.read_text())
    return [
        f"{clone['firstFile']['name']} {clone['secondFile']['name']} {clone.get('fragment', '')}"
        for clone in report["duplicates"]
    ]


def deptry_findings(path: Path) -> list[str]:
    report = json.loads(path.read_text())
    return [
        f"{issue['error']['code']} {issue['module']} {issue['location']['file']}"
        for issue in report
    ]


# Report types whose findings live in the report file; findings of the others are in the output.
REPORT_FINDINGS: dict[str, Callable[[Path], list[str]]] = {
    "osv": osv_findings,
    "semgrep": semgrep_findings,
    "jscpd": jscpd_findings,
    "deptry": deptry_findings,
}
OUTPUT_REPORTS = {None, "import-linter", "performance-junit"}
# Dead-code reports name each finding's place; the record keeps those lines alone.
PLACED_REPORTS = frozenset({"fallow", "dart-decimate"})
OUTPUTS: dict[str, str] = {}
RAN: dict[str, bool] = {}
LATE: list[tuple[Path, str]] = []
AFTER_RUN: list[bool] = []
UNREADABLE = "unreadable report"


def remember(group: Group, gate: Gate, text: str) -> str:
    """Keep a gate's output for the debt comparison and pass it on."""
    key = f"{group['path']}/{gate['name']}"
    OUTPUTS[key] = f"{OUTPUTS.get(key, '')}\n{text}"
    return text


def unrecordable_performance(root: Path, group: Group, gate: Gate, output: str) -> bool:
    report = gate.get("report", {})
    report_type = report.get("type")
    if gate.get("role") != "performance" and report_type not in PERFORMANCE_REPORTS:
        return False
    if MISSING_SUITE in output or SKIPPED_PERFORMANCE in output:
        return True
    if not isinstance(report_type, str) or not (relative := report.get("path", "")):
        return False
    from performance_reports import has_skipped_performance_tests

    return has_skipped_performance_tests(root / group["path"] / relative, report_type)


def scan_unjudged(output: str) -> bool:
    return SEMGREP_FELL_BACK in output or SEMGREP_NO_SUMMARY in output


def unjudged(root: Path, group: Group, gate: Gate, output: str) -> bool:
    """A failure that says the check itself was not made in full; it is never an old finding to keep."""
    return scan_unjudged(output) or unrecordable_performance(root, group, gate, output)


def held(
    old: dict[str, Counter[str]] | None, key: str, output: str
) -> dict[str, Counter[str]]:
    """The recorded lines of a gate whose scan could not be judged in this run; they stay as they are."""
    if old is None or key not in old or not scan_unjudged(output):
        return {}
    return {key: Counter(dict(sorted(old[key].items())))}


def never_recorded(found: Counter[str]) -> int:
    """HE-HOT-PATH: the lines of zero-delay and next-frame findings, which are never old findings to keep."""
    return sum(count for line, count in found.items() if NEVER_FINDINGS.search(line))


def debtable(found: Counter[str], ruff: bool) -> Counter[str]:
    """The lines that may become debt: those the judge compares, but not the zero-delay and next-frame findings, which the check keeps refusing."""
    return Counter(
        {
            l: n
            for l, n in found.items()
            if not NEVER_FINDINGS.search(l) and not advice(neutral(l), ruff)
        }
    )


def recordable(gate: Gate) -> bool:
    kind = gate.get("report", {}).get("type")
    return gate.get("role") not in NEVER and (
        kind in REPORT_FINDINGS or kind in OUTPUT_REPORTS or kind in PLACED_REPORTS
    )


def placed_findings(kind: str, path: Path, directory: Path) -> Counter[str]:
    """A dead-code report's findings with their places in the neutral form; a failure the report does not explain is unreadable."""
    from fallow_report import finding_lines
    from scan_findings import decimate_findings

    found = (
        finding_lines(path, directory) if kind == "fallow" else decimate_findings(path)
    )
    return Counter(DIGIT_RUN.sub("N", line) for line in found) or Counter(
        {UNREADABLE: 1}
    )


def real_lines(root: Path, group: Group, gate: Gate, output: str) -> list[str]:
    report = gate.get("report", {})
    path = root / group["path"] / report.get("path", "")
    lines = output.splitlines()
    if report.get("stdout") is True and path.is_file():
        lines += path.read_text().splitlines()
    cleaned = [ANSI.sub("", line).replace(str(root), ".").strip() for line in lines]
    return [line for line in cleaned if line and not RUNNER_LINES.match(line)]


def stable_rules(line: str) -> str:
    """Semgrep names a rule from the folder of its rules file; the temp folder is no part of the rule."""
    return RULE_FOLDER.sub("agents.skills.he.semgrep.", line)


def fingerprints(root: Path, group: Group, gate: Gate, output: str) -> Counter[str]:
    """Output lines with line numbers, counts and the checkout path made neutral."""
    report = gate.get("report", {})
    path = root / group["path"] / report.get("path", "")
    if (kind := report.get("type")) in PLACED_REPORTS:
        return placed_findings(str(kind), path, root / group["path"])
    found: Counter[str] = Counter(
        DIGIT_RUN.sub("N", stable_rules(line))
        for line in real_lines(root, group, gate, output)
    )
    extract = REPORT_FINDINGS.get(str(report.get("type")))
    if extract is not None and path.is_file():
        try:
            found.update(map(stable_rules, extract(path)))
        except (ValueError, KeyError, TypeError, AttributeError):
            found[UNREADABLE] += 1
    return found


def neutral(line: str) -> str:
    """The line with the words after a count in one form, so 1 error and 2 errors match."""

    def singular(word: re.Match[str]) -> str:
        return word.group().removesuffix("s").removesuffix("e")

    return COUNTED_WORDS.sub(
        lambda counted: "N" + WORD.sub(singular, counted.group(1)),
        TIME.sub("Ntime", ANSI.sub("", stable_rules(SPACE_RUN.sub(" ", line)))),
    )


def real_forms(lines: list[str]) -> dict[str, list[str]]:
    forms: dict[str, list[str]] = {}
    for line in lines:
        forms.setdefault(neutral(DIGIT_RUN.sub("N", line)), []).append(line)
    return forms


def ruff_check(command: list[str]) -> int:
    """The place of the tool word in a `ruff check` command, or -1; only that command prints fix advice."""
    tool = next(
        (i for i, part in enumerate(command) if part.split("@")[0] == "ruff"), -1
    )
    return tool if tool >= 0 and command[tool + 1 : tool + 2] == ["check"] else -1


def without_fixes(command: list[str]) -> list[str]:
    """`fix = true` in ruff's settings makes `ruff check` rewrite files and exit 0."""
    tool = ruff_check(command)
    if tool < 0:
        return command
    return [*command[: tool + 2], "--no-fix", *command[tool + 2 :]]


def advice(form: str, ruff: bool) -> bool:
    """A code frame, summary or fix advice: output that shows a finding but is none."""
    found = CODE_FRAME.match(form) or SUMMARY.match(form)
    return bool(found or (ruff and RUFF_HINT.match(form)))


def by_form(lines: Counter[str], ruff: bool = False) -> Counter[str]:
    forms: Counter[str] = Counter()
    for line, count in lines.items():
        if not advice(form := neutral(line), ruff):
            forms[form] += count
    return forms


def still_found(old: Counter[str], current: Counter[str]) -> Counter[str]:
    """Recorded lines whose form the current run still has, in their recorded spelling."""
    available = by_form(current)
    kept: Counter[str] = Counter()
    for line, count in old.items():
        taken = min(count, available[neutral(line)])
        if taken:
            kept[line] = taken
            available[neutral(line)] -= taken
    return kept


class Record:
    """Recorded lines per gate and per rule, and one schedule per install or update: the lines it added and the PRs counted since."""

    def __init__(
        self,
        gates: dict[str, Counter[str]],
        rules: dict[str, Counter[str]],
        schedules: list[tuple[int, int]] | None = None,
        pending: bool = False,
    ) -> None:
        self.gates, self.rules, self.pending = gates, rules, pending
        self.schedules = [(self.lines(), 0)] if schedules is None else schedules

    def lines(self) -> int:
        return sum(
            found.total() for found in (*self.gates.values(), *self.rules.values())
        )

    def allowed(self) -> int:
        return sum(total * (PRS - prs) // PRS for total, prs in self.schedules)

    def counted(self) -> list[tuple[int, int]]:
        return [(total, min(PRS, prs + 1)) for total, prs in self.schedules]

    def text(self) -> str:
        tables = {
            name: {
                key: dict(sorted(found.items())) for key, found in sorted(table.items())
            }
            for name, table in (("gates", self.gates), ("rules", self.rules))
        }
        schedules = [{"total": total, "prs": prs} for total, prs in self.schedules]
        pending = {"pending": True} if self.pending else {}
        recorded = {"version": 1, **pending, "schedules": schedules, **tables}
        return json.dumps(recorded, indent=2) + "\n"


def counts(table: object) -> dict[str, Counter[str]] | None:
    if not isinstance(table, dict) or not all(
        isinstance(lines, dict)
        and all(type(count) is int and count > 0 for count in lines.values())
        for lines in table.values()
    ):
        return None
    return {key: Counter(lines) for key, lines in table.items()}


def schedule_list(value: object) -> list[tuple[int, int]] | None:
    if not isinstance(value, list):
        return None
    pairs = [
        (item.get("total"), item.get("prs")) for item in value if isinstance(item, dict)
    ]
    schedules = [
        (total, prs)
        for total, prs in pairs
        if type(total) is int and type(prs) is int and total >= 0 and 0 <= prs <= PRS
    ]
    return schedules if len(schedules) == len(value) else None


def parse(debt: object) -> Record:
    if isinstance(debt, dict) and debt.get("version") == 1:
        gates, rules = counts(debt.get("gates")), counts(debt.get("rules", {}))
        given, pending = debt.get("schedules"), debt.get("pending", False)
        schedules = None if given is None else schedule_list(given)
        if (
            gates is not None
            and rules is not None
            and (given is None or schedules or (pending is True and schedules == []))
            and type(pending) is bool
        ):
            return Record(gates, rules, schedules, pending)
    raise ValueError(
        f"{DEBT_FILE} must hold version 1, positive counts per gate and rule, "
        f"and schedules of a whole total and prs from 0 to {PRS}"
    )


def conflicted(root: Path) -> bool:
    path = root / DEBT_FILE
    return path.is_file() and any(
        line[:7] in CONFLICT_MARKS and line[7:8] in {"", " "}
        for line in path.read_text().splitlines()
    )


def load_record(root: Path) -> Record | None:
    path = root / DEBT_FILE
    if not path.is_file():
        return None
    try:
        return parse(read_project_file(path, root))
    except ValueError:
        if conflicted(root):
            raise ValueError(
                f"{DEBT_FILE} holds merge conflict marks; run {ADOPT} to rebuild it from the base, then `git add {DEBT_FILE}`"
            ) from None
        raise


def base_record(root: Path, base: str) -> Record | None:
    text = git_file(root, base, DEBT_FILE)
    return None if text is None else parse(json.loads(text))


def changed_gate_paths(root: Path, base: str) -> set[str] | None:
    """The packages whose recorded gate lines differ from the base; rule lines belong to no package."""
    try:
        before, current = base_record(root, base), load_record(root)
    except ValueError:
        return None
    empty: dict[str, Counter[str]] = {}
    old, new = (empty if r is None else r.gates for r in (before, current))
    return {
        key.rpartition("/")[0]
        for key in old.keys() | new.keys()
        if old.get(key) != new.get(key)
    }


def shared_names(root: Path, base: str, names: set[str]) -> set[str]:
    """The names that choose the shared checks: the debt record adds no gate unless a shared gate's lines changed."""
    paths = changed_gate_paths(root, base) if DEBT_FILE in names else None
    return names if paths is None or "." in paths else names - {DEBT_FILE}


def load(root: Path) -> dict[str, Counter[str]]:
    record = load_record(root)
    return {} if record is None else record.gates


def growth(new: Record, old: Record) -> dict[str, int]:
    """The lines per gate or rule that `new` holds beyond `old`."""
    grown: dict[str, int] = {}
    for name, table, before in (
        ("", new.gates, old.gates),
        ("rule ", new.rules, old.rules),
    ):
        for key, found in table.items():
            if more := (found - before.get(key, Counter())).total():
                grown[f"{name}{key}"] = more
    return grown


def no_change(root: Path, base: str) -> bool:
    """HEAD is the base itself and no tracked file other than the debt file changed, so there is no PR to count yet."""
    from plans import _git_output

    heads = _git_output(root, "rev-parse", "HEAD", f"{base}^{{commit}}").split()
    if len(set(heads)) > 1:
        return False
    names = _git_output(root, "diff", "--name-only", "--no-renames", "HEAD", "--")
    return all(name == DEBT_FILE for name in names.splitlines())


def update_change(root: Path, base: str) -> bool:
    """The change moves the installed Hard Eng revision, so it may record what the new release finds."""
    from update import recorded_revisions

    found = recorded_revisions(root, base)
    return found is not None and found[0] != found[1]


def print_new(
    new: Counter[str], recorded: Counter[str], spelling: dict[str, list[str]]
) -> None:
    """Lines of forms with no recorded line first, then the doubtful ones; 20 lines in all."""

    def ordered(forms: list[str]) -> list[str]:
        return sorted(
            (line for form in forms for line in spelling[form]),
            key=lambda line: not WORD_CHARACTER.search(line),
        )

    surely = ordered([form for form in new if not recorded[form]])
    doubtful = [form for form in new if recorded[form]]
    candidates = ordered(doubtful)
    lines = [f"  {line}" for line in surely[:20]]
    if candidates and len(lines) < 20:
        sure_new = sum(new[form] for form in doubtful)
        lines.append(
            f"  {sure_new} of these {len(candidates)} lines are new; the others are recorded:"
        )
        lines.append(
            "  The debt file has no line numbers. Run the tool of this check on the files of this change to find the new ones."
        )
        lines += [f"  {line}" for line in candidates[: 20 - len(surely)]]
    cut = len(surely) + len(candidates) - 20
    print("\n".join(lines + ([f"  {cut} more lines not shown"] if cut > 0 else [])))


def judge_later(root: Path, base: str) -> bool:
    """With no scaffold proof the check runs its gates first; the judge then takes the findings of the changed gates that run held."""
    RAN.clear()
    LATE[:] = [(root, base)]
    return False


def judging_job(shard: str | None) -> bool:
    """The one CI job of each layout that judges an update PR: the check with no --shard, else `rest`, which runs every gate but the sharded tests gates."""
    if shard is None:
        return True
    from ci_jobs import shard_scope

    return shard_scope(shard) == "rest"


def judged_late(
    adopt: Callable[..., int],
    failed: list[str],
    shard: str | None,
    root: Path,
    base: str | None,
) -> bool:
    """The deferred judge of this check's update PR, after its own run; the check reports its own failed gates."""
    asked = LATE[:]
    LATE.clear()
    if asked != [(root, base)]:
        return False
    kept = list(failed)
    AFTER_RUN.append(shard == "rest")
    try:
        return bool(adopt(judged=base))
    finally:
        AFTER_RUN.clear()
        failed[:] = kept


def judge(root: Path, group: Group, gate: Gate, failed: bool, output: str) -> bool:
    """A gate with debt fails only on findings beyond it, or when listed ones are fixed."""
    RAN[key := f"{group['path']}/{gate['name']}"] = failed
    debt = load(root).get(key)
    if debt is None or gate.get("role") in NEVER or unjudged(root, group, gate, output):
        return failed
    current = fingerprints(root, group, gate, output) if failed else Counter()
    if timers := never_recorded(current):
        print(
            f"FAIL {gate['name']} @ {group['path']}: {timers} zero-delay or next-frame calls are never recorded as old findings; fix each as its message says"
        )
        return True
    ruff = ruff_check(gate["command"]) >= 0
    old = by_form(debt, ruff)
    if new := by_form(current, ruff) - old:
        print(f"FAIL {gate['name']} @ {group['path']}: findings beyond {DEBT_FILE}:")
        spelling = {neutral(line): [line] for line in current}
        spelling.update(real_forms(real_lines(root, group, gate, output)))
        print_new(new, old, spelling)
        return True
    if fixed := old - by_form(current, ruff):
        print(
            f"FAIL {gate['name']} @ {group['path']}: {fixed.total()} recorded lines are fixed; run "
            f"`python3 .hooks/hard-eng.py adopt` to drop them from {DEBT_FILE}"
        )
        return True
    print(
        f"DEBT {gate['name']} @ {group['path']}: the failure above holds only the "
        f"{debt.total()} lines recorded in {DEBT_FILE}; no new finding"
    )
    return False


def worktree(root: Path) -> bytes:
    """Tracked changes plus untracked, unignored file contents."""
    untracked = subprocess.check_output(
        [*GIT_LISTING, "ls-files", "--others", "--exclude-standard", "-z"], cwd=root
    ).split(b"\0")
    files = [root / name.decode() for name in untracked if name]
    return subprocess.check_output(["git", "diff"], cwd=root) + b"".join(
        bytes(path) + path.read_bytes() for path in files if path.is_file()
    )


def counted_change(root: Path, base: str | None) -> Record | None:
    """The base's record when this change is an ordinary PR that counts toward the schedule."""
    before = None if base is None else base_record(root, base)
    if before is None or base is None or update_change(root, base):
        return None
    return before


def settled_run(root: Path, run: Callable[[], object]) -> None:
    """Run the gates; when they fixed files, record what the fixed code still fails with. A counted PR whose record holds no gate line runs none, since it can add none."""
    base = refuse_new_debt(root, None)
    before = counted_change(root, base)
    current = before if conflicted(root) else load_record(root)
    if current is not None and not current.gates and before:
        return
    before = worktree(root)
    run()
    if worktree(root) != before:
        OUTPUTS.clear()
        run()


def recorded_gates(
    root: Path,
    groups: list[Group],
    failed: set[str],
    outputs: dict[str, str],
    old: dict[str, Counter[str]] | None,
) -> tuple[dict[str, Counter[str]], list[str], Counter[str]]:
    """The gate lines to record, the gates that cannot be recorded, and the new lines left out per gate."""
    gates: dict[str, Counter[str]] = {}
    refused = []
    left_out: Counter[str] = Counter()
    for group in groups:
        for gate in group["checks"]:
            key = f"{group['path']}/{gate['name']}"
            if key not in failed:
                continue
            found = fingerprints(root, group, gate, outputs.get(key, ""))
            ruff = ruff_check(gate["command"]) >= 0
            current = debtable(found, ruff)
            if (
                not recordable(gate)
                or not current
                or UNREADABLE in current
                or unjudged(root, group, gate, outputs.get(key, ""))
            ):
                refused.append(key)
                gates.update(held(old, key, outputs.get(key, "")))
                continue
            left_out[key] = never_recorded(found)
            if old is not None:
                kept = still_found(old.get(key, Counter()), current)
                left_out[key] += (by_form(current, ruff) - by_form(kept, ruff)).total()
                current = kept
            if not left_out[key]:
                del left_out[key]
            if current:
                gates[key] = current
    return gates, refused, left_out


def record(
    root: Path,
    groups: list[Group],
    failed: set[str],
    outputs: dict[str, str],
    ran: list[Group] | None = None,
) -> int:
    """An install, an update or the first PR after an update records what it finds; another PR only drops lines that are gone and counts itself."""
    from plans import default_branch_point

    base = default_branch_point(root)
    before = None if base is None else base_record(root, base)
    updating = base is not None and update_change(root, base)
    head = before if conflicted(root) else load_record(root)
    limit = None if head is None or updating else head
    new, refused, left_out = derived(
        root,
        base,
        (groups, groups if ran is None else ran),
        (failed, outputs),
        head,
        limit,
    )
    if refused and head is None:
        print(
            f"These checks must pass before adoption; fix them first: {', '.join(refused)}"
        )
        return 1
    new.schedules = recorded_schedules(root, base, new, before, head, updating)
    if base is None and head is not None:
        print(f"No base branch was found, so this PR is not counted in {DEBT_FILE}.")
    return written(root, new, +left_out)


def derived(
    root: Path,
    base: str | None,
    run: tuple[list[Group], list[Group]],
    found: tuple[set[str], dict[str, str]],
    head: Record | None,
    limit: Record | None,
    scan_rules: bool = True,
) -> tuple[Record, list[str], Counter[str]]:
    """The lines `adopt` records on this tree; an update keeps the head's lines of each gate it did not run or cannot record."""
    from debt_rules import known_rule_lines

    groups, ran = run
    gates, refused, left_out = recorded_gates(
        root, groups, *found, None if limit is None else limit.gates
    )
    if refused and head is None:
        return Record(gates, {}), refused, left_out
    if head is not None and limit is None:
        for key in [*refused, *(gate_keys(groups) - gate_keys(ran))]:
            gates.update({key: head.gates[key]} if key in head.gates else {})
    rules = known_rule_lines(root, base, limit, left_out) if scan_rules else {}
    return Record(gates, rules), refused, left_out


def gate_keys(groups: list[Group]) -> set[str]:
    return {
        f"{group['path']}/{gate['name']}"
        for group in groups
        for gate in group["checks"]
    }


def recorded_schedules(
    root: Path,
    base: str | None,
    new: Record,
    before: Record | None,
    head: Record | None,
    updating: bool,
) -> list[tuple[int, int]]:
    """The schedules `adopt` writes: an update or the PR that records a waiting mark keeps each and starts one for its lines; another PR counts itself."""
    if before is not None and base is not None and (updating or before.pending):
        if not updating or no_change(root, base) or sole_update(root, base):
            return added_schedule(new, before)
        added = sum(growth(new, before).values())
        return counted_schedules(head or new, before, True, added)[0]
    if before is not None and base is not None and no_change(root, base):
        return before.schedules
    if before is not None:
        return before.counted()
    if head is not None and head.pending:
        return added_schedule(new, head)
    if base is None and head is not None:
        return head.schedules
    return new.schedules


def added_schedule(new: Record, before: Record) -> list[tuple[int, int]]:
    """An update keeps the running schedules and starts one for the lines it adds."""
    added = sum(growth(new, before).values())
    return before.schedules + ([(added, 0)] if added else [])


def written(root: Path, new: Record, left_out: Counter[str]) -> int:
    path = root / DEBT_FILE
    if not new.lines():
        path.unlink(missing_ok=True)
        print(f"No old findings are left; {DEBT_FILE} is removed.")
    else:
        path.write_text(new.text())
        allowed = new.allowed()
        print(
            f"Recorded {new.lines()} old findings in {DEBT_FILE}; at most {allowed} may stay after this PR."
        )
        if new.lines() > allowed:
            print(f"Fix {new.lines() - allowed} more of them in this PR.")
    if left_out:
        print(
            f"Did not record {left_out.total()} new findings in {', '.join(left_out)}; "
            "`check` fails until they are fixed."
        )
    return 0


def updated_debt(root: Path, changes: dict[str, str]) -> None:
    """A Hard Eng update marks the record as waiting for `adopt` and keeps its lines and schedules; the scan of old findings runs in `adopt`, which has no time limit."""
    try:
        old = json.loads((root / SOURCE_FILE).read_text()).get("revision")
        new = json.loads(changes[SOURCE_FILE]).get("revision")
    except (OSError, ValueError, KeyError, AttributeError):
        return
    if not isinstance(old, str) or not isinstance(new, str) or old == new:
        return
    before = load_record(root) or Record({}, {}, [])
    changes[DEBT_FILE] = Record(
        before.gates, before.rules, before.schedules, True
    ).text()


def git_file(root: Path, base: str, name: str) -> str | None:
    from plans import _git_output

    try:
        return _git_output(root, "show", f"{base}:{name}")
    except subprocess.CalledProcessError:
        return None


def local_base_branch(root: Path) -> str:
    """The local branch that `default_branch_point` took the base from; empty when it is not a local branch."""
    from plans import _git_output, release_references

    for reference in release_references(root):
        try:
            _git_output(root, "merge-base", "HEAD", reference)
        except (subprocess.CalledProcessError, OSError):
            continue
        try:
            _git_output(root, "rev-parse", "--verify", "-q", f"refs/heads/{reference}")
        except (subprocess.CalledProcessError, OSError):
            return ""
        return reference
    return ""


def lone_install_step(root: Path, base: str) -> str:
    """The step that lets `adopt` pass when a local base branch that no remote holds is the install commit."""
    from plans import _git_output

    if (
        _git_output(root, "rev-parse", "HEAD").strip() != base
        or git_file(root, "HEAD~1", SOURCE_FILE) is not None
        or not (target := local_base_branch(root))
        or _git_output(root, "for-each-ref", f"refs/remotes/*/{target}").strip()
    ):
        return ""
    start = f"; the base branch `{target}` is not on a remote yet, so the install commit is the base"
    if _git_output(root, "rev-list", "--parents", "-n1", "HEAD").split()[1:]:
        undo = "git reset --soft HEAD~1"
    elif _git_output(root, "branch", "--show-current").strip() == target:
        undo = "git update-ref -d HEAD"
    else:
        moved = _git_output(root, "branch", "--show-current").strip()
        after = (
            f"; after the commit move your branch with `git branch -f {moved} {target}`"
            if moved
            else ""
        )
        return f"{start} and holds only the install commit: switch to `{target}`, then run `adopt` again for the next step{after}"
    return f"{start}: run `{undo}`, then `adopt`, then commit the install and the debt file together"


def refuse_new_debt(root: Path, base: str | None) -> str | None:
    """HE-DEBT-SHRINK-ONLY: only a change that installs or updates Hard Eng can add the debt file."""
    from plans import default_branch_point

    given = base is not None
    base = base or default_branch_point(root)
    if (
        base is not None
        and git_file(root, base, DEBT_FILE) is None
        and git_file(root, base, SOURCE_FILE) is not None
        and not update_change(root, base)
    ):
        raise ValueError(
            f"HE-DEBT-SHRINK-ONLY: only the change that installs or updates Hard Eng can add {DEBT_FILE}; repair the findings that `check` prints instead"
            + ("" if given else lone_install_step(root, base))
        )
    return base


def sole_update(root: Path, base: str) -> bool:
    """The committed change holds the Hard Eng update and nothing else, so it counts no PR; a file a gate rewrote in the tree is no part of it."""
    from local_edits import setup_may_write
    from plans import _git_output
    from update import maybe_installed

    names = _git_output(root, "diff", "--name-only", "--no-renames", base, "HEAD", "--")
    return all(
        name == DEBT_FILE or maybe_installed(name) or setup_may_write(name)
        for name in names.splitlines()
    )


def judged_update(root: Path, base: str) -> bool:
    """The change holds only a Hard Eng update, so CI derives its debt record again."""
    return update_change(root, base) and sole_update(root, base)


def counted_schedules(
    current: Record, before: Record, updating: bool, added: int
) -> tuple[list[tuple[int, int]], bool]:
    """The schedules this change must hold, and whether it holds them: each base schedule counted once more, plus those an update in the change started."""
    n = len(before.schedules)
    expected, old, new = before.counted(), current.schedules[:n], current.schedules[n:]
    kept = len(old) == n and all(
        total == want and prs >= least
        for (total, prs), (want, least) in zip(old, expected, strict=True)
    )
    started = sum(total for total, _ in new) >= added if updating else not new
    if not kept or not started:
        return (old if kept else expected) + (
            [(added, 0)] if updating and added else []
        ), False
    return old + new, True


def schedule_problems(
    current: Record, before: Record, updating: bool = False, added: int = 0
) -> list[str]:
    """A counted PR leaves at most each schedule's lines less a tenth for each PR counted since that schedule started."""
    schedules, kept = counted_schedules(current, before, updating, added)
    allowed, count = Record({}, {}, schedules).allowed(), current.lines()
    if count > allowed:
        return [
            f"HE-DEBT-SHRINK-ONLY: this PR must bring {DEBT_FILE} to at most {allowed} lines, a tenth fewer of each schedule's lines; it holds {count}. Fix {count - allowed} more recorded findings, then run {ADOPT}"
        ]
    if not kept:
        return [
            f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} does not count this PR; run {ADOPT} to drop the fixed lines and count it"
        ]
    return []


class RuleFindings(ValueError):
    """Rule findings of a change, with the changed paths that the check still needs."""

    def __init__(self, message: str, changed: set[str]) -> None:
        super().__init__(message)
        self.changed = changed


def checked_rules(
    root: Path, base: str | None, screens: bool, quick: bool, stage: str | None
) -> tuple[set[str], list[str]]:
    """#1074: in the full check, rule findings and debt problems wait until the gates have run; only an unreadable gate or debt file, a bad base and a waiting mark stop first. The quick check stops at once."""
    from comments import validate_rules

    if quick:
        require_shrink(root, base, full=False)
        return validate_rules(root, base, screens, full=False, stage=stage), []
    refused = shrink_problems(root, base, True)
    if WAITING_ASK in refused:
        raise ValueError("\n".join(refused))
    try:
        changed = validate_rules(root, base, screens, full=True, stage=stage)
    except RuleFindings as found:
        return found.changed, [*refused, str(found)]
    return changed, refused


def refused_at_end(refused: list[str]) -> bool:
    for message in refused:
        print(f"Hard Eng: {message}", file=sys.stderr, flush=True)
    return bool(refused)


def require_shrink(root: Path, base: str | None, full: bool = True) -> None:
    if problems := shrink_problems(root, base, full):
        raise ValueError("\n".join(problems))


def new_file_problems(root: Path, base: str | None, current: Record) -> list[str]:
    """A new file holds one schedule of all its lines; a release PR that carries the update and counted PRs only keeps its share."""
    if base is None or current.pending or current.schedules == [(current.lines(), 0)]:
        return []
    if not sole_update(root, base):
        if (count := current.lines()) <= (allowed := current.allowed()):
            return []
        return [
            f"HE-DEBT-SHRINK-ONLY: this PR must bring {DEBT_FILE} to at most {allowed} lines; it holds {count}. Fix {count - allowed} more recorded findings, then run {ADOPT}"
        ]
    return [
        f"HE-DEBT-SHRINK-ONLY: a new {DEBT_FILE} starts with one schedule of its {current.lines()} lines and prs 0; run {ADOPT}"
    ]


def waiting_problems(
    root: Path, base: str, current: Record, before: Record | None
) -> list[str] | None:
    """An ordinary change that holds or records a waiting mark: it asks for `adopt`, then owes nothing; None when no mark is involved."""
    if current.pending:
        if before is None or not before.pending:
            return [
                f"HE-DEBT-SHRINK-ONLY: only a Hard Eng update marks {DEBT_FILE} as waiting; run {ADOPT}"
            ]
        if no_change(root, base):
            return []
        return [WAITING_ASK]
    if before is None or not before.pending:
        return None
    grown_gates = [key for key in growth(current, before) if key[:5] != "rule "]
    if not grown_gates and current.schedules == added_schedule(current, before):
        return []
    return [
        f"HE-DEBT-SHRINK-ONLY: the PR that records a waiting {DEBT_FILE} keeps each schedule and starts one for the lines it adds; run {ADOPT}"
    ]


def update_problems(
    root: Path, base: str, current: Record, before: Record, full: bool
) -> list[str]:
    """A change that carries a Hard Eng update keeps each schedule and starts one for its lines; with counted PRs in it, the full check holds those."""
    if current.schedules == added_schedule(current, before):
        return []
    added = sum(growth(current, before).values())
    if not sole_update(root, base):
        return schedule_problems(current, before, True, added) if full else []
    return [
        f"HE-DEBT-SHRINK-ONLY: a Hard Eng update keeps each schedule and starts one for the {added} lines it adds to {DEBT_FILE}; run {ADOPT}"
    ]


def shrink_problems(root: Path, base: str | None, full: bool) -> list[str]:
    """HE-DEBT-SHRINK-ONLY: only an install or update adds lines; the full check also holds each PR to the schedules."""
    current = load_record(root)
    if current is None:
        return []
    try:
        base = refuse_new_debt(root, base)
    except ValueError as error:
        return [str(error)]
    before = None if base is None else base_record(root, base)
    updating = base is not None and update_change(root, base)
    if base is not None and not updating:
        found = waiting_problems(root, base, current, before)
        if found is not None:
            return found
    if before is None or base is None:
        return new_file_problems(root, base, current)
    grown = growth(current, before)
    if not grown and not (full and schedule_problems(current, before)):
        return []
    if not grown and no_change(root, base):
        return []
    if updating:
        return update_problems(root, base, current, before, full)
    if grown:
        return [
            f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} grew for {', '.join(sorted(grown))}; repair the new findings instead"
        ]
    return schedule_problems(current, before)


def bounded(text: str, *, tail: bool = False) -> str:
    if len(text := ANSI.sub("", text)) <= GATE_OUTPUT_LIMIT:
        return text
    note = "\n[gate output cut; rerun check for the full log]\n"
    return note + text[-GATE_OUTPUT_LIMIT:] if tail else text[:GATE_OUTPUT_LIMIT] + note


def keep_debt_lines(shown: str, log: str) -> str:
    """Put each DEBT line of the log right after the FAIL line of its gate, where shown has it."""
    for note in DEBT_LINE.finditer(log):
        failed = re.search(
            rf"(?m)^FAIL {re.escape(note[1])} \(exit \d+;[^\n]* @ {re.escape(note[2])}(?!\S)[^\n]*\n",
            shown,
        )
        if failed:
            shown = shown[: failed.end()] + note[0] + "\n" + shown[failed.end() :]
    return shown
