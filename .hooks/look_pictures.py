"""Which screen a look picture shows: its file name, the route of its capture and its bytes, from the capture records read once, and how a stored picture matches a new one."""

from collections.abc import Iterable
from pathlib import Path
from typing import NamedTuple

Capture = dict[str, object]
Captures = list[Capture]


class CaptureInputs(NamedTuple):
    rings: list[dict[str, int]]
    values: str
    note: str
    measurement_key: str


class Picture(NamedTuple):
    """A picture: its file name, the route that its capture names now, its bytes and, for a stored entry, the route that the earlier read stored."""

    file: str
    route: str
    digest: str
    stored: str = ""


class Pictures:
    """The capture records, read once, that tell which screen a picture shows: its file name and the route of its capture."""

    def __init__(self, captures: list[dict[str, object]]) -> None:
        self.captures = captures
        self.by_digest: dict[str, Captures] = {}
        self._inputs: dict[tuple[str, str], CaptureInputs] = {}
        self._current: dict[tuple[Path, str, str, str], Captures] = {}
        self._exact: dict[tuple[str, str], str] = {}
        self._routes: dict[str, set[str]] = {}
        self._named: set[str] = set()
        for record in captures:
            name, digest = str(record.get("image")), str(record.get("sha256"))
            self.by_digest.setdefault(digest, []).append(record)
            route = record.get("route")
            route = route if isinstance(route, str) else ""
            self._exact.setdefault((name, digest), route)
            self._named.add(name)
            routes = self._routes.setdefault(digest, set())
            if route:
                routes.add(route)

    @classmethod
    def read(cls, root: Path | None) -> "Pictures":
        if root is None:
            return cls([])
        from project_files import keep
        from ui_proof import KEPT_CAPTURES, browser_record_files

        folder = KEPT_CAPTURES.get() or root / ".hard-eng/browser"
        return keep(
            "records",
            ("look pictures", str(folder)),
            lambda: cls([record for _, record in browser_record_files(root)]),
        )

    def current(
        self, root: Path, head: str, file: str, digest: str, *, unique: bool = False
    ) -> Capture | None:
        key = (root, head, file, digest)
        if key not in self._current:
            self._current[key] = current_captures(
                root, head, file, self.by_digest.get(digest, [])
            )
        closest = self._current[key]
        if unique and len(closest) > 1:
            from ui_regress import _same_screen

            first = closest[0]
            if any(
                not (_same_screen(record, first) and _same_screen(first, record))
                for record in closest[1:]
            ):
                return None
        return next(iter(closest), None)

    def files(
        self, root: Path | None, head: str, digests: list[str], files: list[str]
    ) -> list[str]:
        """Use the current capture's file when equal bytes have several records."""
        return [
            str(capture["image"])
            if root
            and head
            and len(self.by_digest.get(digest, [])) > 1
            and (capture := self.current(root, head, file, digest))
            else file
            for digest, file in zip(digests, files, strict=True)
        ]

    def inputs(self, digest: str, file: str) -> CaptureInputs:
        matches = self.by_digest.get(digest, [])
        named = file if (file, digest) in self._exact else ""
        key = (digest, named)
        if key not in self._inputs:
            self._inputs[key] = capture_inputs(matches, digest, named)
        return self._inputs[key]

    def scope_route(self, digest: str) -> str:
        routes = {
            route
            for record in self.by_digest.get(digest, [])
            if isinstance(route := record.get("route"), str)
        }
        return routes.pop() if len(routes) == 1 else ""

    def route(self, file: str, digest: str, stored: str = "") -> str:
        """The route of the capture record of this file name and digest. With none: a renamed copy takes the route of its bytes when they name one route; a name that a capture of other bytes took again, or bytes that no capture holds, keep the stored route. Empty when the route is not known."""
        if (file, digest) in self._exact:
            return self._exact[(file, digest)]
        routes = self._routes.get(digest)
        if routes is None:
            return stored
        if file in self._named or len(routes) != 1:
            return ""
        return next(iter(routes))

    def picture(self, file: str, digest: str, stored: str = "") -> Picture:
        return Picture(file, self.route(file, digest, stored), digest)

    def entry(self, item: dict[str, object]) -> Picture:
        """The picture of a stored image entry: from the capture of its file name and digest, with the route that the entry stored as the fallback."""
        file = str(item.get("file"))
        shown = str(item.get("picture") or "")
        stored = shown[len(file) + 1 :] if shown.startswith(f"{file} ") else ""
        found = self.picture(file, str(item.get("sha256") or ""), stored)
        return found._replace(stored=stored or found.route)


def shown_picture(picture: Picture) -> str:
    """The picture as an image entry stores it."""
    return f"{picture.file} {picture.route}" if picture.route else picture.file


def twins(pictures: Iterable[Picture]) -> frozenset[str]:
    """The bytes that more than one of these pictures hold."""
    seen: set[str] = set()
    return frozenset(
        each.digest for each in pictures if each.digest in seen or seen.add(each.digest)
    )


def same_picture(stored: Picture, new: Picture, by_bytes: bool = True) -> int:
    """2 when both have the same file name and the same known route, or (when `by_bytes`) the same bytes and the same known route under any file name, for a stored entry both by its capture now and by the route that its read stored; 1 for the same file name where a route is not known (a fallback); else 0."""
    if (
        by_bytes
        and stored.digest == new.digest
        and new.route
        and stored.route == new.route
        and stored.stored in ("", new.route)
    ):
        return 2
    if stored.file != new.file:
        return 0
    if stored.route and stored.route == new.route:
        return 2
    return int(not stored.route or not new.route)


def best_match(
    picture: Picture, held: list[list[Picture]], twinned: frozenset[str] = frozenset()
) -> int | None:
    """The first of `held` (newest first) that holds the same picture; with none, the first that holds a fallback match. Bytes match only when no list of `held` and no picture of `twinned` holds them twice, so no Fail text moves to another frame."""
    fallback = None
    for index, pictures in enumerate(held):
        by_bytes = picture.digest not in twinned | twins(pictures)
        level = max(
            (same_picture(each, picture, by_bytes) for each in pictures), default=0
        )
        if level == 2:
            return index
        if level and fallback is None:
            fallback = index
    return fallback


def matched_name(
    stored: Picture, current: dict[str, Picture], twinned: frozenset[str] = frozenset()
) -> str:
    """The name of the picture of this run that a stored entry is, preferring a match over a fallback; empty for none. Bytes match only when no picture of `twinned` and no two pictures of this run hold them."""
    by_bytes = stored.digest not in twinned | twins(current.values())
    levels = {
        name: same_picture(stored, picture, by_bytes)
        for name, picture in current.items()
    }
    best = max(levels.values(), default=0)
    return (
        next((name for name, level in levels.items() if level == best), "")
        if best
        else ""
    )


def _valid_ring_box(box: object) -> dict[str, int] | None:
    if not isinstance(box, dict):
        return None
    x, y, w, h = (box.get(key) for key in ("x", "y", "w", "h"))
    if not (type(x) is int and type(y) is int and type(w) is int and type(h) is int):
        return None
    return {"x": x, "y": y, "w": w, "h": h} if w > 0 and h > 0 else None


def capture_records(root: Path | None) -> Captures:
    """The `.hard-eng/browser` capture records, read once; none without a root."""
    return Pictures.read(root).captures


def nearest_captures(root: Path, head: str, records: Captures) -> Captures:
    """The captures from the nearest commit."""
    if len(records) < 2:
        return records
    from project_files import keep
    from update_pr import git_lines

    commits = {str(record["commit"]) for record in records}

    def distance(commit: str) -> float:
        lines = keep(
            "records",
            ("capture distance", str(root), commit, head),
            lambda: git_lines(root, "rev-list", "--count", f"{commit}..{head}"),
        )
        return int(lines[0]) if lines else float("inf")

    if head in commits:
        commits = {head}
    elif len(commits) > 1:
        distances = {commit: distance(commit) for commit in commits}
        best = min(distances.values())
        commits = {commit for commit, value in distances.items() if value == best}
    return [record for record in records if record["commit"] in commits]


def current_captures(root: Path, head: str, file: str, records: Captures) -> Captures:
    from capture_fresh import capture_current
    from ui_regress import _same_screen

    if len(records) > 1 and (
        own := next((record for record in records if record.get("image") == file), None)
    ):
        records = [record for record in records if _same_screen(record, own)]
    at_head = [
        record
        for record in records
        if record.get("commit") == head
        and capture_current(root, record, head, allow_dirty=True)
    ]
    current = at_head or [
        record
        for record in records
        if capture_current(root, record, head, allow_dirty=True)
    ]
    closest = nearest_captures(root, head, current)
    return [record for record in closest if record.get("image") == file] or closest


def with_bytes(captures: Captures, digest: str, file: str = "") -> Captures:
    """The capture of this file with these bytes, or for an unnamed copy the matching records in file order."""
    matches = [item for item in captures if item.get("sha256") == digest]
    return [item for item in matches if file and item.get("image") == file] or matches


def confirmed_ring_boxes(
    captures: Captures, digest: str, file: str = ""
) -> list[dict[str, int]]:
    """Confirmed `--ring` pixel boxes from the capture record matching `digest`."""
    for item in with_bytes(captures, digest, file):
        if not isinstance(raw := item.get("ring_boxes"), list):
            continue
        boxes = [valid for entry in raw if (valid := _valid_ring_box(entry))]
        if boxes:
            return boxes
    return []


def measured_of(
    captures: Captures, digest: str, file: str = ""
) -> dict[str, object] | None:
    for item in with_bytes(captures, digest, file):
        values = item.get("measured")
        if isinstance(values, dict):
            return values
    return None


def capture_note(captures: Captures, digest: str, file: str = "") -> str:
    """The size of the image and of the screen it was taken on, from the capture record with this digest."""
    for item in with_bytes(captures, digest, file):
        image, screen = item.get("image_height"), item.get("viewport_height")
        if isinstance(image, int) and screen:
            steps = item.get("steps")
            after = (
                f", after {', '.join(map(str, steps))}"
                if isinstance(steps, list) and steps
                else ""
            )
            return f"{image} px tall, screen {screen} px{after}"
    return ""


def capture_inputs(captures: Captures, digest: str, file: str) -> CaptureInputs:
    import json
    from hashlib import sha256

    from look_facts import measured_text

    measured = measured_of(captures, digest, file)
    return CaptureInputs(
        confirmed_ring_boxes(captures, digest, file),
        measured_text(measured) if measured else "",
        capture_note(captures, digest, file),
        sha256(json.dumps(measured, sort_keys=True).encode()).hexdigest()
        if measured
        else "",
    )


def key_lines(frames: dict[str, dict[str, object] | None]) -> str:
    """The key lines of each image that has measured values, by image name."""
    from look_facts import key_text

    return "\n".join(
        f"{name}:\n{text}"
        for name, frame in frames.items()
        if frame and (text := key_text(frame))
    )


def image_inputs(
    root: Path | None,
    names: list[str],
    digests: list[str],
    files: list[str] | None = None,
) -> tuple[dict[str, list[dict[str, int]]], dict[str, str], dict[str, str]]:
    """The ring boxes, measured values and capture notes that the reviewer reads for each image. A recorded file uses only its own capture."""
    known = Pictures.read(root)
    ringed: dict[str, list[dict[str, int]]] = {}
    values: dict[str, str] = {}
    notes: dict[str, str] = {}
    for name, digest, file in zip(
        names, digests, files or [""] * len(names), strict=True
    ):
        inputs = known.inputs(digest, file)
        if inputs.rings:
            ringed[name] = inputs.rings
        if inputs.values:
            values[name] = inputs.values
        if inputs.note:
            notes[name] = inputs.note
    return ringed, values, notes
