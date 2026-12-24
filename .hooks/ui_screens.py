"""Which pair of a plan's unchanged line answers for each changed screen file: by the route of a page file, by the pages that import a part, or by the file that the pair names."""

from collections.abc import Iterable, Mapping, Sequence
from pathlib import Path, PurePosixPath
from typing import NamedTuple
from urllib.parse import unquote

from plan_features import feature, routed_screens
from project_files import git_stdout
from ui_exempt import IMPORTER_SUFFIXES, importers
from ui_plan_owner import owner_lines
from ui_proof import (
    NOT_APPLICABLE,
    Problem,
    Problems,
    _stem,
    browser_record_files,
    reference_section,
)
from ui_unchanged import Pair, unchanged_pairs

FRAMES = frozenset(
    ("layout", "template", "loading", "error", "not-found", "_app", "_document")
)
LANGUAGE_PARTS = ("[locale]", "[lang]", "[language]", "[lng]")
WORD_ENDS = "`.,;:()\"'"
MORE_PAIRS = (
    "the unchanged line can hold more pairs, each with its own text: "
    "`N/A — unchanged: ![Before](<file>) ![After](<file>) — /a; ![Before](<file>) ![After](<file>) — /b`; "
    "when no route can be read, or the page does not open at its route, end the text of a pair with the path of the file that it shows, "
    "as in `— /a, shows src/a.tsx` (one pair shows one screen file, with any number of other files or folders); "
    "a screen that does change needs a real ux_reference"
)


def _fits(parts: list[str], route: list[str]) -> bool:
    """Whether the parts of a page address are this route: `[a]` is one part, `[...a]` one or more, `[[...a]]` any number and `[[a]]` at most one."""
    if not route:
        return not parts
    head, rest = route[0], route[1:]
    if "[" not in head:
        return parts[:1] == [head] and _fits(parts[1:], rest)
    least = 0 if head.startswith("[[") else 1
    most = len(parts) if "[..." in head else 1
    return any(
        _fits(parts[count:], rest) for count in range(least, min(most, len(parts)) + 1)
    )


def _weight(route: list[str]) -> list[int]:
    return [2 if "[" not in part else 0 if "[..." in part else 1 for part in route]


def _parts(address: str) -> list[str]:
    path = address.partition("?")[0].partition("#")[0]
    return [unquote(part) for part in path.split("/") if part]


def _named_words(text: str, changed: Sequence[str]) -> list[str]:
    """The words of a pair's text without their punctuation, then the changed files with a space in their path that it holds."""
    words = [word.strip(WORD_ENDS) for word in text.split()]
    return words + [name for name in changed if " " in name and name in text]


class Shown(NamedTuple):
    """What the pairs show: the changed page files by their route, the pages of all of them, and the files and folders that their texts name."""

    pages: set[str]
    screens: set[str]
    words: set[str]


class ProjectScreens(NamedTuple):
    """What a checkout says about its changed screen files: the route of each page file, the changed files that are a screen by name or that a router imports, and the files that import each part."""

    changed: list[str]
    pages: dict[str, list[str]]
    screens: set[str]
    importers: dict[str, set[str]]


def _route(root: Path, name: str) -> list[str] | None:
    """The parts of the route of a page file, `[""]` for the home page; None when the file is no page or the route is shown inside another one, as `(.)photo` is."""
    found = feature(name, root)
    if found is None or found[0] != "route":
        return None
    parts = [part for part in found[1].split("/") if part]
    return None if any(part.startswith("(.") for part in parts) else parts or [""]


def _read_project(root: Path, changed: list[str]) -> ProjectScreens:
    """The imports are read only when a changed file is no page."""
    listed = git_stdout(
        root, "ls-files", "-z", "--cached", "--others", "--exclude-standard"
    )
    names = sorted({name for name in (listed or "").split("\0") if name})
    pages = {name: route for name in names if (route := _route(root, name))}
    if all(name in pages for name in changed):
        return ProjectScreens(changed, pages, set(), {})
    from capture_fresh import ui_patterns

    routed = routed_screens(root, set(changed), ui_patterns(root))
    screens = {
        name
        for name in changed
        if (found := feature(name, root, routed)) and found[0] == "screen"
    }
    kept = set(changed)
    texts = {
        name: (root / name).read_text(errors="replace")
        if name.endswith(IMPORTER_SUFFIXES)
        else ""
        for name in names
        if (name in kept or name.endswith(IMPORTER_SUFFIXES))
        and (root / name).is_file()
    }
    return ProjectScreens(changed, pages, screens, importers(texts, texts))


def _opens(parts: list[str], route: list[str]) -> bool:
    route = [part for part in route if part]
    return _fits(parts, route) or (
        bool(route) and route[0] in LANGUAGE_PARTS and _fits(parts, route[1:])
    )


def _pages_at(project: ProjectScreens, address: str) -> set[str]:
    """The page files that an address opens, by the route that fits it best; without one, those of the address after a base path or a language part."""
    parts = _parts(address)
    for start in range(max(1, len(parts))):
        fitting = {
            name: _weight(route)
            for name, route in project.pages.items()
            if _opens(parts[start:], route)
            and (not start or any("[" not in part for part in route))
        }
        if fitting:
            best = max(fitting.values())
            return {name for name, weight in fitting.items() if weight == best}
    return set()


def _above(project: ProjectScreens, name: str) -> set[str]:
    """Each file that imports this one, also through other files, up to the pages; a frame such as a layout is above the pages of its folder."""
    found: set[str] = set()
    left = [name]
    while left:
        part = left.pop()
        over = set(project.importers.get(part, ()))
        path = PurePosixPath(part)
        if path.stem.removeprefix("+") in FRAMES:
            folder = f"{path.parent.as_posix()}/".removeprefix("./")
            over |= {page for page in project.pages if page.startswith(folder)}
        new = over - found
        found |= new
        left += [item for item in new if item not in project.pages]
    return found


def _addresses(evidence: Path, pair: Pair) -> list[str]:
    """The pages of the After records of the pair, else the route that its text names."""
    stem = Path(pair.after).name.rpartition("-")[0]
    recorded = [
        str(record.get("route") or "")
        for _, record in browser_record_files(evidence)
        if _stem(record) == stem
    ]
    return list(dict.fromkeys(filter(None, recorded))) or [
        address for address in [pair.route] if address
    ]


def _shown(
    project: ProjectScreens,
    evidence: Path,
    pairs: Iterable[Pair],
    routes: Iterable[str],
    alone: set[str],
) -> Shown:
    """What the pairs and the routes of the other plans show; `alone` are the changed files that a pair can name only one of."""
    shown = Shown(set(), set(), set())
    for route in routes:
        shown.pages.update(_pages_at(project, route))
    for pair in {pair.after: pair for pair in pairs}.values():
        opened = {
            page
            for address in _addresses(evidence, pair)
            for page in _pages_at(project, address)
        }
        words = _named_words(pair.text, project.changed)
        shown.pages.update(opened)
        shown.words.update(word for word in words if word not in alone)
        named = [word for word in words if word in alone]
        if named and not opened & alone:
            shown.screens.add(named[0])
    return shown


def _named(name: str, words: set[str]) -> bool:
    return name in words or any(
        word.endswith("/") and name.startswith(word) for word in words
    )


def _route_text(route: list[str]) -> str:
    return f"/{'/'.join(route)}"


def _lack(
    project: ProjectScreens, name: str, above: set[str], shown: Shown, alone: set[str]
) -> str | None:
    """What no pair shows of a changed file; None when one does."""
    if name in shown.screens or name in shown.pages:
        return None
    if name in project.pages:
        return f"no pair shows {_route_text(project.pages[name])}"
    if name not in alone and (
        above & shown.pages
        or _named(name, shown.words)
        or above & (shown.screens | shown.words)
    ):
        return None
    routes = sorted(
        {_route_text(project.pages[page]) for page in above if page in project.pages}
    )
    if not routes:
        return "its route cannot be read, and no pair names the file"
    more = f" and {len(routes) - 3} more" if len(routes) > 3 else ""
    few = "one of " if len(routes) > 1 else ""
    return f"no pair shows {few}{', '.join(routes[:3])}{more}"


def _judged_files(
    unchanged: set[str], plans: Mapping[str, str], visible: list[str]
) -> list[str]:
    """The files that the unchanged plans answer for: all, or beside another visual plan those that only their scope lines name."""
    others = [
        text
        for name, text in plans.items()
        if name not in unchanged and not NOT_APPLICABLE.match(reference_section(text))
    ]
    if not others:
        return visible
    own = {
        name for plan in unchanged for name in owner_lines(plans.get(plan, ""), visible)
    }
    return [
        name
        for name in visible
        if name in own and not any(owner_lines(text, [name]) for text in others)
    ]


def screens_problem(
    root: Path,
    evidence: Path,
    unchanged: Sequence[tuple[str, str, list[str]]],
    plans: Mapping[str, str],
    visible: list[str],
    routes: Sequence[str],
) -> Problems:
    """One problem for each changed screen file that no pair of the unchanged plans shows: a page needs its own pair, a part that pages share a pair of one of them, and a file with no readable route a pair that names it. The only changed file is proved by any pair, unless it is a page. `routes` are those of the other visual plans, whose captures show those pages."""
    names = {name for name, _, _ in unchanged}
    files = [
        name for name in _judged_files(names, plans, visible) if (root / name).is_file()
    ]
    if not files or (len(files) == 1 and _route(root, files[0]) is None):
        return []
    project = _read_project(root, files)
    above = {name: _above(project, name) for name in files if name not in project.pages}
    alone = {
        name
        for name in files
        if name not in above
        or (name in project.screens and not above[name] & project.pages.keys())
    }
    pairs = [pair for _, ref, _ in unchanged for pair in unchanged_pairs(ref)]
    shown = _shown(project, evidence, pairs, routes, alone)
    owner = ", ".join(sorted(names))
    return [
        Problem("", f"{owner}: {name}: {lack}", MORE_PAIRS)
        for name in files
        if (lack := _lack(project, name, above.get(name, set()), shown, alone))
    ]
