"""A changed screen at the head against the same screen at the base: an element that the base shows whole or uncovered and the head cuts or covers fails, unless the plan's approved mock shows it so."""

import re
from collections import Counter
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path, PurePosixPath
from typing import NamedTuple, cast

NO_BASE_SCREEN = re.compile(r"(?m)^Surface: *New — ")
KEEP = (
    "Keep each element as whole and as uncovered as the base shows it, or show the change in the plan's "
    "approved mock (`Proposed:`, a `browser measure` capture at each width that changes)"
)
COVER_RULE_UPGRADE = "Update Hard Eng on the target branch, rebase onto it, and recapture the base and head."
Box = list[int]
Records = list[tuple[Path, dict[str, object]]]
FindingScope = tuple[str, str, str]


class View(NamedTuple):
    window: list[int]
    items: dict[tuple[str, int], tuple[Box, str, str | None]]
    counts: Counter[str]
    versioned_covers: set[tuple[str, int]]


def _view_data(record: Mapping[str, object] | None) -> Mapping[str, object]:
    measured = record.get("measured") if record else None
    view = measured.get("view") if isinstance(measured, dict) else None
    return view if isinstance(view, dict) else {}


def same_cover_rule(
    base: Mapping[str, object] | None, head: Mapping[str, object]
) -> bool:
    return _view_data(base).get("coverRule") == _view_data(head).get("coverRule")


def comparable_findings(
    base: Mapping[str, object], head: Mapping[str, object]
) -> list[dict[str, object]]:
    findings = cast(list[dict[str, object]], base.get("findings") or [])
    if same_cover_rule(base, head):
        return findings
    return [item for item in findings if item.get("rule") != "covered-text"]


def _finding_scope(item: Mapping[str, object]) -> FindingScope:
    return str(item.get("rule")), str(item.get("frames")), str(item.get("state"))


def _finding_key(
    item: Mapping[str, object], positioned: set[FindingScope]
) -> tuple[FindingScope, str, str]:
    scope = _finding_scope(item)
    path = item.get("element_path")
    if scope in positioned and isinstance(path, str) and path:
        return scope, "position", f"{item.get('above_path', '')}\n{path}"
    return scope, "label", str(item.get("check") or item.get("at"))


def findings_not_in_base(
    record: Mapping[str, object], base: Mapping[str, object]
) -> list[dict[str, object]]:
    before = comparable_findings(base, record)
    after = cast(list[dict[str, object]], record.get("findings") or [])
    same_position_state = not _has_position(after) or _same_position_state(base, record)
    positioned = {_finding_scope(item) for item in before if item.get("element_path")}
    positioned.intersection_update(
        _finding_scope(item) for item in after if item.get("element_path")
    )
    held = Counter(_finding_key(item, positioned) for item in before)
    new = []
    for item in after:
        if (item.get("element_path") and not same_position_state) or not held[
            key := _finding_key(item, positioned)
        ]:
            new.append(item)
        else:
            held[key] -= 1
    return new


def cover_rule_recovery(
    base: Mapping[str, object],
    head: Mapping[str, object],
    findings: Sequence[Mapping[str, object]],
) -> str:
    if not same_cover_rule(base, head) and any(
        item.get("rule") == "covered-text" for item in findings
    ):
        return COVER_RULE_UPGRADE
    return ""


def view_of(record: Mapping[str, object] | None) -> View | None:
    """The view facts that the measure script recorded: per element key and index, its box, the box that cuts it (empty when whole) and what covers its centre (empty when nothing, None when the test cannot reach it)."""
    view = _view_data(record)
    if not isinstance(view.get("items"), list):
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
        {
            (str(row[0]), cast(int, row[1]))
            for row in rows
            if len(row) > 8 and row[8] is True
        },
    )


def _plain(text: str) -> str:
    return " ".join(text.split())


def _box(box: Box) -> str:
    return f"box {box[0]}, {box[1]}, {box[2]} x {box[3]}"


def _label(key: tuple[str, int], count: int) -> str:
    return (
        _plain(key[0]) if count == 1 else f"{_plain(key[0])} ({key[1] + 1} of {count})"
    )


def _worse(base: View, head: View, key: tuple[str, int]) -> list[tuple[str, str]]:
    """Each way the head is worse for this element, as its kind (cut or covered) and its text; a cut and a cover are judged apart."""
    base_box, base_cut, base_cover = base.items[key]
    head_box, head_cut, head_cover = head.items[key]
    found = []
    if not base_cut and head_cut:
        by = (
            "the window"
            if head_cut == "the window"
            else f'the box "{_plain(head_cut)}"'
        )
        found.append(
            (
                "cut",
                f"whole at the base ({_box(base_box)}) and cut by {by} at the head ({_box(head_box)})",
            )
        )
    if base_cover == "" and head_cover:
        found.append(
            (
                "covered",
                f'uncovered at the base ({_box(base_box)}) and covered by "{_plain(head_cover)}" at the head ({_box(head_box)})',
            )
        )
    return found


def _shown_in(mock: View | None, key: tuple[str, int], count: int, kind: str) -> bool:
    """Whether the approved mock shows this element cut, or covered, as the head does."""
    if mock is None or mock.counts[key[0]] != count or key not in mock.items:
        return False
    _, cut, cover = mock.items[key]
    return bool(cover) if kind == "covered" else bool(cut)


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
    same_mock_rule = same_cover_rule(mock, head)
    where = f"at {head.get('width')} px in a {new.window[0]} x {new.window[1]} window"
    lines: list[str] = []
    for key in new.items:
        count = new.counts[key[0]]
        if key not in old.items or old.counts[key[0]] != count:
            continue
        lines += [
            f"{_label(key, count)} {where}: {text}"
            for kind, text in _worse(old, new, key)
            if not (
                _shown_in(shown, key, count, kind)
                and (
                    kind != "covered"
                    or same_mock_rule
                    or key not in new.versioned_covers
                )
            )
        ]
    return lines


def _state_key(record: Mapping[str, object]) -> tuple[object, ...]:
    replay = record.get("replay")
    if isinstance(replay, dict) and (
        steps := replay.get("steps_hash") or replay.get("steps")
    ):
        return ("hash" if replay.get("steps_hash") else "steps", steps)
    return ("measured",) if record.get("steps") else ("plain",)


def _replay_route(record: Mapping[str, object]) -> str | None:
    from urllib.parse import urlsplit

    replay = record.get("replay")
    url = replay.get("url") if isinstance(replay, dict) else None
    if not isinstance(url, str):
        return None
    parts = urlsplit(url)
    return parts._replace(scheme="", netloc="", path=parts.path or "/").geturl()


def _needs_replay(record: Mapping[str, object], state: tuple[object, ...]) -> bool:
    return bool(
        record.get("pointer_held")
        or state[0] == "measured"
        or record.get("manual_start") == ""
        or (
            record.get("navigation_steps")
            and state[0] == "plain"
            and not isinstance(record.get("replay"), dict)
        )
    )


def _same_position_state(
    base: Mapping[str, object], head: Mapping[str, object]
) -> bool:
    state = _state_key(head)
    if (
        state != _state_key(base)
        or _needs_replay(head, state)
        or _needs_replay(base, state)
    ):
        return False
    before, after = _replay_route(base), _replay_route(head)
    if (isinstance(base.get("replay"), dict) and before is None) or (
        isinstance(head.get("replay"), dict) and after is None
    ):
        return False
    if state[0] == "plain":
        return (
            before
            if before is not None
            else base.get("manual_start", base.get("route"))
        ) == (
            after if after is not None else head.get("manual_start", head.get("route"))
        )
    return before is not None and before == after


def _has_position(findings: Sequence[Mapping[str, object]]) -> bool:
    return any(item.get("element_path") for item in findings)


def position_replay_recovery(
    record: Mapping[str, object],
    findings: Sequence[Mapping[str, object]],
    *,
    base: Mapping[str, object] | None = None,
) -> str:
    if not _has_position(findings):
        return ""
    for capture in (record, base):
        if capture is None:
            continue
        state = _state_key(capture)
        if not _needs_replay(capture, state) and (
            not isinstance(capture.get("replay"), dict)
            or _replay_route(capture) is not None
        ):
            continue
        steps = [
            *cast(list[str], capture.get("steps") or []),
            *cast(list[str], capture.get("navigation_steps") or []),
        ]
        if capture.get("viewport_height") not in (None, 900):
            return (
                f"Replay captures use a 900 px viewport height. If a URL opens the same state directly, measure both revisions "
                f"at {capture.get('width')} × {capture['viewport_height']} px from that URL. Otherwise, fix the screen and capture it again."
            )
        if capture.get("pointer_held") or any(
            verb not in ("click", "find click", "wait") for verb in steps
        ):
            return (
                "A states file can replay clicks and waits. If the base has the same structural findings, "
                "capture both revisions from a matching URL that opens this state or reaches it with clicks and waits. "
                "Otherwise, fix the screen and capture it again."
            )
        return (
            "If the base has the same structural findings, recapture both revisions with "
            "`python3 .hooks/hard-eng.py browser capture --states <file> --session look-prepare` using the same starting route and steps. "
            "Use the same signed-in role and a starting URL and click selectors that the replay record can retain. Otherwise, fix the screen and capture it again."
        )
    return ""


def _same_screen(base: Mapping[str, object], head: Mapping[str, object]) -> bool:
    return (
        _same_location(base, head)
        and base.get("steps") == head.get("steps")
        and _state_key(base) == _state_key(head)
    )


def _same_location(base: Mapping[str, object], head: Mapping[str, object]) -> bool:
    return all(
        base.get(name) == head.get(name)
        for name in ("route", "width", "viewport_height")
    )


def _same_positional_screen(
    base: Mapping[str, object], head: Mapping[str, object]
) -> bool:
    return _same_location(base, head) and _same_position_state(base, head)


def same_finding_screen(base: Mapping[str, object], head: Mapping[str, object]) -> bool:
    return _same_positional_screen(base, head) or not _has_position(
        cast(list[dict[str, object]], head.get("findings") or [])
    )


def retain_comparison_screen(
    base: Mapping[str, object], head: Mapping[str, object]
) -> bool:
    return _same_screen(base, head) or (
        _has_position(cast(list[dict[str, object]], head.get("findings") or []))
        and _same_positional_screen(base, head)
    )


def _mock_set(
    evidence: Path, plans: Mapping[str, str], items: Records
) -> tuple[str, list[dict[str, object]]]:
    """The approved mock of the plans, as the plan names it, and the measure records of its capture set at every width: the `Proposed:` image of a plan with a `Mock approval:` line."""
    import hashlib

    from plan_order import MOCK_APPROVAL, PROPOSED
    from ui_proof import _stem, reference_section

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
        name = PurePosixPath(image).name
        matches = [r for _, r in items if digest and r.get("sha256") == digest]
        approved = next((r for r in matches if r.get("image") == name), None)
        if (
            approved is None
            and len({_stem(record) for record in matches}) == 1
            and not any(r.get("image") == name for _, r in items)
        ):
            approved = matches[0]
        if approved is None:
            return image, []
        stem = _stem(approved)
        return image, [r for _, r in items if _stem(r) == stem]
    return "", []


def _base_record(
    root: Path,
    base: str,
    stem: str,
    head: Mapping[str, object],
    items: Records,
    *,
    positional: bool = False,
    prefer_cover: bool = True,
) -> dict[str, object] | None:
    """The matching base capture, ordered by cover rule, capture name, then recency."""
    from capture_fresh import capture_current
    from ui_proof import _stem

    same_screen = _same_positional_screen if positional else _same_screen
    found = [
        (
            not prefer_cover or same_cover_rule(record, head),
            _stem(record) == f"{stem}-base",
            path.stat().st_mtime_ns,
            record,
        )
        for path, record in items
        if same_screen(record, head) and capture_current(root, record, base)
    ]
    return max(found, key=lambda item: item[:3])[3] if found else None


def branch_base(root: Path, base_branch: str, head: str) -> str:
    """The commit the local proof compares with: the merge base with the base branch, else the local default branch point; read one time while the capture records are kept."""
    from plans import default_branch_point
    from project_files import keep
    from ui_proof import merge_base

    return keep(
        "records",
        ("branch_base", str(root), base_branch, head),
        lambda: (
            merge_base(root, base_branch, head=head) or default_branch_point(root) or ""
        ),
    )


def old_finder(
    root: Path, evidence: Path, point: Callable[[], str]
) -> Callable[[Mapping[str, object]], str | None]:
    """How to clear the findings of a record: None when the base capture of its screen records each of them, so none is new and none blocks; the base steps when that capture is missing; else fix the screen."""
    fix = "fix the screen and capture it again"

    def new_findings(record: Mapping[str, object]) -> str | None:
        from look_ends import clean_commits
        from project_files import keep
        from ui_proof import _stem, browser_record_files

        if not (base := point()):
            return fix
        if recovery := position_replay_recovery(
            record, cast(list[dict[str, object]], record.get("findings") or [])
        ):
            return recovery
        items = browser_record_files(evidence)
        held = keep(
            "records",
            ("base_captures", str(root), base, *(str(path) for path, _ in items[:1])),
            lambda: clean_commits(root, base, [r for _, r in items]),
        )
        stem = _stem(record)
        candidates = [
            (path, r)
            for path, r in items
            if r.get("commit") in held and r.get("image") != record.get("image")
        ]
        groups: dict[tuple[bool, bool], list[dict[str, object]]] = {}
        for item in cast(list[dict[str, object]], record.get("findings") or []):
            groups.setdefault(
                (bool(item.get("element_path")), item.get("rule") == "covered-text"), []
            ).append(item)
        changed = False
        for (positional, cover), findings in groups.items():
            found = _base_record(
                root,
                base,
                stem,
                record,
                candidates,
                positional=positional,
                prefer_cover=cover,
            )
            if found is None:
                return f"{fix}. When the base has the same findings, take its capture so they count as old: {_base_steps(base, stem, record, positional=positional)}"
            missing = findings_not_in_base({**record, "findings": findings}, found)
            if recovery := cover_rule_recovery(found, record, missing):
                return f"The base capture uses a different cover rule. {recovery}"
            changed = changed or bool(missing)
        return fix if changed else None

    return new_findings


def _base_steps(
    base: str, stem: str, head: Mapping[str, object], *, positional: bool = False
) -> str:
    """How to take the base capture of this head capture."""
    import shlex

    start = _replay_route(head) or head.get("manual_start") if positional else None
    route = start or head.get("route")
    name = shlex.quote(f"{stem}-base")
    replay = head.get("replay")
    if isinstance(replay, dict) and (replay.get("steps") or replay.get("steps_hash")):
        take = (
            "run `python3 .hooks/hard-eng.py browser capture --states <file> --session look-prepare` "
            f"using a states file entry named {name} with the same starting route and steps, "
            "with `--state <file>` when the page needs a sign-in"
        )
    elif head.get("steps") or head.get("viewport_height") not in (None, 900):
        take = (
            f"open {route} in a session at {head.get('width')} x {head.get('viewport_height')}, take the same steps "
            f"({', '.join(map(str, cast(list[object], head.get('steps') or [])))}), then run "
            f"`python3 .hooks/hard-eng.py browser measure --session <name> --name {name}`"
        )
    else:
        take = (
            f"run `python3 .hooks/hard-eng.py browser capture {shlex.quote(f'<url>{route}')} --session look-prepare --name {name}`, "
            "with `--state <file>` when the page needs a sign-in"
        )
    return (
        f"Commit your work, check out the base with `git switch --detach {base[:12]}`, serve it with the same data and signed-in role, "
        f"{take}, then switch back to the branch and serve it again. If the base's Hard Eng is older than the branch's, "
        "rebase the branch on the base branch first"
    )


def _screen_problem(
    root: Path,
    base: str,
    stem: str,
    heads: Sequence[dict[str, object]],
    mock: Callable[[], tuple[str, list[dict[str, object]]]],
    items: Records,
) -> str | list[str]:
    """The refusal for a head capture with no usable base capture, else the lines where the head is worse; the approved mock is read only when a line is found."""
    lines: list[str] = []
    mock_set: tuple[str, list[dict[str, object]]] | None = None
    for head in heads:
        found = _base_record(root, base, stem, head, items)
        route, width = head.get("route"), cast(int, head["width"])
        if found is None:
            return (
                f"the changed screen {route} has no capture of {route} at {width} px taken at the base {base[:12]}, "
                f"so nothing shows whether the change makes it worse. {_base_steps(base, stem, head)}"
            )
        if view_of(found) is None:
            return (
                f"the base capture {found['image']} of {route} has no view facts, as an older Hard Eng took it. "
                + _base_steps(base, stem, head)
            )
        if not same_cover_rule(found, head):
            return f"the base capture {found['image']} of {route} uses a different cover rule. {COVER_RULE_UPGRADE}"
        if not (found_lines := worse_lines(found, head)):
            continue
        if mock_set is None:
            mock_set = mock()
        image, records = mock_set
        shown = next(
            (
                record
                for record in records
                if record.get("width") == width and record.get("route") == route
            ),
            None,
        )
        found_lines = worse_lines(found, head, shown)
        if found_lines and image and shown is None:
            widths = ", ".join(
                f"{r.get('route')} at {r.get('width')} px" for r in records
            )
            note = (
                f"has measure records only of {widths}"
                if records
                else "has no measure record"
            )
            found_lines.append(
                f"the approved mock {image} {note}, so it shows no change of {route} at {width} px"
            )
        lines += found_lines
    return lines


def regress_problem(
    root: Path,
    evidence: Path,
    groups: Sequence[tuple[Sequence[str], Sequence[str]]],
    plans: Mapping[str, str],
    point: Callable[[], str],
) -> str | None:
    """For each route group, given as its clean capture names and plan names, each head capture against the base capture of the same screen; a plan whose Surface is New has no base screen, and a head capture with no view facts has nothing to compare."""
    from browser import WIDTHS
    from ui_proof import browser_record_files

    items = browser_record_files(evidence)
    by_image = {str(record["image"]): record for _, record in items}
    screens = []
    for stems, names in groups:
        texts = {name: plans[name] for name in names if name in plans}
        if texts and all(NO_BASE_SCREEN.search(text) for text in texts.values()):
            continue
        for stem in stems:
            heads = [
                record
                for width in WIDTHS
                if view_of(record := by_image.get(f"{stem}-{width}.png", {}))
                is not None
            ]
            if heads:
                screens.append((stem, heads, texts))
    if not screens:
        return None
    if not (base := point()):
        return "the base commit of this branch is unknown, so no capture can show whether the change makes a screen worse; fetch the base branch"
    from capture_fresh import ask_changes

    ask_changes(root, {str(record.get("commit")) for _, record in items}, base)
    lines: list[str] = []
    for stem, heads, texts in screens:
        found = _screen_problem(
            root,
            base,
            stem,
            heads,
            lambda texts=texts: _mock_set(evidence, texts, items),
            items,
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
