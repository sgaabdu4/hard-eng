"""The debt record a Hard Eng update carries: which gates the release changed, and whether the update PR holds exactly what a fresh scan finds."""

import ast
import subprocess
from collections import Counter
from pathlib import Path

from command_words import tool_name
from debt import ADOPT, Record, added_schedule, base_record, git_file, load_record
from gate_config import DEBT_FILE, Gate, Group, config_groups, parse_config

UPDATE_ADOPT = f"{ADOPT[:-1]} --update`"
UPDATE_SCAN_SECONDS = 1800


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
    """The gate runs a tool whose pin moved, or names a file or folder the release changed."""
    if {tool_name(word) for word in gate["command"][:2]} & moved:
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


def update_run(root: Path, groups: list[Group]) -> list[Group]:
    """The changed gates, with the dependency install of their package first; none without a base."""
    from plans import default_branch_point

    base = default_branch_point(root)
    changed = set() if base is None else changed_gate_keys(root, base)
    kept = []
    for group in groups:
        checks = [
            gate
            for gate in group["checks"]
            if f"{group['path']}/{gate['name']}" in changed
        ]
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


def update_record_problems(root: Path, base: str) -> list[str]:
    """An update PR holds the waiting mark over the base record, or exactly what a fresh scan finds, with new gate lines only for the gates this release changed."""
    from debt_rules import rule_lines

    current = load_record(root)
    before = base_record(root, base) or Record({}, {}, [])
    if current is None:
        current = Record({}, {}, [])
    if current.pending:
        same = (current.gates, current.rules, current.schedules) == (
            before.gates,
            before.rules,
            before.schedules,
        )
        return (
            []
            if same
            else [
                f"HE-DEBT-SHRINK-ONLY: a waiting {DEBT_FILE} keeps the base record as it is; run {UPDATE_ADOPT}"
            ]
        )
    found = {key: lines for key, lines in rule_lines(root, base).items() if lines}
    problems = []
    if {k: Counter(v) for k, v in current.rules.items()} != found:
        extra = sum(
            (Counter(current.rules.get(k)) - found.get(k, Counter())).total()
            for k in current.rules
        )
        missing = sum((found[k] - Counter(current.rules.get(k))).total() for k in found)
        problems.append(
            f"HE-DEBT-SHRINK-ONLY: the update's {DEBT_FILE} differs from a fresh scan: {extra} rule lines it records are not found, {missing} found lines are not recorded; run {UPDATE_ADOPT}"
        )
    allowed = changed_gate_keys(root, base)
    moved = {
        key
        for key in current.gates.keys() | before.gates.keys()
        if current.gates.get(key) != before.gates.get(key) and key not in allowed
    }
    if moved:
        problems.append(
            f"HE-DEBT-SHRINK-ONLY: the update changes the recorded lines of {', '.join(sorted(moved))}, gates this release did not change; run {UPDATE_ADOPT}"
        )
    if current.lines() and current.schedules != added_schedule(current, before):
        problems.append(
            f"HE-DEBT-SHRINK-ONLY: an update keeps each schedule and starts one for the lines it adds; run {UPDATE_ADOPT}"
        )
    return problems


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
