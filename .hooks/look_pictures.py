"""Which screen a look picture shows: its file name and the route of its capture, from the capture records read once, and how a stored picture matches a new one."""

from collections import Counter
from collections.abc import Callable, Iterable, Mapping
from copy import copy
from pathlib import Path
from typing import TYPE_CHECKING, NamedTuple, cast

if TYPE_CHECKING:
    from look_ends import Delta

Picture = tuple[str, str]
Capture = dict[str, object]
Captures = list[Capture]
Read = tuple[dict[str, object], dict[str, object]]
Held = list[tuple[dict[str, object], Picture]]
DELTA_NOTICE = (
    "Hard Eng: look: the design documents changed since the read of {count} pictures "
    "whose own inputs are equal; each gets a design-delta read of the added and changed lines."
)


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
        self._inputs: dict[tuple[str, str], CaptureInputs] = {}
        self._current: dict[tuple[Path, str, str, str], Captures] = {}
        self.aliases: dict[str, str] = {}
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
        return self.aliases.get(file, file), self.route(file, digest, stored)

    def entry(self, item: dict[str, object], names: Iterable[str] = ()) -> Picture:
        """The picture of a stored image entry: from the capture of its file name and digest, with the route that the entry stored as the fallback. A carried entry under a new file name is the read that it carries: its stored picture starts with the earlier name, one of `names` or of the rename links of the run; with none of them, the whole stored picture is its name, never the new file name."""
        file, stored = _stored_picture(item)
        shown = str(item.get("picture") or "")
        if carried(item) and shown != file and not shown.startswith(f"{file} "):
            file, stored = shown, ""
            for name in sorted({*names, *self.aliases.values()}, key=len, reverse=True):
                if shown == name or shown.startswith(f"{name} "):
                    file, stored = name, shown[len(name) + 1 :]
                    break
        return self.picture(file, str(item.get("sha256") or ""), stored)

    def renames(
        self,
        current: list[tuple[str, str]],
        read: list[list[dict[str, object]]],
        before: set[str],
    ) -> dict[str, str]:
        """The earlier name of each picture of the run, (file name, digest) each, that is a rename of a picture read on the branch; no link changes this object."""
        links: dict[str, str] = {}
        if not read:
            return links
        files: dict[str, int] = {}
        digests: dict[str, int] = {}
        for file, digest in current:
            files[file] = files.get(file, 0) + 1
            digests[digest] = digests.get(digest, 0) + 1
        earlier: dict[str, set[Picture]] = {}
        versions: dict[str, set[str]] = {}
        for run in read:
            for item in run:
                name, route = _stored_picture(item)
                digest = str(item.get("sha256") or "")
                # A same-commit rename can overwrite the only read of the old name.
                old = item.get("was")
                names = (name, old) if isinstance(old, str) and old else (name,)
                for used in names:
                    earlier.setdefault(digest, set()).add((used, route))
                    versions.setdefault(used, set()).add(digest)
        unknown = {
            str(item.get("sha256"))
            for item in self.captures
            if not isinstance(route := item.get("route"), str) or not route
        }
        for file, digest in current:
            route = self._exact.get((file, digest), "")
            found = earlier.get(digest, set())
            if (
                file in before
                or file in versions
                or files[file] != 1
                or digests[digest] != 1
                or not route
                or digest in unknown
                or self._routes[digest] != {route}
                or len(found) != 1
            ):
                continue
            ((name, stored),) = found
            if name not in files and stored == route and versions[name] == {digest}:
                links[file] = name
        return links

    def held(self, records: list[dict[str, object]]) -> list[Held]:
        """The entries that each record judged, with their pictures; a skipped entry was not judged. A carried entry takes its read name from the file names of the entries that these records read."""
        names = {
            str(item.get("file"))
            for record in records
            for item in cast(list[dict[str, object]], record.get("images", []))
            if not carried(item)
        }
        return [
            [
                (item, self.entry(item, names))
                for item in cast(list[dict[str, object]], record.get("images", []))
                if "skipped" not in item
            ]
            for record in records
        ]

    @staticmethod
    def best_match(
        picture: Picture, held: list[Held], digest: str = ""
    ) -> tuple[int, dict[str, object]] | None:
        """The newest entry of this picture, carried or read, and the index of its record: it holds the design, the verdict and the points under which the branch last judged the picture. The same route goes before the same file name only (see `same_picture`); among entries of one record that match equally, the one with these bytes wins, so the order of the entries does not decide."""
        fallback: tuple[int, dict[str, object]] | None = None
        for index, pictures in enumerate(held):
            levels = [(same_picture(each, picture), item) for item, each in pictures]
            best = max((level for level, _ in levels), default=0)
            ties = [item for level, item in levels if best and level == best]
            if not ties:
                continue
            item = next((i for i in ties if i.get("sha256") == digest), ties[0])
            if best == 2:
                return index, item
            fallback = fallback or (index, item)
        return fallback

    @staticmethod
    def best_matches[K](
        pictures: Mapping[K, tuple[Picture, str]], held: list[Held]
    ) -> dict[K, tuple[int, dict[str, object]] | None]:
        """The newest entry of each current picture, (picture, digest) each (see `best_match`), with one earlier entry for at most one picture, so every order of `pictures` gives each the same answer. A match by the picture's own bytes stands. A match by name stands only when its record holds no other entry of that name at that level, no current picture holds its bytes, and no other current picture matches it by name. Any other match gives none: the picture gets the read of a picture with no state."""
        found = {
            key: Pictures.best_match(picture, held, digest)
            for key, (picture, digest) in pictures.items()
        }
        own = {
            key: at is not None and at[1].get("sha256") == pictures[key][1]
            for key, at in found.items()
        }
        taken = Counter(id(at[1]) for at in found.values() if at)

        def alone(key: K, at: tuple[int, dict[str, object]]) -> bool:
            picture = pictures[key][0]
            level = max(same_picture(each, picture) for _, each in held[at[0]])
            ties = [
                each for _, each in held[at[0]] if same_picture(each, picture) == level
            ]
            return len(ties) == 1 and taken[id(at[1])] == 1

        return {
            key: at if at is not None and (own[key] or alone(key, at)) else None
            for key, at in found.items()
        }


def carried(item: Mapping[str, object]) -> bool:
    """Whether an image entry was carried from an earlier record (see `look_records.combined`): its verdict and points are those of the read that it carries, under the name that read used."""
    return "carried_from" in item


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


def design_deltas(
    root: Path,
    head: str,
    point: str,
    images: list[Path],
    digests: list[str],
    keys: list[str],
    keyed: Callable[[str], list[str]],
    design: str,
    every: bool = False,
    links: Mapping[str, str] | None = None,
) -> tuple[dict[str, "Delta"], dict[str, str]]:
    """The design lines added or changed since the entry that last judged each picture on this branch, carried or read (see `_newest_reads`), when its own inputs equal that entry, by digest; and the key that holds back each picture. A picture whose design change only removed lines is wanted with the key of that read, so a clean counted read holds it back as when the design did not change, unless that read lists an old measured item on it (see `_old_items`); every other picture is wanted with its own key. `keyed` gives the keys of this run under another design digest. `links` are the rename links of the run (see `look_ends.rename_links`), so a renamed picture matches the read of its earlier name. With `every` (`look --all`) each picture gets a full read."""
    from look_records import unambiguous_keys

    wanted = unambiguous_keys(digests, keys)
    open_ = (
        set()
        if every
        else {digest for digest in digests if digests.count(digest) == 1}
        - _held_now(root, head, point, wanted)
    )
    known = copy(Pictures.read(root))
    known.aliases = dict(links or {})
    reads = _newest_reads(
        known,
        root,
        head,
        point,
        [(i.name, d) for i, d in zip(images, digests, strict=True) if d in open_],
    )
    if not reads:
        return {}, wanted
    since: dict[tuple[str, str], list[tuple[int, str, dict[str, object]]]] = {}
    record_of = {digest: record for digest, (record, _) in reads.items()}
    for index, digest in enumerate(digests):
        record, item = reads.get(digest, ({}, {}))
        old = str(record.get("design_doc") or "")
        if item and old != design:
            since.setdefault((str(record["head"]), old), []).append(
                (index, digest, item)
            )
    deltas: dict[str, Delta] = {}
    for (owner, old), rows in since.items():
        at_old, delta = keyed(old), _delta_since(root, owner, old)
        for index, digest, item in rows:
            if delta is None or at_old[index] != item.get("inputs"):
                continue
            if delta.lines:
                deltas[digest] = delta
            elif not _old_items(record_of[digest], item):
                wanted[digest] = str(item["inputs"])
    if deltas:
        print(DELTA_NOTICE.format(count=len(deltas)))
    return deltas, wanted


def _old_items(record: dict[str, object], item: dict[str, object]) -> bool:
    """Whether the record lists an old measured item on the frame of this entry, its place in the record as `look_ends.carry_uncounted` numbers it (see `look_ends.OLD_MEASURED`); any design change makes such an item count again, so its picture needs a read."""
    from look_ends import OLD_MEASURED

    entries = cast(list[dict[str, object]], record.get("images", []))
    place = next(n for n, entry in enumerate(entries, 1) if entry is item)
    return any(
        entry.get("reason") == OLD_MEASURED
        and str(entry.get("item")).partition(":")[0].strip() == f"image-{place}.png"
        for entry in cast(list[dict[str, object]], record.get("not_counted", []))
    )


def keys_under(
    root: Path | None,
    scope: str,
    digests: list[str],
    unmeasured: bool,
    decisions: list[str] | None,
    files: list[str],
    head: str,
) -> Callable[[str], list[str]]:
    """The keys of these images under any design digest (see `look_records.image_keys`), so a picture can be matched with a read under other design documents."""
    from look_records import image_keys

    return lambda design: image_keys(
        root, scope, design, digests, unmeasured, decisions, files, head
    )


def _held_now(root: Path, head: str, point: str, wanted: dict[str, str]) -> set[str]:
    """The digests whose newest record on this branch under the key of this run is of this head, or covers them with a counted pass (see `look_passes.held_back`), so the match of develop (see `look_records.covering_record`) decides them; a record that failed the picture, or whose pass is from before the branch work, leaves it to a design-delta read."""
    from look_passes import held_back
    from look_records import branch_records

    decided: set[str] = set()
    held: set[str] = set()
    for _, record in branch_records(root, head, ("clean", "findings", "partial")):
        for item in cast(list[dict[str, object]], record.get("images", [])):
            digest = str(item.get("sha256"))
            if digest not in decided and wanted.get(digest) == item.get("inputs"):
                decided.add(digest)
                if _covers(record, item, head) and (
                    record.get("head") == head
                    or held_back(root, head, point, record, {digest})
                ):
                    held.add(digest)
    return held


def _covers(record: dict[str, object], item: dict[str, object], head: str) -> bool:
    """Whether a record that holds this entry under the key of this run decides it as develop does: a record of this head, a clean one, the kept part of an unfinished one, or a findings record whose Fail items name another image."""
    from look_records import failing_images

    kept = cast(list[str], record.get("kept") or [])
    if kept:
        return item.get("name") in kept
    if record.get("head") == head or record.get("outcome") == "clean":
        return True
    failing = failing_images(record)
    return failing is not None and str(item.get("sha256")) not in failing


def _newest_reads(
    known: Pictures, root: Path, head: str, point: str, current: list[Picture]
) -> dict[str, Read]:
    """The record and entry that last judged each of these pictures, (file name, digest) each (see `Pictures.best_match`), by digest. The picture has none unless that entry holds these bytes, is marked read, is the only entry of these bytes in its record, which is of a head after the branch point, and is the newest entry on the branch with these bytes, so an entry that its run skipped leaves it with none."""
    from look_ends import heads_before
    from look_records import branch_records

    records = [record for _, record in branch_records(root, head)] if current else []
    before = heads_before(root, head, point, records)
    held = known.held(records)
    newest: dict[str, int] = {}
    for record in reversed(records):
        for item in cast(list[dict[str, object]], record.get("images", [])):
            newest[str(item.get("sha256"))] = id(item)
    found: dict[str, Read] = {}
    matches = known.best_matches(
        {
            (file, digest): (known.picture(file, digest), digest)
            for file, digest in current
        },
        held,
    )
    for (file, digest), judged in matches.items():
        record, item = (records[judged[0]], judged[1]) if judged else ({}, {})
        entries = cast(list[dict[str, object]], record.get("images", []))
        if (
            item.get("sha256") == digest
            and item.get("read") is True
            and newest.get(digest) == id(item)
            and [str(entry.get("sha256")) for entry in entries].count(digest) == 1
            and str(record.get("head")) not in before
        ):
            found[digest] = (record, item)
    return found


def _delta_since(root: Path, owner: str, old: str) -> "Delta | None":
    """The design lines added or changed since the commit `owner`, when its committed design documents have the digest `old` that its read used; None when they cannot be read back."""
    import look
    from look_ends import design_delta

    try:
        if look.design_hash(root, owner) != old:
            return None
        return design_delta(
            look._raw_design_sections(root, owner), look._raw_design_sections(root)
        )
    except ValueError:
        return None


def stamped(record: dict[str, object], keys: list[str], design: str) -> None:
    """Give each entry of the record that a run writes the key of this run, and the record the design digest of this run, also a code record of skipped pictures, so a carried entry sits in a record that names the design under which it holds. A picture held back after a design change that only removed lines so keeps its earlier read under the key of this run."""
    entries = cast(list[dict[str, object]], record["images"])
    for entry, key in zip(entries, keys, strict=True):
        entry["inputs"] = key
    if design:
        record["design_doc"] = design
    else:
        record.pop("design_doc", None)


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
