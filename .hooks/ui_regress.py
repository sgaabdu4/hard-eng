"""A changed screen at the head against the same screen at the base: an element that the base shows whole or uncovered and the head cuts or covers fails, unless the plan's approved mock shows it so."""

import re
from collections import Counter
from collections.abc import Mapping, Sequence
from pathlib import Path, PurePosixPath
from typing import NamedTuple, cast

NO_BASE_SCREEN = re.compile(r"(?m)^Surface: *(?:New|Mock) — ")
KEEP = (
    "Keep each element as whole and as uncovered as the base shows it, or show the change in the plan's "
    "approved mock (`Proposed:`, a `browser measure` capture at each width that changes)"
)
Box = list[int]
Records = list[tuple[Path, dict[str, object]]]


class View(NamedTuple):
    window: list[int]
    items: dict[tuple[str, int], tuple[Box, str, str | None]]
    counts: Counter[str]


def view_of(record: Mapping[str, object] | None) -> View | None:
    """The view facts that the measure script recorded: per element key and index, its box, the box that cuts it (empty when whole) and what covers its centre (empty when nothing, None when the test cannot reach it)."""
    measured = record.get("measured") if record else None
    view = measured.get("view") if isinstance(measured, dict) else None
    if not isinstance(view, dict) or not isinstance(view.get("items"), list):
        return None
    rows = cast(list[list[object]], view["items"])
    return View(
        cast(list[int], view.get("window") or [0, 0]),
        {
            (str(row[0]), cast(int, row[1])): (
                cast(Box, row[2:6]),
                str(row[6]),
                cast(str | None, row[7]),
            )
            for row in rows
        },
        Counter(str(row[0]) for row in rows),
    )


def _plain(text: str) -> str:
    return " ".join(text.split())


def _box(box: Box) -> str:
    return f"box {box[0]}, {box[1]}, {box[2]} x {box[3]}"


def _label(key: tuple[str, int], count: int) -> str:
    return (
        _plain(key[0]) if count == 1 else f"{_plain(key[0])} ({key[1] + 1} of {count})"
    )


def _worse(base: View, head: View, key: tuple[str, int]) -> str:
    """How the head is worse for this element, or an empty text."""
    base_box, base_cut, base_cover = base.items[key]
    head_box, head_cut, head_cover = head.items[key]
    if not base_cut and head_cut:
        by = (
            "the window"
            if head_cut == "the window"
            else f'the box "{_plain(head_cut)}"'
        )
        return f"whole at the base ({_box(base_box)}) and cut by {by} at the head ({_box(head_box)})"
    if base_cover == "" and head_cover:
        return f'uncovered at the base ({_box(base_box)}) and covered by "{_plain(head_cover)}" at the head ({_box(head_box)})'
    return ""


def _shown_in(mock: View | None, key: tuple[str, int], count: int, text: str) -> bool:
    """Whether the approved mock shows this element cut, or covered, as the head does."""
    if mock is None or mock.counts[key[0]] != count or key not in mock.items:
        return False
    _, cut, cover = mock.items[key]
    return bool(cover) if text.startswith("uncovered") else bool(cut)


def worse_lines(
    base: Mapping[str, object],
    head: Mapping[str, object],
    mock: Mapping[str, object] | None = None,
) -> list[str]:
    """One line for each element present at the base and the head whose label occurs as often on both, that the base shows whole and the head cuts, or that the base leaves uncovered and the head covers, unless the mock shows the same; nothing when the two views are equal."""
    old, new = view_of(base), view_of(head)
    if old is None or new is None or old.items == new.items:
        return []
    shown = view_of(mock)
    where = f"at {head.get('width')} px in a {new.window[0]} x {new.window[1]} window"
    lines = []
    for key in new.items:
        count = new.counts[key[0]]
        if key not in old.items or old.counts[key[0]] != count:
            continue
        if (text := _worse(old, new, key)) and not _shown_in(shown, key, count, text):
            lines.append(f"{_label(key, count)} {where}: {text}")
    return lines


def _same_screen(base: Mapping[str, object], head: Mapping[str, object]) -> bool:
    return all(
        base.get(name) == head.get(name)
        for name in ("route", "width", "viewport_height", "steps")
    )


def _mocks(
    evidence: Path, plans: Mapping[str, str], items: Records
) -> tuple[str, dict[int, dict[str, object]]]:
    """The approved mock of the plans, as the plan names it, and its measure records by width: the `Proposed:` image of a plan with a `Mock approval:` line."""
    import hashlib

    from plan_order import MOCK_APPROVAL, PROPOSED
    from ui_proof import reference_section

    for plan, text in plans.items():
        lines = reference_section(text).splitlines()
        image = next((m[1] for line in lines if (m := PROPOSED.match(line))), "")
        if not image or not any(MOCK_APPROVAL.match(line) for line in lines):
            continue
        found = [
            p
            for p in (evidence / image, evidence / PurePosixPath(plan).parent / image)
            if p.is_file()
        ]
        digest = hashlib.sha256(found[0].read_bytes()).hexdigest() if found else ""
        return image, {
            cast(int, r["width"]): r
            for _, r in items
            if digest and r.get("sha256") == digest
        }
    return "", {}


def _base_record(
    root: Path, base: str, head: Mapping[str, object], items: Records
) -> dict[str, object] | None:
    from capture_fresh import capture_current

    found = [
        (path, record)
        for path, record in items
        if _same_screen(record, head) and capture_current(root, record, base)
    ]
    return max(found, key=lambda item: item[0].stat().st_mtime_ns)[1] if found else None


def _screen_problem(
    root: Path,
    base: str,
    stem: str,
    heads: Sequence[dict[str, object]],
    mock: tuple[str, dict[int, dict[str, object]]],
    items: Records,
) -> str | list[str]:
    """The refusal for a head capture with no usable base capture, else the lines where the head is worse."""
    lines: list[str] = []
    image, by_width = mock
    for head in heads:
        found = _base_record(root, base, head, items)
        route, width = head.get("route"), cast(int, head["width"])
        if found is None:
            return (
                f"the changed screen {route} has no capture of {route} at {width} px taken at the base {base[:12]}, "
                "so nothing shows whether the change makes it worse. Commit your work, check out the base with "
                f"`git switch --detach {base[:12]}`, serve it with the same data, run "
                f"`python3 .hooks/hard-eng.py browser capture <url>{route} --session look-prepare --name {stem}-base`, "
                "then switch back to the branch and serve it again"
            )
        if view_of(found) is None:
            return (
                f"the base capture {found['image']} of {route} has no view facts, as an older Hard Eng took it; "
                f"capture it again at the base {base[:12]} with `browser capture ... --name {stem}-base`"
            )
        found_lines = worse_lines(found, head, by_width.get(width))
        if found_lines and image and width not in by_width:
            widths = ", ".join(map(str, sorted(by_width)))
            note = (
                f"has a measure record only at {widths} px"
                if by_width
                else "has no measure record"
            )
            found_lines.append(
                f"the approved mock {image} {note}, so it shows no change at {width} px"
            )
        lines += found_lines
    return lines


def regress_problem(
    root: Path,
    evidence: Path,
    head: str,
    base_branch: str,
    groups: Sequence[tuple[str, Sequence[str]]],
    plans: Mapping[str, str],
) -> str | None:
    """For each route group, given as its capture name and plan names, the head capture against the base capture of the same screen; a plan whose Surface is New or Mock has no base screen, and a head capture with no view facts has nothing to compare."""
    from browser import WIDTHS
    from ui_proof import browser_record_files, merge_base

    items = browser_record_files(evidence)
    by_image = {str(record["image"]): record for _, record in items}
    screens = []
    for stem, names in groups:
        texts = {name: plans[name] for name in names if name in plans}
        if texts and all(NO_BASE_SCREEN.search(text) for text in texts.values()):
            continue
        heads = [
            record
            for width in WIDTHS
            if view_of(record := by_image.get(f"{stem}-{width}.png", {})) is not None
        ]
        if heads:
            screens.append((stem, heads, texts))
    if not screens:
        return None
    if not (base := merge_base(root, base_branch, head=head)):
        return None
    from capture_fresh import ask_changes

    ask_changes(root, {str(record.get("commit")) for _, record in items}, base)
    lines: list[str] = []
    for stem, heads, texts in screens:
        found = _screen_problem(
            root, base, stem, heads, _mocks(evidence, texts, items), items
        )
        if isinstance(found, str):
            return found
        lines += found
    if not lines:
        return None
    return "\n".join(
        [
            f"the head makes a changed screen worse than the base {base[:12]}:",
            *lines,
            KEEP,
        ]
    )
