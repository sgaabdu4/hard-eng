"""What `adopt` records for a coverage reader that its failed tests gate blocks, what the update PR check derives for it, and what both print."""

from collections import Counter
from pathlib import Path
from typing import cast

from debt import (
    AFTER_RUN,
    UNREADABLE,
    Record,
    debtable,
    gate_keys,
    placed_findings,
)
from debt_update import UPDATE_ADOPT, flat
from gate_config import DEBT_FILE, Group
from project_files import KEPT

# Each blocked gate: the tests gate that failed, and the findings of its preview when one ran.
BLOCKED: dict[str, tuple[str, Counter[str] | None]] = {}


def start_recording(root: Path, updating: bool) -> None:
    """An update names its root, so a blocked Fallow gate runs its preview as in a check; the judge after a check's own run keeps what that run blocked."""
    if not AFTER_RUN:
        BLOCKED.clear()
    kept = KEPT.get("references", {})
    named = cast("tuple[Path, str] | None", kept.get(("freshness base",)))
    if updating and not (named and named[1]):
        kept[("freshness base",)] = (root, "")


def preview_findings(report: Path, directory: Path, failed: bool) -> Counter[str]:
    return placed_findings("fallow", report, directory) if failed else Counter()


def _scored(line: str) -> bool:
    """A complexity finding holds coverage values, which a preview only estimates."""
    return " complexity " in line and " (exceeded " in line


def _parts(key: str, held: Counter[str]) -> tuple[Counter[str], Counter[str]]:
    """The lines a blocked gate takes from its preview, and the lines of `held` that no preview can judge."""
    found = BLOCKED[key][1]
    if found is None or UNREADABLE in found:
        return Counter(), held
    seen = debtable(found, False)
    return (
        Counter({line: n for line, n in seen.items() if not _scored(line)}),
        Counter({line: n for line, n in held.items() if _scored(line)}),
    )


def blocked_lines(
    ran: list[Group],
    gates: dict[str, Counter[str]],
    refused: list[str],
    head: Record,
) -> None:
    """In an update, a blocked gate's record is its preview's lines and the lines of `head` that the preview cannot judge."""
    for key in gate_keys(ran) & BLOCKED.keys():
        preview, kept = _parts(key, head.gates.get(key, Counter()))
        gates.pop(key, None)
        if lines := preview + kept:
            gates[key] = lines
        if key in refused:
            refused.remove(key)


def report_blocked(ran: list[Group], updating: bool) -> None:
    """Name each blocked gate and what its record lacks."""
    for key in sorted(gate_keys(ran) & BLOCKED.keys()):
        tests, found = BLOCKED[key]
        if not updating:
            lacks = f"Its findings are missing from {DEBT_FILE}."
        elif found is None or UNREADABLE in found:
            lacks = f"Its new findings are missing from {DEBT_FILE}. Its recorded lines stay."
        else:
            lacks = f"Only its findings that need no coverage count. Its new complexity findings are missing from {DEBT_FILE}."
        print(f"{key} was blocked because {tests} failed. {lacks}")


def mismatch(current: Record, fresh: Record) -> str:
    """The refusal of an update record that differs from the check's own: it names the command only when the command would change a line, else the failed tests gate."""
    again = dict(fresh.gates)
    for key in BLOCKED.keys() & (current.gates.keys() | fresh.gates.keys()):
        preview, kept = _parts(key, current.gates.get(key, Counter()))
        again[key] = preview + kept
    if BLOCKED and flat(Record(again, fresh.rules, [])) == flat(current):
        differ = sorted(
            key
            for key in BLOCKED
            if current.gates.get(key, Counter()) != fresh.gates.get(key, Counter())
        )
        tests = ", ".join(sorted({BLOCKED[key][0] for key in differ}))
        return f"HE-DEBT-SHRINK-ONLY: the update's {DEBT_FILE} differs from this scan only in {', '.join(differ)}, because {tests} failed. Fix {tests} first"
    extra = (flat(current) - flat(fresh)).total()
    missing = (flat(fresh) - flat(current)).total()
    return f"HE-DEBT-SHRINK-ONLY: the update's {DEBT_FILE} holds {extra} line{'s' * (extra != 1)} a fresh scan does not find and lacks {missing} it finds; run {UPDATE_ADOPT} on this branch"
