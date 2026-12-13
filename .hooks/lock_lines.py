"""Whether a lock file change only moves package versions: each changed line moves only versions, and a changed hash or release file sits in a package entry whose own version moved. A URL keeps its scheme, host and registry path; only a release file name has its version masked."""

import re
from collections.abc import Iterator
from urllib.parse import urlsplit

MASK = "<version>"
URL = re.compile(r"([A-Za-z][A-Za-z0-9+.-]*://[^\s\"',}\]]+)")
RELEASE = re.compile(r"([\w.+-]+\.(?:tgz|tar\.gz|tar\.bz2|zip|whl|crate|gem))\b")
HASH = re.compile(
    r"sha\d+-[A-Za-z0-9+/]+=*|sha\d+:[0-9a-f]+|h1:[A-Za-z0-9+/]+=*|\b[0-9a-f]{40,}\b"
)
STAMP = re.compile(r"\d{4}-\d\d-\d\dT[\d:.]+(?:Z|[+-]\d\d:?\d\d)?")
SIZE = re.compile(r"(\bsize\W+)\d+")
VERSION = re.compile(r"(?:\d+(?:\.\d+)+|(?<=[=<>~^])\d+)(?:[-+][0-9A-Za-z.]+)?")
NUMBERS = re.compile(r"\d+(?:\.\d+)+")
PYPI_FOLDER = re.compile(r"^/packages/[0-9a-f]{2}/[0-9a-f]{2}/[0-9a-f]{60}$")


def _text(part: str) -> str:
    return SIZE.sub(r"\1<size>", STAMP.sub("<time>", HASH.sub("<hash>", part)))


def _url(part: str) -> str:
    """Scheme, host, query and path stay; in a release file URL, PyPI's file folders and the file name's version numbers are masked, and a hash fragment always is."""
    url = urlsplit(part)
    folder, _, file = url.path.rpartition("/")
    if RELEASE.fullmatch(file):
        folder = PYPI_FOLDER.sub("/packages/<file>", folder)
        file = NUMBERS.sub(MASK, file)
    fragment = HASH.sub("<hash>", url.fragment)
    return f"{url.scheme}://{url.netloc}{folder}/{file}?{url.query}#{fragment}"


def _text_shape(part: str) -> str:
    pieces = RELEASE.split(_text(part))
    return "".join(
        NUMBERS.sub(MASK, piece) if index % 2 else VERSION.sub(MASK, piece)
        for index, piece in enumerate(pieces)
    )


def _shape(line: str) -> str:
    parts = URL.split(line)
    return "".join(
        _url(part) if index % 2 else _text_shape(part)
        for index, part in enumerate(parts)
    )


def _own_versions(lines: list[str]) -> list[str]:
    """The version numbers outside URLs and release file names, which name a package's own version."""
    return [
        found
        for line in lines
        for part in URL.split(line)[::2]
        for found in VERSION.findall(RELEASE.sub("", _text(part)))
    ]


def _indent(line: str) -> int:
    return len(line) - len(line.lstrip())


def _entries(lines: list[str], at: int) -> Iterator[range]:
    """The line, each entry around it by indentation, then its blank-line block; never the whole file."""
    yield range(at, at + 1)
    depth, start = _indent(lines[at]), at
    while depth and start:
        start -= 1
        if lines[start].strip() and _indent(lines[start]) < depth:
            depth = _indent(lines[start])
            end = next(
                (
                    after
                    for after in range(start + 1, len(lines))
                    if lines[after].strip() and _indent(lines[after]) <= depth
                ),
                len(lines),
            )
            if end - start < len(lines):
                yield range(start, end)
    top = next(
        (index + 1 for index in range(at - 1, -1, -1) if not lines[index].strip()), 0
    )
    bottom = next(
        (index for index in range(at + 1, len(lines)) if not lines[index].strip()),
        len(lines),
    )
    if bottom - top < len(lines):
        yield range(top, bottom)


def _entry_moved(old: list[str], new: list[str], at: int) -> bool:
    for span in _entries(new, at):
        if versions := _own_versions(new[span.start : span.stop]):
            return versions != _own_versions(old[span.start : span.stop])
    return False


def lock_versions_only(file: str, before: str, after: str) -> bool:
    """The lock keeps its lines; each changed line moves only versions, or, when it holds a URL or a changed hash, sits in an entry whose own version moved. Poetry's content hash may change when any version moved."""
    old, new = before.splitlines(), after.splitlines()
    if len(old) != len(new):
        return False
    for at, (was, now) in enumerate(zip(old, new, strict=True)):
        if was == now:
            continue
        if _shape(was) != _shape(now):
            return False
        if "://" not in now and VERSION.sub(MASK, was) == VERSION.sub(MASK, now):
            continue
        whole = file == "poetry.lock" and now.startswith("content-hash")
        if not (
            _own_versions(old) != _own_versions(new)
            if whole
            else _entry_moved(old, new, at)
        ):
            return False
    return True
