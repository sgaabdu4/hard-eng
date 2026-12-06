"""A test that reads the real clock fails unless a fake clock covers that read (see clock_scope); a test that passes a fixed time reads no clock."""

import io
import re
import tokenize
from bisect import bisect_left, bisect_right
from collections.abc import Callable
from functools import partial
from pathlib import PurePosixPath
from typing import TYPE_CHECKING

from comments import UNOWNED
from plans import _is_test as is_test_path
from source_scan import (
    JAVASCRIPT,
    PYTHON_LITERALS,
    line_starts,
    newline_offsets,
    scan,
)

if TYPE_CHECKING:
    from clock_scope import Fixture

REAL_CLOCK_HEADER = (
    "Clock in tests: A test sets the clock it needs inside the test "
    "(testing.md, Clock + zone). A test that reads the real clock fails at midnight, "
    "in another time zone or near a time limit. Use a fake clock or pass a fixed time; "
    "never suppress it."
)
PYTHON = frozenset({".py", ".pyi"})
CLOCK_SUFFIXES = PYTHON | {".dart"} | JAVASCRIPT
TRIGGERS = {
    "python": re.compile(
        r"\.\s*(now|utcnow|today|time_ns|time|localtime|gmtime|ctime|asctime|strftime)\b"
    ),
    "dart": re.compile(r"DateTime\s*\.\s*(now|timestamp)\b"),
    "javascript": re.compile(r"(Date|Temporal)\b"),
}
PYTHON_OWNER = re.compile(r"\b(datetime|date|time|timezone|pendulum|arrow)\s*$")
PYTHON_ANY_CALL = {
    "datetime": {"now", "utcnow", "today"},
    "date": {"today"},
    "time": {"time", "time_ns"},
    "timezone": {"now"},
    "pendulum": {"now"},
    "arrow": {"now", "utcnow"},
}
PYTHON_EMPTY_CALL = {"time": {"localtime", "gmtime", "ctime", "asctime"}}
PYTHON_ONE_ARGUMENT = {"time": {"strftime"}}
QUOTES = frozenset("'\"")
OPENERS, CLOSERS = frozenset("([{"), frozenset(")]}")
EMPTY_CALL = re.compile(r"\s*\(\s*\)")
ASSIGNED = re.compile(r"\s*=[^=]")
DATE_NOW = re.compile(r"\s*\.\s*now\b")
TEMPORAL_NOW = re.compile(r"\s*\.\s*Now\b")
CALL_OPEN = re.compile(r"\s*\(")
NEW_BEFORE = re.compile(r"\bnew\s+$")
NAME_CHARACTERS = frozenset("_$")
LOOK_BACK = 16
MAX_OFFSET = 1 << 62
FAKES = {
    "python": re.compile(
        r"\b(?:freezegun|freeze_time|time_machine|freezer)\b"
        r"|\b(?:setattr|patch|object)\s*\([^\n]*\b(?:time|datetime|date|now|today|utcnow|clock)\b"
    ),
    "javascript": re.compile(
        r"\b(?:useFakeTimers|setSystemTime|MockDate|mockdate|timekeeper|FakeTime|FakeTimers)\b"
        r"|fake-timers|\bspyOn\s*\(\s*(?:(?:global|globalThis|window)\s*\.\s*)?Date\b"
        r"|\bstubGlobal\s*\(\s*['\"]Date['\"]"
    ),
}
DART_HINT = "`withClock` and `fakeAsync` never change it, so read `clock.now()`"


def language(name: str) -> str:
    suffix = PurePosixPath(name).suffix
    if suffix in PYTHON:
        return "python"
    return "dart" if suffix == ".dart" else "javascript"


def name_before(text: str, at: int) -> bool:
    return at > 0 and (text[at - 1].isalnum() or text[at - 1] in NAME_CHARACTERS)


def argument_count(text: str, at: int) -> int | None:
    """Top-level arguments of the call that opens after the offset, or None when no call opens there."""
    opened = CALL_OPEN.match(text, at)
    if opened is None:
        return None
    depth, quote, commas, filled, index = 1, "", 0, False, opened.end()
    while index < len(text) and depth:
        character = text[index]
        if quote:
            index += character == "\\"
            quote = "" if character == quote else quote
        elif character in QUOTES:
            quote, filled = character, True
        elif character in OPENERS:
            depth += 1
        elif character in CLOSERS:
            depth -= 1
        elif character == "," and depth == 1:
            commas, filled = commas + 1, False
        elif not character.isspace():
            filled = True
        index += 1
    return commas + filled


def python_reads(text: str) -> list[tuple[int, str]]:
    found: list[tuple[int, str]] = []
    for read in TRIGGERS["python"].finditer(text):
        owner = PYTHON_OWNER.search(
            text, max(0, read.start() - LOOK_BACK), read.start()
        )
        if owner is None:
            continue
        kind, name = owner[1], read[1]
        if kind == "time" and text[owner.start() - 1 : owner.start()] == ".":
            continue
        if (
            (
                name in PYTHON_ANY_CALL.get(kind, ())
                and not ASSIGNED.match(text, read.end())
            )
            or (
                name in PYTHON_EMPTY_CALL.get(kind, ())
                and EMPTY_CALL.match(text, read.end())
            )
            or (
                name in PYTHON_ONE_ARGUMENT.get(kind, ())
                and argument_count(text, read.end()) == 1
            )
        ):
            found.append((owner.start(), f"{kind}.{name}"))
    return found


def javascript_reads(text: str) -> list[tuple[int, str]]:
    found: list[tuple[int, str]] = []
    for read in TRIGGERS["javascript"].finditer(text):
        at, end = read.start(), read.end()
        if name_before(text, at):
            continue
        if read[1] == "Temporal":
            if TEMPORAL_NOW.match(text, end):
                found.append((at, "Temporal.Now"))
            continue
        made = NEW_BEFORE.search(text, max(0, at - LOOK_BACK), at) is not None
        if DATE_NOW.match(text, end):
            found.append((at, "Date.now"))
        elif EMPTY_CALL.match(text, end):
            if made or text[at - 1 : at] != ".":
                found.append((at, "new Date" if made else "Date()"))
        elif made and not CALL_OPEN.match(text, end):
            found.append((at, "new Date"))
    return found


def clock_reads(kind: str, text: str) -> list[tuple[int, str]]:
    if kind == "python":
        return python_reads(text)
    if kind == "javascript":
        return javascript_reads(text)
    return [
        (read.start(), f"DateTime.{read[1]}")
        for read in TRIGGERS["dart"].finditer(text)
        if not name_before(text, read.start())
    ]


def hidden_spans(name: str, text: str, end: int) -> list[tuple[int, int, bool]]:
    """(start, end, whether a comment) of each comment and literal inside that starts by end, sorted; the scan stops after end."""
    suffix = PurePosixPath(name).suffix
    found: list[tuple[int, int, bool]] = []
    if suffix not in PYTHON:
        for comment, start, close, _ in scan(text, suffix):
            if start > end:
                break
            found.append(
                (start, close, True) if comment else (start + 1, close - 1, False)
            )
        return sorted(found)
    starts = line_starts(text)
    try:
        for token in tokenize.generate_tokens(io.StringIO(text).readline):
            start = starts[token.start[0] - 1] + token.start[1]
            if start > end:
                break
            close = starts[token.end[0] - 1] + token.end[1]
            if token.type == tokenize.COMMENT:
                found.append((start, close, True))
            elif token.type in PYTHON_LITERALS:
                found.append((start + 1, close - 1, False))
    except (tokenize.TokenError, SyntaxError):
        return sorted(found)
    return sorted(found)


def covered(spans: list[tuple[int, int, bool]], at: int, comments: bool) -> bool:
    """Whether a comment, or with comments false any comment or literal inside, holds the offset."""
    return any(
        close > at
        for start, close, comment in spans[
            : bisect_right(spans, (at, MAX_OFFSET, True))
        ]
        if comment or not comments
    )


def clock_hits(
    name: str, text: str, shared: Callable[[], dict[str, "Fixture"]]
) -> list[str]:
    """Each line where the test file reads the real clock that no fake clock covers; in Dart nothing fakes `DateTime.now`."""
    kind = language(name)
    raw = clock_reads(kind, text)
    if not raw:
        return []
    fake = [m.start() for m in FAKES[kind].finditer(text)] if kind in FAKES else []
    end = len(text) if fake else raw[-1][0]
    spans = hidden_spans(name, text, end)
    reads = [(at, label) for at, label in raw if not covered(spans, at, False)]
    fake = [at for at in fake if not covered(spans, at, False)]
    if reads and (fake or kind == "python"):
        from clock_scope import javascript_excuser, python_excuser

        excused = (
            python_excuser(text, fake, shared())
            if kind == "python"
            else javascript_excuser(text, spans, fake)
        )
        reads = [(at, label) for at, label in reads if not excused(at)]
    if not reads:
        return []
    lines = newline_offsets(text)
    found = dict.fromkeys((bisect_left(lines, at) + 1, label) for at, label in reads)
    tail = (
        DART_HINT
        if kind == "dart"
        else "no fake clock set earlier in this test, or in a fixture or hook it uses, covers it; pass a fixed time instead"
    )
    return [
        f"{name}:{line} reads the real clock ({label}); {tail}" for line, label in found
    ]


def shared_fixtures(texts: dict[str, str], name: str) -> dict[str, "Fixture"]:
    """The fixtures of each conftest.py from the top folder down to the test's own folder; a nearer one wins."""
    from clock_scope import fixtures, shared_fakes

    found: dict[str, Fixture] = {}
    folders = PurePosixPath(name).parents
    for folder in reversed(folders):
        path = (folder / "conftest.py").as_posix().removeprefix("./")
        if path in texts and path != name:
            text = texts[path]
            spans = hidden_spans(path, text, len(text))
            fakes = [
                m.start()
                for m in FAKES["python"].finditer(text)
                if not covered(spans, m.start(), False)
            ]
            found |= fixtures(text, shared_fakes(text, fakes))
    return found


def real_clock_kinds(
    texts: dict[str, str], sources: list[str]
) -> list[tuple[str, list[str]]]:
    """The clock finding block for each owned test file that reads the real clock, or none."""
    names = [
        name
        for name in sources
        if not name.startswith(UNOWNED)
        and PurePosixPath(name).suffix in CLOCK_SUFFIXES
        and is_test_path(PurePosixPath(name))
    ]
    hits = [
        hit
        for name in sorted(names)
        for hit in clock_hits(name, texts[name], partial(shared_fixtures, texts, name))
    ]
    return [(REAL_CLOCK_HEADER, hits)] if hits else []
