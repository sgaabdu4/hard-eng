"""Which screen a look picture shows: its file name and the route of its capture, from the capture records read once, and how a stored picture matches a new one."""

from pathlib import Path
from typing import cast

Picture = tuple[str, str]
type Captures = list[dict[str, object]]


class Pictures:
    """The capture records, read once, that tell which screen a picture shows: its file name and the route of its capture."""

    def __init__(self, captures: list[dict[str, object]]) -> None:
        self.captures = captures
        self._exact: dict[tuple[str, str], str] = {}
        self._routes: dict[str, set[str]] = {}
        self._named: set[str] = set()
        for record in captures:
            name, digest = str(record.get("image")), str(record.get("sha256"))
            route = record.get("route")
            route = route if isinstance(route, str) else ""
            self._exact.setdefault((name, digest), route)
            self._named.add(name)
            routes = self._routes.setdefault(digest, set())
            if route:
                routes.add(route)

    @classmethod
    def read(cls, root: Path) -> "Pictures":
        from ui_proof import browser_record_files

        return cls([record for _, record in browser_record_files(root)])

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
        return file, self.route(file, digest, stored)

    def entry(self, item: dict[str, object]) -> Picture:
        """The picture of a stored image entry: from the capture of its file name and digest, with the route that the entry stored as the fallback."""
        file = str(item.get("file"))
        shown = str(item.get("picture") or "")
        stored = shown[len(file) + 1 :] if shown.startswith(f"{file} ") else ""
        return self.picture(file, str(item.get("sha256") or ""), stored)


def shown_picture(picture: Picture) -> str:
    """The picture as an image entry stores it."""
    file, route = picture
    return f"{file} {route}" if route else file


def same_picture(stored: Picture, new: Picture) -> int:
    """2 when both have the same file name and the same known route, 1 for the same file name where a route is not known (a fallback), else 0."""
    if stored[0] != new[0]:
        return 0
    if stored[1] and stored[1] == new[1]:
        return 2
    return int(not stored[1] or not new[1])


def best_match(picture: Picture, held: list[list[Picture]]) -> int | None:
    """The first of `held` (newest first) that holds the same picture; with none, the first that holds a fallback match."""
    fallback = None
    for index, pictures in enumerate(held):
        level = max((same_picture(each, picture) for each in pictures), default=0)
        if level == 2:
            return index
        if level and fallback is None:
            fallback = index
    return fallback


def matched_name(stored: Picture, current: dict[str, Picture]) -> str:
    """The name of the picture of this run that a stored entry is, preferring a match over a fallback; empty for none."""
    levels = {name: same_picture(stored, picture) for name, picture in current.items()}
    best = max(levels.values(), default=0)
    return (
        next((name for name, level in levels.items() if level == best), "")
        if best
        else ""
    )


def _valid_ring_box(box: object) -> dict[str, int] | None:
    if not isinstance(box, dict):
        return None
    values = [box.get(key) for key in ("x", "y", "w", "h")]
    if not all(isinstance(v, int) and not isinstance(v, bool) for v in values):
        return None
    x, y, w, h = cast(list[int], values)
    return {"x": x, "y": y, "w": w, "h": h} if w > 0 and h > 0 else None


def capture_records(root: Path | None) -> Captures:
    """The `.hard-eng/browser` capture records, read once; none without a root."""
    if root is None:
        return []
    from ui_proof import browser_record_files

    return [item for _, item in browser_record_files(root)]


def confirmed_ring_boxes(captures: Captures, digest: str) -> list[dict[str, int]]:
    """Confirmed `--ring` pixel boxes from the capture record matching `digest`."""
    for item in captures:
        if item.get("sha256") != digest or not isinstance(
            raw := item.get("ring_boxes"), list
        ):
            continue
        boxes = [valid for entry in raw if (valid := _valid_ring_box(entry))]
        if boxes:
            return boxes
    return []


def measured_of(captures: Captures, digest: str) -> dict[str, object] | None:
    for item in captures:
        values = item.get("measured")
        if item.get("sha256") == digest and isinstance(values, dict):
            return cast(dict[str, object], values)
    return None


def capture_note(captures: Captures, digest: str) -> str:
    """The size of the image and of the screen it was taken on, from the capture record with this digest."""
    for item in captures:
        image, screen = item.get("image_height"), item.get("viewport_height")
        if item.get("sha256") == digest and isinstance(image, int) and screen:
            steps = item.get("steps")
            after = (
                f", after {', '.join(map(str, steps))}"
                if isinstance(steps, list) and steps
                else ""
            )
            return f"{image} px tall, screen {screen} px{after}"
    return ""


def recorded_values(captures: Captures, digest: str) -> str:
    """The measured facts of the image with this digest, by element, with what each check covered."""
    from look_facts import measured_text

    values = measured_of(captures, digest)
    return measured_text(values) if values else ""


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
) -> tuple[dict[str, list[dict[str, int]]], dict[str, str], dict[str, str]]:
    """The ring boxes, the measured values and the capture notes that the reviewer reads for each image, from one read of the capture records."""
    captures = capture_records(root)
    ringed: dict[str, list[dict[str, int]]] = {}
    values: dict[str, str] = {}
    notes: dict[str, str] = {}
    for name, digest in zip(names, digests, strict=True):
        if boxes := confirmed_ring_boxes(captures, digest):
            ringed[name] = boxes
        if text := recorded_values(captures, digest):
            values[name] = text
        if note := capture_note(captures, digest):
            notes[name] = note
    return ringed, values, notes
