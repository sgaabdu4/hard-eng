"""The debt record a Hard Eng update carries: which gates the release changed, and whether the update PR holds exactly what a fresh scan finds."""

import ast
import subprocess
from collections import Counter
from pathlib import Path, PurePosixPath

from ci_jobs import NO_LANGUAGES, LanguageFilter, language_groups
from command_words import tool_name
from debt import (
    ADOPT,
    AFTER_RUN,
    Record,
    added_schedule,
    base_record,
    conflicted,
    git_file,
    growth,
    load_record,
)
from gate_config import (
    DEBT_FILE,
    SOURCE_FILE,
    WAITING_HEAD,
    Gate,
    Group,
    config_groups,
    parse_config,
)

UPDATE_ADOPT = f"{ADOPT[:-1]} --update`"


def pins(text: str | None) -> dict[str, str]:
    """The tool pins of a `tool_setup.py` text, read without running it."""
    for node in ast.parse(text or "").body:
        if (
            isinstance(node, ast.AnnAssign)
            and isinstance(node.target, ast.Name)
            and node.target.id == "TOOL_VERSIONS"
            and node.value is not None
        ):
            return ast.literal_eval(node.value)
    return {}


def gate_table(text: str | None) -> dict[str, tuple[str, Gate]]:
    if not text:
        return {}
    groups = config_groups(parse_config(text, require_impact_review=False))
    return {
        f"{group['path']}/{gate['name']}": (group["path"], gate)
        for group in groups
        for gate in group["checks"]
    }


DART_ANALYZERS = (
    ("dart", "analyze"),
    ("flutter", "analyze"),
    ("dart", "run", "custom_lint"),
    ("flutter", "pub", "run", "custom_lint"),
)
SHELLS = frozenset({"sh", "bash", "zsh", "dash"})
WRAPPERS = frozenset({"env", "exec", "command", "fvm", "time"})


def _matches_analyzer(words: list[str]) -> bool:
    at = 0
    while at < len(words):
        word = words[at]
        if "=" in word and not word.startswith("-"):
            at += 1
            continue
        if tool_name(word) in WRAPPERS:
            at += 1
            while at < len(words) and words[at].startswith("-"):
                at += 1
            continue
        break
    if at >= len(words):
        return False
    exe = tool_name(words[at])
    if exe not in {"dart", "flutter"}:
        return False
    sub = [exe, *(w for w in words[at + 1 :] if not w.startswith("-"))]
    return any(tuple(sub[: len(pair)]) == pair for pair in DART_ANALYZERS)


def _shell_script(words: list[str]) -> str | None:
    at = 0
    while at < len(words) and (
        ("=" in words[at] and not words[at].startswith("-"))
        or tool_name(words[at]) in WRAPPERS
    ):
        at += 1
    if at >= len(words) or tool_name(words[at]) not in SHELLS:
        return None
    for idx in range(at + 1, len(words) - 1):
        flag = words[idx]
        if flag == "--":
            return None
        if flag.startswith("-") and not flag.startswith("--") and "c" in flag[1:]:
            return words[idx + 1]
    return None


def _dart_analyze(gate: Gate) -> bool:
    words = gate["command"]
    if _matches_analyzer(words):
        return True
    if (script := _shell_script(words)) is None:
        return False
    from contextlib import suppress

    from command_guard import shell_segments
    from workflow_shell import logical_shell_lines

    for _, line, _ in logical_shell_lines(script):
        with suppress(ValueError):
            if any(_matches_analyzer(part) for part in shell_segments(line)):
                return True
    return False


def changed(gate: Gate, moved: set[str], files: set[str], package: str = ".") -> bool:
    """The gate names a tool whose pin moved, also behind a launcher script, or a file or folder the release changed; a security gate also reads the folder of the Semgrep rules that `hot_paths.semgrep_options` adds, and a Dart or Flutter analysis gate reads `analysis_options.yaml` at its package or any ancestor folder."""
    from hot_paths import SEMGREP_FOLDER

    if {tool_name(word) for word in gate["command"]} & moved:
        return True
    pkg = PurePosixPath(package)
    options = {
        (folder / "analysis_options.yaml").as_posix() for folder in (pkg, *pkg.parents)
    }
    if options & files and _dart_analyze(gate):
        return True
    named = {part for word in gate["command"] for part in word.split("=")}
    if gate.get("role") == "security":
        named.add(SEMGREP_FOLDER)
    return any(
        name in named
        or any(f"{name}/".startswith(f"{word}/") for word in named - {"."})
        for name in files
    )


def changed_gate_keys(
    root: Path, base: str, written: set[str] | None = None
) -> set[str]:
    """The gates whose entry, tool pin or named configuration this release changed: only these may add recorded lines at an update. Given `written`, the names the release wrote in a change that also holds the project's own work, only those names count."""
    entries = written is None or "hard-eng.gates.json" in written
    tools = written is None or ".hooks/tool_setup.py" in written
    old = gate_table(git_file(root, base, "hard-eng.gates.json"))
    new = gate_table((root / "hard-eng.gates.json").read_text())
    before = pins(git_file(root, base, ".hooks/tool_setup.py") if tools else None)
    after = pins((root / ".hooks/tool_setup.py").read_text() if tools else None)
    moved = {
        tool
        for tool in before.keys() | after.keys()
        if before.get(tool) != after.get(tool)
    }
    files = written
    if files is None:
        files = set(
            subprocess.check_output(
                ["git", "diff", "--name-only", base, "--"], cwd=root, text=True
            ).splitlines()
        )
    return {
        key
        for key, (package, gate) in new.items()
        if (entries and (old.get(key) or (None, None))[1] != gate)
        or changed(gate, moved, files, package)
    }


def marked_update(root: Path, base: str) -> str | None:
    """The first update commit of the change when it left the waiting mark: the one-time hop, whose `adopt` records rule lines only."""
    span = base + "..HEAD"
    first = subprocess.run(
        ["git", "log", "--reverse", "--format=%H", span, "--", SOURCE_FILE],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.split()[:1]
    record = git_file(root, first[0], DEBT_FILE) if first else None
    if not (record and record.startswith(WAITING_HEAD)):
        return None
    later = first[0] + "..HEAD"
    for commit in subprocess.run(
        ["git", "log", "--reverse", "--format=%H", later, "--", DEBT_FILE],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.split():
        text = git_file(root, commit, DEBT_FILE)
        if text is None or not text.startswith(WAITING_HEAD):
            # The hop's plain `adopt` never adds a gate line; `adopt --update` does.
            cleared = base_record(root, commit) or Record({}, {}, [])
            before = base_record(root, commit + "^") or Record({}, {}, [])
            grown = growth(cleared, before)
            return (
                None if any(not key.startswith("rule ") for key in grown) else first[0]
            )
    return first[0]


def update_run(
    root: Path,
    groups: list[Group],
    judged: str | None = None,
    languages: LanguageFilter = NO_LANGUAGES,
) -> list[Group]:
    """The changed gates and the gates that feed them, with the dependency install and codegen of each package first, after the update PR check leaves out freshness; none without a base, and none when CI judges a waiting record."""
    from dependency_graph import reachable
    from gate_schedule import feeds
    from plans import default_branch_point
    from process_group import INSTALL_ROLES, _package_prereq
    from update_gates import without_freshness_for_update

    current = None if conflicted(root) else load_record(root)
    waiting = current is not None and current.pending
    base = judged or default_branch_point(root)
    if base is None or (judged and waiting):
        return []
    changed = changed_gate_keys(
        root, (None if waiting else marked_update(root, base)) or base
    )
    if not changed:
        return []
    groups = without_freshness_for_update(root, base, groups)
    links = reachable([group for group in groups if "depends_on" in group])
    every = [(group, gate) for group in groups for gate in group["checks"]]
    waiting = [
        item for item in every if f"{item[0]['path']}/{item[1]['name']}" in changed
    ]
    chosen: set[tuple[int, int]] = set()
    while waiting:
        later = waiting.pop()
        chosen.add((id(later[0]), id(later[1])))
        waiting += [
            item
            for item in every
            if (id(item[0]), id(item[1])) not in chosen and feeds(item, later, links)
        ]
    selected = [
        (group, gate, PurePosixPath(group["path"]), links.get(group["path"], set()))
        for group in groups
        for gate in group["checks"]
        if (id(group), id(gate)) in chosen
    ]
    kept: list[Group] = []
    for group in groups:
        checks = [gate for gate in group["checks"] if (id(group), id(gate)) in chosen]
        if checks:
            lead = [
                *[g for g in group["checks"] if g.get("role") == "lockfiles"],
                *[g for g in group["checks"] if g.get("role") == "generated"],
            ]
            lead_ids = {id(gate) for gate in lead}
            kept.append(
                {
                    **group,
                    "checks": [*lead, *[g for g in checks if id(g) not in lead_ids]],
                }
            )
            continue
        prereqs = [
            gate
            for gate in group["checks"]
            if gate.get("role") in INSTALL_ROLES
            and any(
                _package_prereq(gate, group, hit_g, hit_c, home, deps)
                for hit_g, hit_c, home, deps in selected
            )
        ]
        if prereqs:
            ordered = [
                *[g for g in prereqs if g.get("role") == "lockfiles"],
                *[g for g in prereqs if g.get("role") != "lockfiles"],
            ]
            kept.append({**group, "checks": ordered})
    kept = _order_kept(kept, links)
    if AFTER_RUN and AFTER_RUN[0]:
        from shards import shard_groups

        kept = shard_groups(kept, "rest")
    return language_groups(kept, languages, groups)


def _order_kept(kept: list[Group], links: dict[str, set[str]]) -> list[Group]:
    ordered: list[Group] = []
    seen: set[int] = set()
    visiting: set[int] = set()

    def visit(idx: int) -> None:
        if idx in seen or idx in visiting:
            return
        visiting.add(idx)
        group = kept[idx]
        path, folder = group["path"], PurePosixPath(group["path"])
        deps = links.get(path, ())
        for other_idx, other in enumerate(kept):
            if other_idx == idx:
                continue
            other_path = other["path"]
            if (
                other_path in deps
                and PurePosixPath(other_path) in folder.parents
                and any(g.get("role") == "generated" for g in other["checks"])
            ):
                visit(other_idx)
        visiting.remove(idx)
        seen.add(idx)
        ordered.append(group)

    for idx in range(len(kept)):
        visit(idx)
    return ordered


def unrun(run: list[Group]) -> list[Group]:
    """The gates a deferred judge still runs: the check's own run already ran the others."""
    from debt import RAN
    from process_group import _package_prereq

    if not AFTER_RUN:
        return run
    pending = [
        (
            group,
            [g for g in group["checks"] if f"{group['path']}/{g['name']}" not in RAN],
        )
        for group in run
    ]
    active = [
        (group, gate, PurePosixPath(group["path"]))
        for group, checks in pending
        for gate in checks
        if gate.get("role") != "lockfiles"
    ]
    left: list[Group] = []
    for group, checks in pending:
        if any(gate.get("role") != "lockfiles" for gate in checks) or any(
            _package_prereq(gate, group, hit_g, hit_c, home, set())
            for gate in checks
            for hit_g, hit_c, home in active
            if id(group) != id(hit_g)
        ):
            left.append({**group, "checks": checks})
    return left


def flat(record: Record) -> Counter[tuple[str, str, str]]:
    return Counter(
        {
            (name, key, line): count
            for name, table in (("gates", record.gates), ("rules", record.rules))
            for key, found in table.items()
            for line, count in found.items()
        }
    )


def kept_and_started(
    current: Record, fresh: Record, start: Record, hop: str | None
) -> bool:
    """An update keeps each schedule and starts one for the lines it adds; in a hop range the hop's `adopt` and each later update start their own."""
    if hop is None:
        return current.schedules == fresh.schedules
    n = len(start.schedules)
    new = current.schedules[n:]
    return (
        current.schedules[:n] == start.schedules
        and all(total and not prs for total, prs in new)
        and sum(total for total, _ in new) == sum(growth(fresh, start).values())
    )


def _join_diff(
    current: Record, fresh: Record, ran: list[Group], only: bool
) -> tuple[int, int]:
    """Extra and missing finding counts across the gates `ran` and (unless `only`) rules, compared in neutral form."""
    from debt import by_form, ruff_check
    from debt_rules import rule_form

    extra = missing = 0
    for group in ran:
        for gate in group["checks"]:
            key = f"{group['path']}/{gate['name']}"
            ruff = ruff_check(gate["command"]) >= 0
            cur = by_form(current.gates.get(key, Counter()), ruff)
            now = by_form(fresh.gates.get(key, Counter()), ruff)
            extra += (cur - now).total()
            missing += (now - cur).total()
    if only:
        return extra, missing
    for key in current.rules.keys() | fresh.rules.keys():
        cur = Counter(
            rule_form(line) for line in current.rules.get(key, Counter()).elements()
        )
        now = Counter(
            rule_form(line) for line in fresh.rules.get(key, Counter()).elements()
        )
        extra += (cur - now).total()
        missing += (now - cur).total()
    return extra, missing


def _derive_for_judge(
    root: Path,
    base: str,
    run: tuple[list[Group], list[Group]],
    found: tuple[set[str], dict[str, str]],
    held: Record | None,
    with_rules: bool,
) -> tuple[Record, list[str]]:
    """Derive a record for CI update/join rescanning with a single whole-project rule scan and all unrecordable problems."""
    from debt import derived

    fresh, refused, left_out, rule_counts, notes = derived(
        root, base, run, found, held, None, with_rules
    )
    counts = Counter(left_out) + rule_counts
    problems = (
        [
            f"HE-DEBT-SHRINK-ONLY: {key} changed in this release and fails in a way {DEBT_FILE} cannot record; fix it on this branch"
            for key in refused
        ]
        + notes
        + [
            f"HE-DEBT-SHRINK-ONLY: {key} has {count} finding{'s' * (count != 1)} that {DEBT_FILE} can never record; fix them on this branch"
            for key, count in sorted(counts.items())
            if count
        ]
    )
    return fresh, problems


def _judge_join_or_merged(
    root: Path,
    base: str,
    actual: Record | None,
    current: Record,
    run: tuple[list[Group], list[Group]],
    found: tuple[set[str], dict[str, str]],
    only: bool,
) -> int | None:
    """Judge a merged sync or pure default-branch join without re-demanding `adopt --update`; None for an ordinary update PR."""
    from debt import require_shrink
    from debt_change import (
        direct_join,
        dropped_foreign_mark,
        foreign,
        join_base,
        merged_change,
        own_record,
    )

    if not (actual is not None and foreign(root, base, actual)) and (
        dropped := dropped_foreign_mark(root, base, actual, True)
    ):
        raise ValueError("\n".join(dropped))
    if (
        not foreign(root, base, current)
        and join_base(root, base, own_record(root, base)) is not None
    ):
        require_shrink(root, base)
        fresh, problems = _derive_for_judge(root, base, run, found, None, not only)
        extra, missing = _join_diff(current, fresh, run[1], only)
        if missing:
            problems.append(
                f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} lacks {missing} finding{'s' * (missing != 1)} that the merged tree still fails with; fix them on this branch"
            )
        elif extra and not direct_join(root, base):
            problems.append(
                f"HE-DEBT-SHRINK-ONLY: {DEBT_FILE} holds {extra} recorded line{'s' * (extra != 1)} already fixed on this branch; run {ADOPT}"
            )
        if problems:
            raise ValueError("\n".join(problems))
        return 0
    if merged_change(root, base, current):
        require_shrink(root, base)
        return 0
    return None


def judge_update(
    root: Path,
    base: str,
    run: tuple[list[Group], list[Group]],
    found: tuple[set[str], dict[str, str]],
    languages: LanguageFilter = NO_LANGUAGES,
) -> int:
    """CI scans an update PR again: its record is the base record while waiting, or exactly what `adopt --update` derives on this tree, or at a base with no record the record a merge brought, counted once; a job limited to some languages takes the other languages' changed gates, and with `only` the rule lines, from the record, since their own job judges them."""
    from debt import RAN, gate_keys
    from debt_change import join_target

    base = join_target(root, base) or base
    failed = found[0] | (
        {key for key, bad in RAN.items() if bad} if AFTER_RUN else set()
    )
    found = failed & gate_keys(run[1]), found[1]
    actual = load_record(root)
    current = actual or Record({}, {}, [])
    if (
        done := _judge_join_or_merged(
            root, base, actual, current, run, found, bool(languages.only)
        )
    ) is not None:
        return done
    start = base_record(root, base) or Record({}, {}, [])
    problems = []
    if current.pending:
        if (current.gates, current.rules, current.schedules) != (
            start.gates,
            start.rules,
            start.schedules,
        ):
            problems.append(
                f"HE-DEBT-SHRINK-ONLY: a waiting {DEBT_FILE} keeps the base record as it is; run {UPDATE_ADOPT}"
            )
        else:
            from project_files import is_ci_env

            if is_ci_env() and (changed := sorted(changed_gate_keys(root, base))):
                from update_runner import UPDATE_BRANCH

                problems.append(
                    f"HE-DEBT-SHRINK-ONLY: the waiting {DEBT_FILE} records no old finding of {', '.join(changed)}, which this update changed; set any edits aside with `git stash`, run `git fetch origin +{UPDATE_BRANCH}:refs/remotes/origin/{UPDATE_BRANCH}`, then `git switch --detach origin/{UPDATE_BRANCH}`, then `python3 .hooks/hard-eng.py update-pr`, so the update commit's own Hard Eng runs; it rebuilds the update when the base moved, records them into the update commit and replaces the branch"
                )
    else:
        hop = marked_update(root, base)
        held = start
        if hop is not None:
            gates = {
                key: lines & current.gates.get(key, Counter())
                for key, lines in start.gates.items()
            }
            held = Record(gates, start.rules, start.schedules)
        only = bool(languages.only)
        fresh, problems = _derive_for_judge(root, base, run, found, held, not only)
        mine = gate_keys(language_groups(run[0], languages))
        trusted = changed_gate_keys(root, hop or base) - mine
        kept = {key: lines for key, lines in fresh.gates.items() if key not in trusted}
        fresh.gates = kept | {
            k: current.gates[k] for k in trusted & current.gates.keys()
        }
        fresh.rules = current.rules if only else fresh.rules
        fresh.schedules = added_schedule(fresh, start)
        extra = (flat(current) - flat(fresh)).total()
        missing = (flat(fresh) - flat(current)).total()
        if extra or missing:
            problems.append(
                f"HE-DEBT-SHRINK-ONLY: the update's {DEBT_FILE} holds {extra} line{'s' * (extra != 1)} a fresh scan does not find and lacks {missing} it finds; run {UPDATE_ADOPT} on this branch"
            )
        elif not kept_and_started(current, fresh, start, hop):
            problems.append(
                f"HE-DEBT-SHRINK-ONLY: an update keeps each schedule and starts one for the lines it adds; run {UPDATE_ADOPT} on this branch"
            )
    if problems:
        raise ValueError("\n".join(problems))
    return 0


STALE_ENV_CHECK = """
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import debt_update
check = getattr(debt_update, "stale_env_record", None)
if check is None:
    sys.exit(0)
sys.exit(2 if check(Path(sys.argv[2]), sys.argv[3], sys.stdin.read(), sys.argv[4]) else 0)
"""


def _run_stale_env_check(
    tree: Path, root: Path, branch: str, text: str, base: str
) -> bool | None:
    if not (tree / ".hooks/debt_update.py").is_file():
        return stale_env_record(root, branch, text, base)
    from tool_setup import yaml_python

    try:
        done = subprocess.run(
            yaml_python(
                "-I",
                "-c",
                STALE_ENV_CHECK,
                str(tree / ".hooks"),
                str(root),
                branch,
                base,
            ),
            cwd=tree,
            input=text,
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
    except subprocess.TimeoutExpired:
        print(
            f"Checking whether {DEBT_FILE} on {branch} needs a rescan timed out; it was not pushed."
        )
        return None
    if done.returncode in {0, 2}:
        return done.returncode == 2
    shown = (done.stderr or done.stdout).strip()
    if shown.startswith("Traceback"):
        shown = shown.splitlines()[-1]
    print(
        f"Checking whether {DEBT_FILE} on {branch} needs a rescan failed "
        f"({shown or f'exit {done.returncode}'}); it was not pushed."
    )
    return None


def needs_env_rescan(
    root: Path,
    branch: str,
    text: str,
    base: str | None,
    worktree: Path | None,
    dirty: bool,
) -> bool | None:
    """Run the candidate release's `stale_env_record` on `branch`; None when the check errored."""
    if base is None or '"HE-ENV-CONFIG"' not in text:
        return False
    if worktree is not None and not dirty:
        return _run_stale_env_check(worktree, root, branch, text, base)
    from debt_rules import _base_tree

    with _base_tree(root, branch) as probe:
        return _run_stale_env_check(probe, root, branch, text, base)


def stale_env_record(root: Path, branch: str, text: str, base: str) -> bool:
    """True when a pre-debt update branch holds a stale blocking `HE-ENV-CONFIG` entry alongside committed `environments/<name>.json` fixes."""
    import json

    from debt import parse
    from debt_rules import env_blocking_finding

    if '"HE-ENV-CONFIG"' not in text:
        return False
    try:
        record = parse(json.loads(text))
    except (ValueError, KeyError, TypeError):
        return False
    if (
        not any(
            env_blocking_finding(hit) for hit in record.rules.get("HE-ENV-CONFIG", ())
        )
        or git_file(root, f"origin/{base}", DEBT_FILE) is not None
    ):
        return False
    from env_config import env_json_files
    from plans import _git_output

    try:
        diff = _git_output(
            root,
            "diff",
            "--name-only",
            "--no-renames",
            f"origin/{base}..{branch}",
            "--",
        )
    except subprocess.CalledProcessError:
        return False
    return bool(env_json_files(diff.splitlines()))


def _debt_not_deleted(root: Path, point: str, commit: str) -> bool:
    from plans import _git_output

    deleted = _git_output(
        root,
        "log",
        "-m",
        "--first-parent",
        "--diff-filter=D",
        "--format=%H",
        f"{point}..{commit}",
        "--",
        DEBT_FILE,
    ).strip()
    return not deleted


def _retained_schedules(
    root: Path,
    point: str,
    commit: str,
    start: Record,
    current: Record,
    kept_lines: bool,
) -> bool:
    """Whether `commit` kept `start`'s schedules as its prefix without deleting the debt file or inheriting them beside an earlier independent debt file."""
    n = len(start.schedules)
    if (
        not kept_lines
        or len(current.schedules) < n
        or any(
            total != old_total or prs < old_prs
            for (total, prs), (old_total, old_prs) in zip(
                current.schedules[:n], start.schedules, strict=True
            )
        )
    ):
        return False
    from debt_change import _merge_base, ancestor
    from plans import _git_output

    merges = _git_output(
        root,
        "rev-list",
        "--first-parent",
        "--merges",
        "--parents",
        f"{point}..{commit}",
    ).splitlines()
    for line in merges:
        parts = line.split()
        if len(parts) > 2 and not ancestor(root, point, parts[1]):
            if base_record(root, parts[1]) is None:
                return True
            prev = _merge_base(root, parts[1], point)
            if prev is not None and base_record(root, prev) is not None:
                return True
            m_rec = base_record(root, parts[0])
            return m_rec is not None and m_rec.schedules[:n] == start.schedules
    return True


def _independent_lines(
    ours: dict[str, Counter[str]],
    theirs: dict[str, Counter[str]],
    start: dict[str, Counter[str]],
    kept_start: tuple[bool, bool],
) -> dict[str, Counter[str]]:
    """Keep shared lines still on both sides plus lines added independently on either side since `start`, without doubling shared additions."""
    left_keeps, right_keeps = kept_start
    lines = {}
    for key in ours.keys() | theirs.keys():
        old = start.get(key, Counter())
        shared_old = old if left_keeps and right_keeps else Counter()
        left_old = old if left_keeps else Counter()
        right_old = old if right_keeps else Counter()
        left, right = ours.get(key, Counter()), theirs.get(key, Counter())
        kept = (
            (left & right & shared_old) + ((left - left_old) | (right - right_old))
        ) & (left | right)
        if kept:
            lines[key] = kept
    return lines


type ExtraSchedule = tuple[int, int, dict[str, Counter[str]], dict[str, Counter[str]]]


def _subtract_table(
    current: dict[str, Counter[str]], baseline: dict[str, Counter[str]]
) -> dict[str, Counter[str]]:
    out: dict[str, Counter[str]] = {}
    for key, lines in current.items():
        if diff := lines - baseline.get(key, Counter()):
            out[key] = diff
    return out


def _attribute_table(
    rec_table: dict[str, Counter[str]],
    seen: dict[str, Counter[str]],
    bucket: dict[str, Counter[str]],
) -> None:
    for key, lines in rec_table.items():
        if added := lines - seen.get(key, Counter()):
            bucket[key] = bucket.get(key, Counter()) + added
            seen[key] = seen.get(key, Counter()) + added


def _extra_schedules(
    root: Path,
    span: tuple[str | None, str],
    current: Record,
    start: Record | None,
    kept_start: bool,
) -> list[ExtraSchedule]:
    """Attribute each extra schedule on `commit` to the findings it originally recorded, using git history when multiple extra schedules exist or any lines were fixed."""
    start_depth = len(start.schedules) if kept_start and start is not None else 0
    extra = current.schedules[start_depth:]
    if not extra:
        return []
    start_gates = start.gates if kept_start and start is not None else {}
    start_rules = start.rules if kept_start and start is not None else {}
    cur_gates = _subtract_table(current.gates, start_gates)
    cur_rules = _subtract_table(current.rules, start_rules)
    cur_count = sum(
        lines.total() for lines in (*cur_gates.values(), *cur_rules.values())
    )
    if len(extra) == 1 and extra[0][0] <= cur_count:
        return [(extra[0][0], extra[0][1], cur_gates, cur_rules)]
    from plans import _git_output

    point, commit = span
    revs = _git_output(
        root,
        "log",
        "-m",
        "--first-parent",
        "--format=%H",
        f"{point}..{commit}" if point is not None else commit,
        "--",
        DEBT_FILE,
    ).splitlines()
    history: list[Record] = []
    for rev in revs:
        rec = base_record(root, rev)
        if rec is None or (start_depth and len(rec.schedules) <= start_depth):
            break
        history.append(rec)
    seen_gates = {key: Counter(lines) for key, lines in start_gates.items()}
    seen_rules = {key: Counter(lines) for key, lines in start_rules.items()}
    buckets: list[ExtraSchedule] = [(total, prs, {}, {}) for total, prs in extra]
    for rec in reversed(history):
        idx = min(len(buckets) - 1, max(0, len(rec.schedules) - 1 - start_depth))
        _attribute_table(rec.gates, seen_gates, buckets[idx][2])
        _attribute_table(rec.rules, seen_rules, buckets[idx][3])
    _attribute_table(cur_gates, seen_gates, buckets[-1][2])
    _attribute_table(cur_rules, seen_rules, buckets[-1][3])
    return buckets


def _consume_overlap(
    left: dict[str, Counter[str]], right: dict[str, Counter[str]]
) -> int:
    total = 0
    for key in left.keys() & right.keys():
        if common := left[key] & right[key]:
            total += common.total()
            left[key] -= common
            right[key] -= common
    return total


def _pair_extra_schedules(
    ours: list[ExtraSchedule], theirs: list[ExtraSchedule]
) -> list[tuple[int, int]]:
    """Deduplicate overlapping independent updates without double-counting or aging unrelated findings on either branch."""
    o_totals = [total for total, _, _, _ in ours]
    t_totals = [total for total, _, _, _ in theirs]
    t_prs = [prs for _, prs, _, _ in theirs]
    for t_idx, (t_orig, _, t_gates, t_rules) in enumerate(theirs):
        for o_idx, (_, o_prs, o_gates, o_rules) in enumerate(ours):
            overlap = _consume_overlap(o_gates, t_gates) + _consume_overlap(
                o_rules, t_rules
            )
            if not overlap:
                continue
            if t_prs[t_idx] >= o_prs:
                o_totals[o_idx] = max(0, o_totals[o_idx] - overlap)
            elif overlap == t_orig:
                t_prs[t_idx] = o_prs
                o_totals[o_idx] = max(0, o_totals[o_idx] - overlap)
            else:
                t_totals[t_idx] = max(0, t_totals[t_idx] - overlap)
    kept_ours = [
        (total, prs)
        for total, (_, prs, _, _) in zip(o_totals, ours, strict=True)
        if total
    ]
    kept_theirs = [
        (total, prs) for total, prs in zip(t_totals, t_prs, strict=True) if total
    ]
    all_theirs_kept = all(
        total == orig and prs == orig_prs
        for total, (orig, orig_prs, _, _), prs in zip(
            t_totals, theirs, t_prs, strict=True
        )
    )
    return (kept_theirs + kept_ours) if all_theirs_kept else (kept_ours + kept_theirs)


def _shared_only_join(
    before: Record,
    received: Record,
    start: Record | None,
    shared_schedules: list[tuple[int, int]],
    extras: tuple[list[tuple[int, int]], list[tuple[int, int]]],
) -> Record:
    from debt_change import _shared_record

    ours_extra, theirs_extra = extras
    side = received if theirs_extra else before
    since = start if ours_extra or theirs_extra else None
    return _shared_record(
        before, received, side, since, shared_schedules + theirs_extra + ours_extra
    )


def combine_join_records(
    root: Path, target: str, tip: str, before: Record, received: Record
) -> Record:
    """Combine `before` (shipping base) and `received` (default branch) using their merge base and debt history."""
    from debt_change import _merge_base

    point = _merge_base(root, target, tip)
    start = None if point is None else base_record(root, point)
    if point is not None and start is not None:
        left_lines = _debt_not_deleted(root, point, target)
        right_lines = _debt_not_deleted(root, point, tip)
        left_sched = _retained_schedules(root, point, target, start, before, left_lines)
        right_sched = _retained_schedules(
            root, point, tip, start, received, right_lines
        )
    else:
        left_lines = right_lines = left_sched = right_sched = False
    n = 0 if start is None else len(start.schedules)
    shared = n if left_sched and right_sched else 0
    shared_schedules = [
        (total, max(ours, theirs))
        for (total, ours), (_, theirs) in zip(
            before.schedules[:shared], received.schedules[:shared], strict=True
        )
    ]
    ours_extra = before.schedules[n:] if shared else before.schedules
    theirs_extra = received.schedules[n:] if shared else received.schedules
    if shared and not (ours_extra and theirs_extra):
        return _shared_only_join(
            before, received, start, shared_schedules, (ours_extra, theirs_extra)
        )
    full_realign = left_lines and right_lines and not shared
    origin = None if full_realign else point
    ours_entries = _extra_schedules(
        root, (origin, target), before, start, False if full_realign else left_sched
    )
    theirs_entries = _extra_schedules(
        root, (origin, tip), received, start, False if full_realign else right_sched
    )
    start_gates = {} if start is None else start.gates
    start_rules = {} if start is None else start.rules
    kept = (left_lines, right_lines)
    return Record(
        _independent_lines(before.gates, received.gates, start_gates, kept),
        _independent_lines(before.rules, received.rules, start_rules, kept),
        shared_schedules + _pair_extra_schedules(ours_entries, theirs_entries),
    )
