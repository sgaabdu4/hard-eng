"""Whole-project rule findings in the debt record: which may be recorded, which a change still fails with, and where a fix goes."""

import os
import subprocess
from collections import Counter
from pathlib import Path
from typing import cast

from debt import (
    ADOPT,
    DIGIT_RUN,
    DIGITS,
    NEVER_RULES,
    Record,
    base_record,
    load_record,
    neutral,
    still_found,
)
from gate_config import DEBT_FILE
from project_files import KEPT

UPDATES = ("update", "update request")


def rule_key(header: str) -> str:
    return header.split(":", 1)[0]


def never_recorded(key: str, hit: str) -> bool:
    """A hit about a secret or a deploy with no Sentry DSN is never old debt: a whole rule about secrets, an env-config hit that stores one or deploys with no DSN, or a plugin MCP secret finding."""
    if key in NEVER_RULES:
        return True
    if key == "HE-ENV-CONFIG":
        from env_config import DEPLOYS
        from env_config_values import SECRET_FINDINGS

        return any(found in hit for found in (*SECRET_FINDINGS, DEPLOYS))
    if key == "Antigravity plugin MCP":
        from agy_plugins import PLUGIN_SECRET_FINDINGS

        return any(found in hit for found in PLUGIN_SECRET_FINDINGS)
    return False


def rule_form(hit: str) -> str:
    return neutral(DIGIT_RUN.sub("N", hit))


def on_added(hit: str, places: dict[str, set[int]]) -> bool:
    if not hit[:1].strip():
        return False
    at = hit.find(":", 1)
    while at > 0:
        rest = hit[at + 1 :]
        if (digits := rest[: len(rest) - len(rest.lstrip(DIGITS))]) and int(
            digits
        ) in places.get(hit[:at], ()):
            return True
        at = hit.find(":", at + 1)
    return False


def own_place(hit: str) -> bool:
    first = hit.split(maxsplit=1)[0] if hit[:1].strip() else ""
    return any(part[:1].isdigit() or part == "N" for part in first.split(":")[1:])


def top_lists(text: str) -> list[tuple[int, int]]:
    spans: list[tuple[int, int]] = []
    depth = start = 0
    for at, char in enumerate(text):
        if char == "(":
            start = at if not depth else start
            depth += 1
        elif char == ")" and depth:
            depth -= 1
            if not depth:
                spans.append((start, at))
    return spans


def members(hit: str) -> tuple[str, list[str]]:
    """A hit with no place of its own that lists its members, such as copies, in its one bracketed list: its text without them, and the members."""
    spans = top_lists(hit) if "(" in hit and not own_place(hit) else []
    if len(spans) != 1:
        return hit, []
    start, end = spans[0]
    inside, depth, last = hit[start + 1 : end], 0, 0
    parts: list[str] = []
    for at, char in enumerate(inside):
        depth += (char == "(") - (char == ")")
        if not depth and inside.startswith(", ", at):
            parts.append(inside[last:at])
            last = at + 2
    if not parts:
        return hit, []
    return f"{hit[:start]}(...){hit[end + 1 :]}", [*parts, inside[last:]]


def old_count(hit: str, places: dict[str, set[int]]) -> tuple[str, int, int]:
    """The recorded text of a hit, how many of its findings are old and how many it holds: one per member, so a rename keeps the key and a partial fix shrinks it."""
    line, listed = members(hit)
    if not listed:
        return hit, int(not on_added(hit, places)), 1
    old = sum(not on_added(member, places) for member in listed)
    return line, old, len(listed)


def places_of(added: dict[str, list[tuple[int, str]]]) -> dict[str, set[int]]:
    return {name: {number for number, _ in lines} for name, lines in added.items()}


def added_places(root: Path, base: str) -> dict[str, set[int]]:
    from comments import diff_base, diff_lines

    point, _ = diff_base(root, base)
    added, _ = diff_lines(root, point)
    return places_of(added)


def counts(
    root: Path,
    base: str | None,
    places: dict[str, set[int]],
    kinds: list[tuple[str, list[str]]],
) -> list[list[tuple[str, int, int]]]:
    """`old_count` of each hit. Only when a hit has a member on an added line, one look at the newest merge: up to the findings the merged branch's record holds beyond the base's, a line that branch already holds stays its old finding."""
    found = [[old_count(hit, places) for hit in hits] for _, hits in kinds]
    if base is None or all(old == need for row in found for _, old, need in row):
        return found
    from comments import diff_lines
    from debt import base_record
    from debt_change import join_target, merged_record

    target = join_target(root, base) or base
    if (merged := merged_record(root, target)) is None:
        return found
    theirs = places_of(diff_lines(root, merged[0])[0])
    held = {name: lines & theirs.get(name, set()) for name, lines in places.items()}
    mine = base_record(root, target)
    for (header, hits), row in zip(kinds, found, strict=True):
        key = rule_key(header)
        spare = merged[1].rules.get(key, Counter()) - (
            mine.rules.get(key, Counter()) if mine else Counter()
        )
        for at, (line, old, need) in enumerate(row):
            if old < need:
                gained = min(
                    old_count(hits[at], held)[1] - old,
                    spare[form := DIGIT_RUN.sub("N", line)],
                )
                spare[form] -= gained
                row[at] = (line, old + gained, need)
    return found


def scan_rules(
    root: Path, base: str | None
) -> tuple[dict[str, Counter[str]], Counter[str], list[str]]:
    """Scan whole-project rules once: recordable findings, unrecordable named rule counts, and unheaded setup instructions."""
    from debt_change import join_target
    from whole_project import whole_kinds

    target = join_target(root, base) if base is not None else None
    places = added_places(root, target) if target is not None else {}
    kinds = whole_kinds(root)
    lines: dict[str, Counter[str]] = {}
    refused: Counter[str] = Counter()
    notes: list[str] = []
    for (header, hits), row in zip(
        kinds, counts(root, target, places, kinds), strict=True
    ):
        key = rule_key(header)
        for hit, (line, count, _) in zip(hits, row, strict=True):
            if not key:
                notes.append(hit)
            elif never_recorded(key, hit):
                refused[f"rule {key}"] += 1
            elif count:
                lines.setdefault(key, Counter())[DIGIT_RUN.sub("N", line)] += count
    return lines, refused, notes


def rule_lines(root: Path, base: str | None) -> dict[str, Counter[str]]:
    """The whole project's rule findings that may be recorded: none about secrets, none on a line this change adds."""
    return scan_rules(root, base)[0]


def _rule_places(
    root: Path, base: str | None, added: dict[str, list[tuple[int, str]]]
) -> tuple[str | None, dict[str, set[int]]]:
    if (
        base is not None
        and os.environ.get("CI_MERGE_REQUEST_EVENT_TYPE") == "merged_result"
    ):
        from debt_change import join_target

        if (resolved := join_target(root, base)) is not None and resolved != base:
            return resolved, added_places(root, resolved)
    return base, places_of(added)


def recorded_rules(
    root: Path,
    kinds: list[tuple[str, list[str]]],
    added: dict[str, list[tuple[int, str]]],
    base: str | None,
    changed: set[str] | None,
    *,
    check_fixed: bool = True,
) -> list[tuple[str, list[str]]]:
    """The rule findings beyond the record: a hit on an added line is new even when its form is recorded. While an update's record waits for `adopt`, every other old hit passes."""
    record = load_record(root)
    if record is None or not (record.rules or record.pending):
        return kinds
    target, places = _rule_places(root, base, added)
    found = counts(root, target, places, kinds)
    available = {
        key: Counter(rule_form(line) for line in found.elements())
        for key, found in record.rules.items()
    }
    left: list[tuple[str, list[str]]] = []
    for (header, hits), row in zip(kinds, found, strict=True):
        free = available.get(key := rule_key(header), Counter())
        new = []
        for hit, (line, old, need) in zip(hits, row, strict=True):
            if never_recorded(key, hit) or (record.pending and old < need):
                new.append(hit)
            elif not record.pending:
                taken = min(free[form := rule_form(line)], old)
                free[form] -= taken
                if taken < need:
                    new.append(hit)
        left.append((header, new))
    if record.pending or not check_fixed:
        return left
    gone = fixed_lines(root, available, changed)
    if gone:
        from debt_change import keeps_fixed_rules

        if not keeps_fixed_rules(root, target):
            left.append(
                (
                    f"HE-DEBT-SHRINK-ONLY: {len(gone)} recorded rule lines are fixed; run {ADOPT} to drop them from {DEBT_FILE}",
                    gone[:20],
                )
            )
    return left


def place(form: str) -> str:
    return form.split(maxsplit=1)[0].partition(":N")[0] if form[:1].strip() else ""


def fixed_lines(
    root: Path, left: dict[str, Counter[str]], changed: set[str] | None
) -> list[str]:
    """Recorded lines no hit matched. A local check scans some rules in changed files only, so it names only lines of files this change holds whose look-alike names it holds too."""
    from whole_project import listed_names, whole_scan

    lines = [line for found in left.values() for line in found.elements()]
    if not lines or changed is None or whole_scan(changed):
        return lines
    held = {place(rule_form(f"{name}:1")) for name in changed}
    held -= {
        shown
        for name in listed_names(root)
        if name not in changed and (shown := place(rule_form(f"{name}:1"))) in held
    }
    return [line for line in lines if place(line) in held]


def known_rule_lines(
    root: Path, base: str | None, limit: Record | None, left_out: Counter[str]
) -> tuple[dict[str, Counter[str]], Counter[str], list[str]]:
    """The rule lines to record plus unrecordable rule counts and setup notes: all at an install or update; else only those the record, or for a waiting mark the base tree, already holds."""
    rules, refused, notes = scan_rules(root, base)
    known = None if limit is None or limit.pending else limit.rules
    if limit is not None and limit.pending and base is not None:
        from debt_change import join_target

        known = base_rules(root, join_target(root, base) or base)
    if known is not None:
        for key, found in rules.items():
            kept = still_found(known.get(key, Counter()), found)
            left_out[f"rule {key}"] = (found - kept).total()
            rules[key] = kept
    return {key: found for key, found in rules.items() if found}, refused, notes


def base_rules(root: Path, base: str) -> dict[str, Counter[str]]:
    """The rule findings of the base tree, so the PR that records a waiting mark records none that it caused itself. The tree goes into a scratch repository that borrows this one's objects: a sandbox may forbid writes to `.git/worktrees`."""
    import tempfile

    from plans import _git_output

    shared = _git_output(
        root, "rev-parse", "--path-format=absolute", "--git-common-dir"
    )
    commit = _git_output(root, "rev-parse", "--verify", f"{base}^{{commit}}").strip()
    with tempfile.TemporaryDirectory(prefix="hard-eng-debt-base-") as temporary:
        tree = Path(temporary)
        git = ["git", "-c", "core.hooksPath=/dev/null", "-C", temporary]
        subprocess.run([*git, "init", "--quiet"], capture_output=True, check=True)
        (tree / ".git/objects/info/alternates").write_text(
            f"{Path(shared.strip()) / 'objects'}\n"
        )
        for step in (
            ["update-ref", "--no-deref", "HEAD", commit],
            ["read-tree", "HEAD"],
            ["checkout-index", "--all", "--quiet"],
        ):
            subprocess.run([*git, *step], capture_output=True, check=True)
        return rule_lines(tree, None)


def env_blocking_finding(hit: str) -> bool:
    """True when an HE-ENV-CONFIG line must be fixed on a companion env branch rather than carried from base."""
    from env_config import ENV_DIR

    return hit.startswith(
        (f"{ENV_DIR}/", f"{ENV_DIR}:", "hard-eng.gates.json:")
    ) or never_recorded("HE-ENV-CONFIG", hit)


def clean_env_fix(
    root: Path, base: str, record: Record, *, check_disk: bool = True
) -> bool:
    """Whether a companion env branch carries only pre-existing non-blocking base HE-ENV-CONFIG findings."""
    recorded = record.rules.get("HE-ENV-CONFIG")
    if recorded and any(env_blocking_finding(hit) for hit in recorded):
        return False
    if not check_disk:
        return True
    from debt_change import committed_names
    from env_config import companion_env_findings
    from env_config_values import env_json_files

    changed_env = set(env_json_files(sorted(committed_names(root, base))))
    compared = companion_env_findings(
        root,
        base,
        changed_env,
        has_recorded=bool(recorded),
        blocking=env_blocking_finding,
    )
    if compared is None:
        return False
    live, base_hits, live_hardcoded, base_hardcoded = compared
    if not live and not recorded:
        return True
    allowed = [hit for hit in base_hits if not env_blocking_finding(hit)]
    if Counter(live) - Counter(allowed) or Counter(live_hardcoded) - Counter(
        base_hardcoded
    ):
        return False
    if not recorded:
        return True
    recorded_counts = Counter(rule_form(line) for line in recorded.elements())
    allowed_counts: Counter[str] = Counter()
    for hit in allowed:
        line, count, _ = old_count(hit, {})
        allowed_counts[rule_form(line)] += count
    return not (recorded_counts - allowed_counts)


def env_record_stale(tree: Path, record: Record) -> bool:
    """True when `record` holds a blocking HE-ENV-CONFIG line or differs from live non-blocking findings on `tree`."""
    from env_config import env_config_findings

    recorded = record.rules.get("HE-ENV-CONFIG", Counter())
    if any(env_blocking_finding(hit) for hit in recorded):
        return True
    live: Counter[str] = Counter()
    for hit in env_config_findings(tree):
        if not env_blocking_finding(hit):
            line, count, _ = old_count(hit, {})
            live[rule_form(line)] += count
    saved = Counter(rule_form(line) for line in recorded.elements())
    return saved != live


def ordered_findings(
    lines: list[str], directory: Path, from_root: bool = False
) -> list[str]:
    """#1042: the findings that name a line the change adds, then the rest, then both counts; as they are when the check names no base. Paths start at the gate folder, or at the root for a reader that prints them so."""
    kept = KEPT.get("references", {})
    named = cast("tuple[Path, str] | None", kept.get(("freshness base",)))
    if not lines or named is None or not named[1]:
        return lines
    root, base = named
    added = cast("dict[str, set[int]] | None", kept.get(("added lines", base)))
    if added is None:
        try:
            added = added_places(root, base)
        except subprocess.CalledProcessError:
            return lines
        kept[("added lines", base)] = added
    own: list[str] = []
    rest: list[str] = []
    for line in lines:
        folder = root if from_root else directory
        (own if names_added(line, folder, root, added) else rest).append(line)
    count = f"on lines this change adds: {len(own)}; elsewhere: {len(rest)}"
    return [*own, *rest, count]


def names_added(
    line: str, directory: Path, root: Path, added: dict[str, set[int]]
) -> bool:
    """A word `path:line` or `path:first-last` of the finding names a line the change adds."""
    for word in line.split():
        path, colon, place = word.rpartition(":")
        first, _, last = place.partition("-")
        if not (colon and path and first.isdigit() and (last or "0").isdigit()):
            continue
        name = os.path.relpath(directory / path, root).replace(os.sep, "/")
        lines = range(int(first), int(last or first) + 1)
        if not added.get(name, set()).isdisjoint(lines):
            return True
    return False


def judged_branch(root: Path) -> tuple[bool, str]:
    """Whether CI judges a pull request, and the branch that is judged; no branch in each other CI run and at a detached commit."""
    ci = os.environ.get
    if ci("CI_MERGE_REQUEST_IID"):
        return True, ci("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", "")
    if ci("GITHUB_ACTIONS") == "true":
        asked = ci("GITHUB_EVENT_NAME") == "pull_request"
        return asked, ci("GITHUB_HEAD_REF", "") if asked else ""
    if ci("GITLAB_CI") == "true":
        return False, ""
    head = subprocess.run(
        ["git", "symbolic-ref", "--quiet", "--short", "HEAD"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return False, head.stdout.strip()


def judged_state(root: Path, base: str, join: bool) -> str:
    """The kind of the judged change and the record of its base; empty for a kind that no list names."""
    from debt_change import (
        _is_push_ci,
        _merge_head,
        committed_base,
        direct_join,
        first_record_kind,
    )
    from project_files import UPDATE_BRANCH
    from ship_record import ci_target_branch

    request, branch = judged_branch(root)
    change = ""
    if join and _is_push_ci() and ci_target_branch() == committed_base(root, "HEAD"):
        change, base = "landed join", "HEAD"
    elif join and branch:
        change = "open join" if _merge_head(root) else "join"
        change = "direct join" if direct_join(root, base) else change
    elif branch == UPDATE_BRANCH and first_record_kind(root, base) == "sole":
        change = "update request" if request else "update"
    return f"{change}, {base_owes(root, base)[0]}" if change else ""


def settled(state: str) -> str:
    """The state when a recorded line is fixed already: the base then owes less than its record says, so only a text that names no share keeps its state."""
    return "" if state.partition(",")[0] in {*UPDATES, "landed join"} else state


def base_owes(root: Path, base: str) -> tuple[str, int]:
    """The debt record of a base, and how many of its lines a pull request into that base must fix."""
    from debt_change import own_record

    if base_record(root, base) is None:
        return "no record", 0
    if (record := own_record(root, base)) is None:
        return "a mark", 0
    if record.pending:
        return "a waiting record", 0
    share = record.lines() - Record({}, {}, record.counted()).allowed()
    return ("a share", share) if share > 0 else ("no share", 0)


def base_fix(root: Path, base: str, branch: str = "the base branch") -> str:
    """The place of a fix on the shipping base, and what its pull request owes there: a base with a record that its own pull requests count against asks each of them for its share and for `adopt`."""
    return share_there(branch, *base_owes(root, base))


def share_there(branch: str, held: str, share: int) -> str:
    place = f"in a separate pull request into {branch}"
    if held in {"no record", "a mark"}:
        return place
    owed = f"fix {share} of the findings that {DEBT_FILE} records, then "
    return f"{place}. In that pull request, also {owed if share else ''}run {ADOPT} and commit its changes"


def join_commit(state: str) -> str:
    """The steps that put a change into the merge commit of a join: with a commit of its own, a join counts as an ordinary pull request."""
    if state.startswith("open"):
        return "`git add` each changed file and run `git commit --no-edit`"
    return "`git add` each changed file, run `git commit --amend --no-edit`, then `git push --force-with-lease origin HEAD`"


def fix_place(root: Path, base: str, state: str) -> str:
    """The place that takes a fix in a listed state, with each step until the debt rule passes there."""
    from debt_change import committed_base
    from forge import release_branch
    from ship_record import ci_target_branch

    change = state.partition(",")[0]
    if change == "landed join":
        return base_fix(root, "HEAD", ci_target_branch())
    if change in UPDATES:
        return f"{base_fix(root, base)}. After it merges, run `python3 .hooks/hard-eng.py update-pr` again"
    if change == "direct join":
        target = ci_target_branch() or committed_base(root, base)
        return f"on a new branch: run `git fetch origin`, `git switch -c <name> origin/{target}` and `git merge --no-ff --no-commit origin/{release_branch(root)}`. Fix the files there, run {ADOPT}, `git add` each changed file and run `git commit --no-edit`. Then open a pull request from that branch into {target} in place of this one"
    return f"in the merge commit on the branch that this check ran on: after the fix, run {ADOPT}, {join_commit(state)}"
