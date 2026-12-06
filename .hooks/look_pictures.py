"""Which screen a look picture shows: its file name and the route of its capture, from the capture records read once, and how a stored picture matches a new one."""

from pathlib import Path

Picture = tuple[str, str]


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
