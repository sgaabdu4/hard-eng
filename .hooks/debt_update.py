"""The debt record a Hard Eng update carries: which gates the release changed, and whether the update PR holds exactly what a fresh scan finds."""

import ast
import subprocess
from collections import Counter
from collections.abc import Callable
from pathlib import Path

from command_words import tool_name
from debt import (
    ADOPT,
    Record,
    added_schedule,
    base_record,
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
UPDATE_SCAN_SECONDS = 1800
LATE: list[tuple[Path, str]] = []
AFTER_RUN: list[bool] = []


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
    """The gate names a tool whose pin moved, also behind a launcher script, or a file or folder the release changed."""
    if {tool_name(word) for word in gate["command"]} & moved:
        return True
    named = {part for word in gate["command"] for part in word.split("=")}
    return any(
        name in named
        or any(f"{name}/".startswith(f"{word}/") for word in named - {"."})
        for name in files
    )


def changed_gate_keys(root: Path, base: str) -> set[str]:
    """The gates whose entry, tool pin or named configuration this release changed: only these may add recorded lines at an update."""
    old = gate_table(git_file(root, base, "hard-eng.gates.json"))
    new = gate_table((root / "hard-eng.gates.json").read_text())
    before = pins(git_file(root, base, ".hooks/tool_setup.py"))
    after = pins((root / ".hooks/tool_setup.py").read_text())
    moved = {
        tool
        for tool in before.keys() | after.keys()
        if before.get(tool) != after.get(tool)
    }
    files = set(
        subprocess.check_output(
            ["git", "diff", "--name-only", base, "--"], cwd=root, text=True
        ).splitlines()
    )
    return {
        key
        for key, gate in new.items()
        if old.get(key) != gate or changed(gate, moved, files)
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
    return first[0] if record and record.startswith(WAITING_HEAD) else None


def update_run(
    root: Path, groups: list[Group], judged: str | None = None
) -> list[Group]:
    """The changed gates and the gates that feed them, with the dependency install of each package first, after the update PR check leaves out freshness; none without a base, and none when CI judges a waiting record."""
    from dependency_graph import reachable
    from gate_schedule import feeds
    from plans import default_branch_point
    from update_gates import without_freshness_for_update

    current = load_record(root) if judged else None
    base = judged or default_branch_point(root)
    if base is None or (current is not None and current.pending):
        return []
    changed = changed_gate_keys(root, marked_update(root, base) or base)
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
    kept = []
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
    return kept


def judge_later(root: Path, base: str) -> bool:
    """With no scaffold proof the check runs its gates first; the judge then takes the findings of the changed gates that run held."""
    from debt import RAN

    RAN.clear()
    LATE[:] = [(root, base)]
    return False


def judged_late(
    adopt: Callable[..., int],
    failed: list[str],
    shard: str | None,
    root: Path,
    base: str | None,
) -> bool:
    """The deferred judge of this check's update PR, after its own run and never in a numbered test shard; the check reports its own failed gates."""
    asked, LATE[:] = LATE[:], []
    if str(shard).isdecimal() or asked != [(root, base)]:
        return False
    kept = list(failed)
    AFTER_RUN.append(True)
    try:
        return bool(adopt(judged=base))
    finally:
        AFTER_RUN.clear()
        failed[:] = kept


def unrun(run: list[Group]) -> list[Group]:
    """The gates a deferred judge still runs: the check's own run already ran the others."""
    from debt import RAN

    if not AFTER_RUN:
        return run
    left = []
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


def judge_update(
    root: Path,
    base: str,
    run: tuple[list[Group], list[Group]],
    found: tuple[set[str], dict[str, str]],
) -> int:
    """CI scans an update PR again: its record is the base record while waiting, or exactly what `adopt --update` derives on this tree."""
    from debt import RAN, derived, gate_keys

    failed = found[0] | (
        {key for key, bad in RAN.items() if bad} if AFTER_RUN else set()
    )
    found = failed & gate_keys(run[1]), found[1]
    start = base_record(root, base) or Record({}, {}, [])
    current = load_record(root) or Record({}, {}, [])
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
        fresh, refused, _ = derived(root, base, run, found, start, None)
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
        elif not kept_and_started(current, fresh, start, marked_update(root, base)):
            problems.append(
                f"HE-DEBT-SHRINK-ONLY: an update keeps each schedule and starts one for the lines it adds; run {UPDATE_ADOPT} on this branch"
            )
    if problems:
        raise ValueError("\n".join(problems))
    return 0


def scan_update(root: Path, branch: str, timeout: float) -> bool:
    """Run the new release's `adopt --update` in the tree of the update branch; True when it recorded."""
    command = ["python3", ".hooks/hard-eng.py", "adopt", "--update"]
    print(
        f"Recording the project's old findings with the new release in {DEBT_FILE}; on a large project this takes a few minutes.",
        flush=True,
    )
    try:
        done = subprocess.run(command, cwd=root, timeout=timeout, check=False)
    except subprocess.TimeoutExpired:
        print(
            f"Recording the old findings ran past {int(timeout)} seconds; {branch} was not pushed."
        )
        return False
    if done.returncode:
        print(
            f"Recording the old findings failed (exit {done.returncode}); {branch} was not pushed."
        )
        return False
    return True
