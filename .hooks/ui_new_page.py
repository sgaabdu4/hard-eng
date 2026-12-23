"""Old faults of the shared header, nav and footer on a new page: a new route has no base capture, so the base capture of another route at the same width shows them (#1479)."""

import json
from collections import Counter
from collections.abc import Mapping
from pathlib import Path, PurePosixPath
from typing import cast

from ui_regress import (
    FIX_SCREEN,
    NO_BASE_SCREEN,
    _base_steps,
    base_capture_recovery,
    clean_records,
)

SHARED_RULES = frozenset(
    (
        "tap-size",
        "text-size",
        "press-style",
        "off-scale-radius",
        "nested-radius",
        "off-scale-space",
        "motion-limits",
        "wrapped-label",
        "clipped-control",
    )
)
SAME_STATE = ("width", "start_scripts", "steps", "replay", "viewport_height")
STATE_FACTS = frozenset(("state", "state_route", "element_path"))


def new_page_problem(
    commits: tuple[Path, str, str],
    evidence: Path,
    record: Mapping[str, object],
    problem: str,
) -> str | None:
    """`problem`, the refusal of the findings of a record, unless a changed plan calls its route new. Then the refusal names no capture of that route, and a finding in the shared frame that the base capture of another route records is old: None when each finding is."""
    root, base, tip = commits
    route = str(record.get("route") or "")
    if not _new_route(root, base, tip, route):
        return problem
    findings = cast(list[dict[str, object]], record.get("findings") or [])
    frame = _frame(record)
    if not frame:
        return _own_faults(findings, frame)
    if held := _held_change(root, base, tip):
        return (
            f"{FIX_SCREEN}. The old faults of the shared header, nav or footer count only when the branch "
            f"edits no file that the base holds and no design file; it changes {held}"
        )
    shared = Counter(key for key, _, _ in frame)
    old = _base_frame(commits, evidence, record)
    matched = shared & old
    if sum(matched.values()) == len(findings):
        return None
    if not (left := [name for key, name, _ in frame if shared[key] > matched[key]]):
        return _own_faults(findings, frame)
    other: dict[str, object] = {
        "route": "/<existing-route>",
        **{key: record.get(key) for key in SAME_STATE},
    }
    steps = base_capture_recovery(root, base, tip, "frame", other) or _base_steps(
        base, "frame", other
    )
    own = f". {rest}" if (rest := _own_names(findings, frame)) else ""
    return (
        f"{FIX_SCREEN}. No base capture of another route at {record.get('width')} px records "
        f"{_listed(left)}. When an existing route shows the same faults in its shared header, nav or footer, "
        f"take its capture so they count as old: {steps}{_replay_route(record)}{own}"
    )


def _own_faults(
    findings: list[dict[str, object]],
    frame: list[tuple[str, str, dict[str, object]]],
) -> str:
    """The refusal for the findings that no base capture can count as old."""
    return f"{FIX_SCREEN}. {_own_names(findings, frame)}"


def _own_names(
    findings: list[dict[str, object]],
    frame: list[tuple[str, str, dict[str, object]]],
) -> str:
    framed = [item for _, _, item in frame]
    own = [_name(item) for item in findings if item not in framed]
    return (
        f"These findings are not old faults of the shared header, nav or footer: {_listed(own)}"
        if own
        else ""
    )


def _replay_route(record: Mapping[str, object]) -> str:
    """The route of the states file entry, which the step of a replay leaves to the head capture."""
    replay = record.get("replay")
    steps = isinstance(replay, dict) and (
        replay.get("steps") or replay.get("steps_hash")
    )
    return (
        ". Here the states file entry opens `<url>/<existing-route>`" if steps else ""
    )


def _name(item: Mapping[str, object]) -> str:
    return f"{item['rule']} at {item['at']}" if "at" in item else str(item["rule"])


def _listed(names: list[str]) -> str:
    unique = sorted(set(names))
    more = f" and {len(unique) - 5} more" if len(unique) > 5 else ""
    return ", ".join(unique[:5]) + more


def _new_route(root: Path, base: str, tip: str, route: str) -> bool:
    """Whether each changed plan that names the route on its `Surface:` line calls it New, and one does. The path of commits that the refusal already keeps lists each changed file while no commit of it is a merge."""
    from capture_fresh import tree_changes, update_chain
    from plans import is_plan_path
    from ui_plan_owner import section_routes
    from ui_proof import on_route, reference_section

    kinds: list[bool] = []
    rows = update_chain(root, base, tip).values()
    straight = rows and all(len(parents) == 1 for parents, _ in rows)
    changed = (
        {name for _, names in rows for name in names}
        if straight
        else tree_changes(root, base, tip) or ()
    )
    for name in sorted(changed):
        if not is_plan_path(Path(name)) or not (root / name).is_file():
            continue
        section = reference_section((root / name).read_text())
        if any(on_route(route, item) for item in section_routes(section)[0]):
            kinds.append(bool(NO_BASE_SCREEN.search(section)))
    return bool(route) and bool(kinds) and all(kinds)


def _held_change(root: Path, base: str, tip: str) -> str:
    """The first file that can change a screen and is not new on the branch, or a design file that differs from the base, at the tip or in the checkout; an empty text when there is none, so the shared frame is the one of the base."""
    from project_files import keep

    return keep(
        "records",
        ("held_change", str(root), base, tip),
        lambda: _read_held_change(root, base, tip),
    )


def _read_held_change(root: Path, base: str, tip: str) -> str:
    """The capture tool is left out: which base captures count after a change of it is judged where they are read."""
    from capture_fresh import (
        committed_plan_folders,
        screen_neutral,
        tool_file,
        ui_patterns,
    )
    from look import DESIGN_DOC_NAMES
    from plan_texts import batch_git_blobs
    from project_files import git_stdout

    specs = {f"{base}:{name}": name for name in DESIGN_DOC_NAMES}
    held = batch_git_blobs(root, list(specs))
    for spec, name in specs.items():
        path = root / name
        if (path.read_bytes() if path.is_file() else None) != held.get(spec):
            return name
    listing = ["diff", "--name-only", "--no-renames", "--diff-filter=a"]
    changed = ""
    for ends in ([base, tip], [base]):
        names = git_stdout(
            root, *listing, "--ignore-submodules=none", "-z", *ends, "--"
        )
        if names is None:
            return "files that git could not read"
        changed += names
    patterns = ui_patterns(root)
    folders = committed_plan_folders(root, tip)
    return next(
        (
            name
            for name in changed.split("\0")
            if name
            and not tool_file(name)
            and (
                PurePosixPath(name).name in DESIGN_DOC_NAMES
                or not screen_neutral(name, patterns, folders)
            )
        ),
        "",
    )


def _frame(
    record: Mapping[str, object],
) -> list[tuple[str, str, dict[str, object]]]:
    """Each finding of the shared frame as (its part and facts, its name, itself): a rule whose label names the one faulty element, on a label that the capture saw only in one shared part. The reduced-motion run comes after the capture noted its parts, so its findings count for none."""
    measured = record.get("measured")
    parts = measured.get("shared_parts") if isinstance(measured, dict) else None
    if not isinstance(parts, dict):
        return []
    return [
        (
            json.dumps([part, item], sort_keys=True),
            f"{_name(item)} in the {part}",
            item,
        )
        for item in cast(list[dict[str, object]], record.get("findings") or [])
        if item.get("rule") in SHARED_RULES
        and not STATE_FACTS & item.keys()
        and item.get("why") != "reduced-motion"
        and (part := parts.get(str(item.get("at"))))
    ]


def _base_frame(
    commits: tuple[Path, str, str], evidence: Path, record: Mapping[str, object]
) -> Counter[str]:
    """The faults of the shared frame in the base captures of other routes at the width of the record, each as often as the one capture that shows it most."""
    from capture_fresh import newest_captures

    root, base, tip = commits
    others = (
        other
        for _, other in clean_records(evidence)
        if other.get("width") == record.get("width")
        and other.get("route")
        and other.get("route") != record.get("route")
    )
    found: Counter[str] = Counter()
    for other in newest_captures(root, base, tip, others, require_ancestor=True):
        found |= Counter(key for key, _, _ in _frame(other))
    return found
