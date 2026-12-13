"""The debt record a Hard Eng update carries: which gates the release changed, and whether the update PR holds exactly what a fresh scan finds."""

import ast
import subprocess
from collections import Counter
from pathlib import Path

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


def gate_table(text: str | None) -> dict[str, Gate]:
    if not text:
        return {}
    groups = config_groups(parse_config(text, require_impact_review=False))
    return {
        f"{group['path']}/{gate['name']}": gate
        for group in groups
        for gate in group["checks"]
    }


def changed(gate: Gate, moved: set[str], files: set[str]) -> bool:
    """The gate names a tool whose pin moved, also behind a launcher script, or a file or folder the release changed; a security gate also reads the folder of the Semgrep rules that `hot_paths.semgrep_options` adds."""
    from hot_paths import SEMGREP_FOLDER

    if {tool_name(word) for word in gate["command"]} & moved:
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
        for key, gate in new.items()
        if (entries and old.get(key) != gate) or changed(gate, moved, files)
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
    """The changed gates and the gates that feed them, with the dependency install of each package first, after the update PR check leaves out freshness; none without a base, and none when CI judges a waiting record."""
    from dependency_graph import reachable
    from gate_schedule import feeds
    from plans import default_branch_point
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
    reach = reachable([group for group in groups if "depends_on" in group])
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
            if (id(item[0]), id(item[1])) not in chosen and feeds(item, later, reach)
        ]
    kept: list[Group] = []
    for group in groups:
        checks = [gate for gate in group["checks"] if (id(group), id(gate)) in chosen]
        if checks:
            installs = [
                gate for gate in group["checks"] if gate.get("role") == "lockfiles"
            ]
            kept.append(
                {
                    **group,
                    "checks": [*installs, *[g for g in checks if g not in installs]],
                }
            )
    if AFTER_RUN and AFTER_RUN[0]:
        from shards import shard_groups

        kept = shard_groups(kept, "rest")
    return language_groups(kept, languages)


def unrun(run: list[Group]) -> list[Group]:
    """The gates a deferred judge still runs: the check's own run already ran the others."""
    from debt import RAN

    if not AFTER_RUN:
        return run
    left: list[Group] = []
    for group in run:
        checks = [
            g for g in group["checks"] if f"{group['path']}/{g['name']}" not in RAN
        ]
        if any(gate.get("role") != "lockfiles" for gate in checks):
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
    from debt import derived, require_shrink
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
        fresh, refused, left_out = derived(root, base, run, found, None, None, not only)
        problems = [
            f"HE-DEBT-SHRINK-ONLY: {key} changed in this release and fails in a way {DEBT_FILE} cannot record; fix it on this branch"
            for key in refused
        ] + [
            f"HE-DEBT-SHRINK-ONLY: {key} has {count} finding{'s' * (count != 1)} that {DEBT_FILE} can never record; fix them on this branch"
            for key, count in sorted(left_out.items())
            if count
        ]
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
    from debt import RAN, derived, gate_keys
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
        fresh, refused, _ = derived(root, base, run, found, held, None, not only)
        mine = gate_keys(language_groups(run[0], languages))
        trusted = changed_gate_keys(root, hop or base) - mine
        kept = {key: lines for key, lines in fresh.gates.items() if key not in trusted}
        fresh.gates = kept | {
            k: current.gates[k] for k in trusted & current.gates.keys()
        }
        fresh.rules = current.rules if only else fresh.rules
        fresh.schedules = added_schedule(fresh, start)
        problems = [
            f"HE-DEBT-SHRINK-ONLY: {key} changed in this release and fails in a way {DEBT_FILE} cannot record; fix it on this branch"
            for key in refused
        ]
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
