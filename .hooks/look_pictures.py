"""Which screen a look picture shows: its file name and the route of its capture, from the capture records read once, and how a stored picture matches a new one."""

from pathlib import Path
from typing import NamedTuple

Picture = tuple[str, str]
Capture = dict[str, object]
Captures = list[Capture]


class CaptureInputs(NamedTuple):
    rings: list[dict[str, int]]
    values: str
    note: str
    measurement_key: str


class Pictures:
    """The capture records, read once, that tell which screen a picture shows: its file name and the route of its capture."""

    def __init__(self, captures: list[dict[str, object]]) -> None:
        self.captures = captures
        self.by_digest: dict[str, Captures] = {}
        for record in captures:
            self.by_digest.setdefault(str(record.get("sha256")), []).append(record)
        self._inputs: dict[tuple[str, str], CaptureInputs] = {}
        self._current: dict[tuple[Path, str, str, str], Captures] = {}
        self.aliases: dict[str, str] = {}
        self._families: dict[str, str] = {}
        self._current: dict[str, str] = {}
        self._family_routes: dict[tuple[str, str], set[str] | None] = {}
        self._exact: dict[tuple[str, str], str] = {}
        self._routes: dict[str, set[str]] = {}
        self._named: set[str] = set()
        for record in self.captures:
            file = str(record.get("image"))
            digest = str(record.get("sha256"))
            route = record.get("route")
            route = route if isinstance(route, str) else ""
            self._exact.setdefault((file, digest), route)
            self._named.add(file)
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
        current = self._current.get(file, file)
        if (current, digest) in self._exact:
            return self._exact[(current, digest)]
        routes = self._family_routes.get((file, digest), self._routes.get(digest))
        if routes is None:
            return stored
        if current in self._named or len(routes) != 1:
            return ""
        return next(iter(routes))

    def picture(self, file: str, digest: str, stored: str = "") -> Picture:
        file = self._families.get(file, file)
        return file, self.route(file, digest, stored)

    def entry(self, item: dict[str, object]) -> Picture:
        """The picture of a stored image entry: from the capture of its file name and digest, with the route that the entry stored as the fallback."""
        file, stored = _stored_picture(item)
        return self.picture(file, str(item.get("sha256") or ""), stored)

    def set_renames(
        self,
        current: list[tuple[str, str]],
        read: list[list[dict[str, object]]],
        before: set[str],
    ) -> None:
        if not read:
            return
        files: dict[str, int] = {}
        digests: dict[str, int] = {}
        for file, digest in current:
            files[file] = files.get(file, 0) + 1
            digests[digest] = digests.get(digest, 0) + 1
        self._families = _families(read, set(files))
        present = {self._families.get(file, file) for file in files}
        names = before.copy()
        earlier: dict[str, set[str]] = {}
        newest: dict[str, tuple[str, str]] = {}
        for run in read:
            for item in run:
                name, route = _stored_picture(item)
                names.add(name)
                family = self._families.get(name, name)
                digest = str(item.get("sha256") or "")
                earlier.setdefault(digest, set()).add(family)
                newest.setdefault(family, (digest, route))
        unknown = {
            str(item.get("sha256"))
            for item in self.captures
            if not isinstance(route := item.get("route"), str) or not route
        }
        candidates: dict[str, list[str]] = {}
        for file, digest in current:
            route = self._exact.get((file, digest), "")
            found = earlier.get(digest, set())
            if (
                file in names
                or files[file] != 1
                or digests[digest] != 1
                or not route
                or digest in unknown
                or self._routes[digest] != {route}
                or len(found) != 1
            ):
                continue
            (family,) = found
            if family not in present and newest[family] == (digest, route):
                candidates.setdefault(family, []).append(file)
        self.aliases = {
            matches[0]: family
            for family, matches in candidates.items()
            if len(matches) == 1
        }
        self._families.update(self.aliases)
        if self._families:
            self._current = {
                self._families[file]: file for file in files if file in self._families
            }
            self._index_family_routes(earlier)

    def _index_family_routes(self, earlier: dict[str, set[str]]) -> None:
        sources: dict[str, dict[str, str]] = {}
        hidden: dict[tuple[str, str], set[str]] = {}
        for (file, digest), route in self._exact.items():
            sources.setdefault(digest, {})[file] = route
            family = self._families.get(file, file)
            current = self._current.get(family, family)
            if file != current and family in earlier.get(digest, set()):
                hidden.setdefault((family, digest), set()).add(file)
        for (family, digest), names in hidden.items():
            records = sources[digest]
            visible = records.keys() - names
            self._family_routes[family, digest] = (
                {records[name] for name in visible if records[name]}
                if visible
                else None
            )

    def best_match(
        self, picture: Picture, held: list[list[tuple[dict[str, object], Picture]]]
    ) -> int | None:
        fallback = None
        for index, entries in enumerate(held):
            for item, earlier in entries:
                level = same_picture(earlier, picture)
                if level == 2:
                    # Hiding a capture cannot promote an older read over a newer fallback.
                    key = earlier[0], str(item.get("sha256") or "")
                    if (
                        fallback is not None
                        and key in self._family_routes
                        and self._family_routes[key] is None
                    ):
                        return fallback
                    return index
                elif level and fallback is None:
                    fallback = index
        return fallback


def _families(read: list[list[dict[str, object]]], seen: set[str]) -> dict[str, str]:
    links: dict[str, set[str]] = {}
    for run in read:
        seen.update(str(item.get("file")) for item in run)
        for item in run:
            old = item.get("was")
            if isinstance(old, str) and old and old not in seen:
                new = str(item.get("file"))
                links.setdefault(new, set()).add(old)
                links.setdefault(old, set()).add(new)
    families: dict[str, str] = {}
    if not links:
        return families
    for name in (str(item.get("file")) for run in read for item in run):
        if name not in links or name in families:
            continue
        pending = {name}
        while pending:
            member = pending.pop()
            families[member] = name
            pending.update(links[member] - families.keys())
    return families


def _stored_picture(item: dict[str, object]) -> Picture:
    file = str(item.get("file"))
    shown = str(item.get("picture") or "")
    return file, shown[len(file) + 1 :] if shown.startswith(f"{file} ") else ""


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
