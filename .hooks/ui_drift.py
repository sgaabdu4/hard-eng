"""One repeated part drawn the same way on every captured screen, and a shared library change shown on more than one screen."""

import fnmatch
import json
from collections.abc import Iterable, Mapping, Sequence
from pathlib import Path
from typing import cast

TOLERANCE_PX = 1
PROPERTIES = ("padding", "gap", "radius", "offset")


def measured_parts(record: Mapping[str, object]) -> list[Mapping[str, object]]:
    measured = record.get("measured")
    parts = measured.get("parts") if isinstance(measured, dict) else None
    return cast(list[Mapping[str, object]], parts) if isinstance(parts, list) else []


def values_of(part: Mapping[str, object], name: str) -> list[float | None]:
    value = part.get(name)
    return cast(list[float | None], value if isinstance(value, list) else [value])


def drift_problem(records: Sequence[Mapping[str, object]]) -> str | None:
    """The first part that two records at one width draw with a length more than 1px apart, naming both images; parts match when region, tag and role, list container, lead size, line count and control count match."""
    seen: dict[tuple[object, str], list[tuple[str, Mapping[str, object]]]] = {}
    for record in records:
        for part in measured_parts(record):
            key = (record.get("width"), json.dumps(part.get("key")))
            seen.setdefault(key, []).append((str(record["image"]), part))
    for (width, _), entries in sorted(seen.items(), key=lambda item: str(item[0])):
        for index, (first, a) in enumerate(entries):
            for second, b in entries[index + 1 :]:
                if first == second:
                    continue
                for name in PROPERTIES:
                    for x, y in zip(
                        values_of(a, name), values_of(b, name), strict=False
                    ):
                        if (
                            x is not None
                            and y is not None
                            and abs(x - y) > TOLERANCE_PX
                        ):
                            return (
                                f"{first} and {second} draw the same part ({a.get('at')}) with {name} {x:g} against {y:g} at {width} px; "
                                "use one part on both screens, or give one of them a different region or structure"
                            )
    return None


def library_file(root: Path, visible: Iterable[str]) -> str | None:
    """The first visible changed file in the shared UI library, whose change shows on every screen that uses it."""
    from capture_fresh import ui_patterns

    patterns = ui_patterns(root, "ui_library")
    return next(
        (
            name
            for name in sorted(visible)
            if any(fnmatch.fnmatchcase(name, pattern) for pattern in patterns)
        ),
        None,
    )


def library_problem(
    hit: str | None,
    routes: Sequence[str] | None,
    records: Sequence[Mapping[str, object]],
) -> str | None:
    """A visible change to a shared library file `hit` shows on many screens: the Surface of the visual plan names 2 or more routes, and each has a capture. `routes` is None when no visual plan judges the change."""
    if routes is None or hit is None:
        return None
    from ui_proof import on_route

    if len(routes) < 2:
        return (
            f"{hit} is in the shared UI library, so the change shows on many screens; "
            "the plan's Surface must name 2 or more routes, and each needs a `browser capture`"
        )
    for route in routes:
        if not any(on_route(str(record.get("route", "")), route) for record in records):
            return f"{hit} is in the shared UI library, but no capture shows the route {route}; capture every route that the plan's Surface names"
    return None


def current_records(
    root: Path, head: str, evidence: Path, *, allow_dirty: bool = False
) -> list[Mapping[str, object]]:
    """The browser records of the evidence folder that count at the head."""
    from capture_fresh import capture_current
    from ui_proof import browser_record_files

    return [
        record
        for _, record in browser_record_files(evidence)
        if capture_current(root, record, head, allow_dirty=allow_dirty)
    ]


def screens_problem(
    root: Path,
    head: str,
    evidence: Path,
    library: str | None,
    routes: Sequence[str] | None,
    *,
    allow_dirty: bool = False,
) -> str | None:
    """The drift between the current captures, then the library route rule for the changed library file `library`."""
    records = current_records(root, head, evidence, allow_dirty=allow_dirty)
    return drift_problem(records) or library_problem(library, routes, records)
