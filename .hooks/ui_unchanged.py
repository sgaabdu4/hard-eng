"""The plan's `N/A — unchanged:` pair: equal captures of the base and the head at every width."""

import re
from collections.abc import Mapping, Sequence
from pathlib import Path

from ui_proof import (
    CAPTURE_NAME,
    UNCHANGED_LINE,
    Problem,
    browser_record_files,
    finding_rules,
    off_surface,
    problem_text,
)


def _unchanged_width_problem(
    root: Path,
    by_image: Mapping[str, tuple[Path, dict[str, object]]],
    stems: list[str],
    width: int,
    head: str,
    base: str,
    *,
    routes: Sequence[str],
    allow_dirty_after: bool,
    min_mtime_ns: int,
) -> str | None:
    from capture_fresh import capture_current

    before_entry = by_image.get(f"{stems[0]}-{width}.png")
    after_entry = by_image.get(f"{stems[1]}-{width}.png")
    if before_entry is None or after_entry is None:
        return f"the unchanged pair has no measured record at {width} px; capture it at every width"
    _, before = before_entry
    after_path, after = after_entry
    for side, record in (("Before", before), ("After", after)):
        if off_surface(str(record.get("route", "")), routes):
            return (
                f"the unchanged {side} capture {record['image']} is of the page "
                f"{record.get('route') or 'unknown'}, but the plan names {', '.join(routes)}; capture the changed screen"
            )
    if before["sha256"] != after["sha256"]:
        return f"the unchanged pair differs at {width} px; the screen changed, so write a real ux_reference"
    if not (
        capture_current(root, before, base, allow_dirty=True)
        and capture_current(root, after, head, allow_dirty=True)
    ):
        return (
            f"the unchanged pair must be a Before taken at the base ({base[:12]}) and an After taken at the head ({head[:12]}) at {width} px, "
            "or taken at an earlier clean commit from which only test files, plans and Hard Eng files changed since"
        )
    if before.get("dirty") or (not allow_dirty_after and after.get("dirty")):
        return f"the unchanged pair was taken with uncommitted changes at {width} px; commit and capture again"
    if min_mtime_ns and after_path.stat().st_mtime_ns < min_mtime_ns:
        return f"the unchanged pair predates the latest UI edit at {width} px; capture again"
    return _unchanged_findings_problem(before, after, width)


def _unchanged_findings_problem(
    before: Mapping[str, object], after: Mapping[str, object], width: int
) -> str | None:
    import ui_regress

    if ui_regress.cover_rule_recovery(before, after):
        return f"the unchanged pair uses different cover rules at {width} px. {ui_regress.COVER_RULE_UPGRADE}"
    new, same_screen = ui_regress.compare_findings(after, before)
    if recovery := ui_regress.position_replay_recovery(after, new, base=before):
        return recovery
    if not same_screen:
        return f"the unchanged pair must show the same screen at {width} px before it can compare positional findings"
    if new:
        return f"the unchanged After capture {after['image']} has findings that the Before capture did not record ({finding_rules({'findings': new})}); fix the screen and capture again"
    return None


def pair_stems(source: Path, found: re.Match[str]) -> tuple[list[str], str]:
    """The capture names of the plan's unchanged pair, or the first link that names no capture in `.hard-eng/browser`."""
    folder = (source / ".hard-eng/browser").resolve()
    stems = []
    for link in (found[1], found[2]):
        path = (source / link).resolve()
        name = CAPTURE_NAME.fullmatch(path.name)
        if path.parent != folder or name is None:
            return [], link
        stems.append(name[1])
    return stems, ""


def unchanged_problem(
    root: Path,
    reference: str,
    head: str,
    base: str,
    *,
    routes: Sequence[str] = (),
    allow_dirty_after: bool = False,
    min_mtime_ns: int = 0,
    evidence: Path | None = None,
) -> str | None:
    """The plan's `N/A — unchanged:` pair: equal captures at every width, the Before at the base and the After at the head (or at an earlier commit that counts, see capture_fresh.capture_current), each from a clean checkout. `root` is the checkout that holds the head; the records are in `evidence` when it is another folder."""
    from browser import WIDTHS

    found = UNCHANGED_LINE.match(reference)
    if found is None:
        return None
    source = evidence or root
    stems, wrong = pair_stems(source, found)
    if wrong:
        return (
            f"the unchanged pair must name captures in .hard-eng/browser, not {wrong}"
        )
    by_image = {
        str(record["image"]): (path, record)
        for path, record in browser_record_files(source)
    }
    problems = [
        Problem(f"{width} px", problem)
        for width in WIDTHS
        if (
            problem := _unchanged_width_problem(
                root,
                by_image,
                stems,
                width,
                head,
                base,
                routes=routes,
                allow_dirty_after=allow_dirty_after,
                min_mtime_ns=min_mtime_ns,
            )
        )
    ]
    return problem_text("the unchanged pair", problems)
