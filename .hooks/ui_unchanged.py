"""The plan's `N/A — unchanged:` pair: equal captures of the base and the head at every width."""

import re
import subprocess
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import TYPE_CHECKING

from ui_proof import (
    CAPTURE_NAME,
    UNCHANGED_LINE,
    Problem,
    browser_record_files,
    finding_rules,
    off_surface,
    problem_text,
)

if TYPE_CHECKING:
    from capture_fresh import Edits


def _before_recovery(
    commits: tuple[Path, str, str],
    stem: str,
    after: Mapping[str, object],
    width: int,
    taken: object = None,
) -> Problem | None:
    from ui_regress import base_capture_recovery

    advice = base_capture_recovery(*commits, stem, after, before=True, taken=taken)
    if not advice:
        return None
    return Problem(
        f"{width} px", "the unchanged pair needs a matching Before capture", advice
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
    edits: "Edits | None",
) -> str | Problem | None:
    from capture_fresh import (
        base_capture_counts,
        capture_current,
        predates_edit,
        recovery,
    )

    before_entry = by_image.get(f"{stems[0]}-{width}.png")
    after_entry = by_image.get(f"{stems[1]}-{width}.png")
    missing = f"the unchanged pair has no measured record at {width} px; capture it at every width"
    if after_entry is None:
        return missing
    after_path, after = after_entry
    commits = root, base, head
    after_counts = capture_current(root, after, head, allow_dirty=True)
    if before_entry is None:
        return (
            _before_recovery(commits, stems[0], after, width) or missing
            if after_counts and not off_surface(str(after.get("route", "")), routes)
            else missing
        )
    _, before = before_entry
    for side, record in (("Before", before), ("After", after)):
        if off_surface(str(record.get("route", "")), routes):
            return (
                f"the unchanged {side} capture {record['image']} is of the page "
                f"{record.get('route') or 'unknown'}, but the plan names {', '.join(routes)}; capture the changed screen"
            )
    same_bytes = before["sha256"] == after["sha256"]
    before_counts = same_bytes and base_capture_counts(
        root, before, base, head, allow_dirty=True, require_ancestor=False
    )
    taken = None if same_bytes else before.get("commit")
    if (
        after_counts
        and not before_counts
        and (problem := _before_recovery(commits, stems[0], after, width, taken))
    ):
        return problem
    if not same_bytes:
        return f"the unchanged pair differs at {width} px; the screen changed, so write a real ux_reference"
    if not (before_counts and after_counts):
        return (
            f"the unchanged pair must be a Before taken at the base ({base[:12]}) and an After taken at the head ({head[:12]}) at {width} px, "
            "or taken at an earlier clean commit from which only test files, plans and Hard Eng files changed since"
        )
    uncommitted = after.get("dirty") and after.get("commit") == head
    if before.get("dirty") or (not allow_dirty_after and uncommitted):
        step = (
            "commit and capture again"
            if before.get("dirty")
            else recovery(root, after, head)
        )
        return f"the unchanged pair was taken with uncommitted changes at {width} px; {step}"
    if (since := predates_edit(root, after, after_path, edits)) is not None:
        return f"the unchanged pair predates the latest UI edit{since} at {width} px; capture again"
    return _unchanged_findings_problem(before, after, width, commits)


def _unchanged_findings_problem(
    before: Mapping[str, object],
    after: Mapping[str, object],
    width: int,
    commits: tuple[Path, str, str],
) -> str | Problem | None:
    from ui_position import position_replay_recovery
    from ui_proof import _stem
    from ui_regress import (
        COVER_RULE_UPGRADE,
        base_capture_recovery,
        compare_findings,
        cover_rule_recovery,
    )

    if cover_rule_recovery(before, after):
        advice = base_capture_recovery(*commits, _stem(before), after, before=True)
        reason = f"the unchanged pair uses different cover rules at {width} px"
        return (
            Problem(f"{width} px", reason, advice)
            if advice
            else f"{reason}. {COVER_RULE_UPGRADE}"
        )
    new, same_screen = compare_findings(after, before)
    if recovery := position_replay_recovery(after, new, base=before):
        advice = base_capture_recovery(
            *commits, _stem(before), after, positional=True, before=True
        )
        return (
            Problem(
                f"{width} px",
                "the unchanged pair needs comparable positions",
                f"{advice}. {recovery}",
            )
            if advice
            else recovery
        )
    if not same_screen:
        return f"the unchanged pair must show the same screen at {width} px before it can compare positional findings"
    if new:
        if advice := base_capture_recovery(
            *commits, _stem(before), after, before=True, taken=before.get("commit")
        ):
            return Problem(
                f"{width} px",
                "the Before capture lacks the findings of the After capture",
                advice,
            )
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


PICTURES = (".png", ".jpg", ".jpeg", ".webp")


def _git(root: Path, *arguments: str) -> str:
    done = subprocess.run(
        ["git", *arguments], cwd=root, capture_output=True, text=True, check=False
    )
    return done.stdout.strip() if done.returncode == 0 else ""


def _picture_blob(root: Path, commit: str, link: str) -> str:
    """The blob of the picture file that the commit holds at the link, or empty."""
    if not link.lower().endswith(PICTURES):
        return ""
    entry = _git(root, "ls-tree", commit, "--", link).split()
    return entry[2] if entry[:1] and entry[0].startswith("100") else ""


def _native_project(root: Path, visible: Sequence[str], commits: tuple[str, str]) -> bool:
    """Whether the changed screens are native and neither commit holds web code."""
    from native_ui import _origin_is_native

    return bool(visible) and all(
        _origin_is_native(list(visible), root, commit, verify_native=True)
        for commit in commits
    )


def _tracked_pair_problem(
    root: Path, before: str, after: str, head: str, base: str, *, dirty: bool
) -> str | None:
    """A native project's pair: Git blobs of the Before at the base and the After at the head. A golden that nobody rendered again is equal too, so a commit of this branch must have written the After after the last screen change."""
    from capture_fresh import carry_changes

    blobs = []
    for side, link, commit in (("Before", before, base), ("After", after, head)):
        if not (blob := _picture_blob(root, commit, link)):
            where = "base" if commit == base else "head"
            return f"the unchanged {side} picture {link} must be a tracked picture that the {where} commit ({commit[:12]}) holds"
        blobs.append(blob)
    if blobs[0] != blobs[1]:
        return "the unchanged pair differs; the screen changed, so write a real ux_reference"
    if dirty:
        return "the unchanged pair cannot show uncommitted screen edits; commit them, then render the After picture again"
    written = _git(root, "log", "-1", "--format=%H", f"{base}..{head}", "--", after)
    again = "render it from the head into a new file, commit that file and link it"
    if not written:
        return f"the After picture {after} was not written on this branch; {again}"
    if (later := carry_changes(root, {"commit": written}, head)) != []:
        named = ", ".join((later or [])[:3])
        return f"the After picture {after} was committed before files that can change the screen changed ({named}); {again}"
    return None


def unchanged_problem(
    root: Path,
    reference: str,
    head: str,
    base: str,
    *,
    routes: Sequence[str] = (),
    allow_dirty_after: bool = False,
    edits: "Edits | None" = None,
    evidence: Path | None = None,
    visible: Sequence[str] = (),
) -> str | None:
    """The plan's `N/A — unchanged:` pair: in a native project, two tracked pictures (see _tracked_pair_problem); else equal captures at every width, the Before at the base and the After at the head (or at an earlier commit that counts, see capture_fresh.capture_current), each from a clean checkout. `root` is the checkout that holds the head; the records are in `evidence` when it is another folder."""
    from browser import WIDTHS

    found = UNCHANGED_LINE.match(reference)
    if found is None:
        return None
    source = evidence or root
    stems, wrong = pair_stems(source, found)
    if not wrong and stems[0] == stems[1]:
        return "the unchanged pair needs separate Before and After captures"
    if wrong and _native_project(root, visible, (base, head)):
        return _tracked_pair_problem(
            root, found[1], found[2], head, base, dirty=allow_dirty_after
        )
    if wrong:
        return (
            f"the unchanged pair must name captures in .hard-eng/browser, not {wrong}"
        )
    by_image = {
        str(record["image"]): (path, record)
        for path, record in browser_record_files(source)
    }
    problems = [
        problem if isinstance(problem, Problem) else Problem(f"{width} px", problem)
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
                edits=edits,
            )
        )
    ]
    return problem_text("the unchanged pair", problems)
