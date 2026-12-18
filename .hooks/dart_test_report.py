"""Read the machine-format report produced by a Dart test gate."""

import json
import re
from pathlib import Path
from typing import cast

from gate_config import JsonObject

WHITESPACE_RUN = re.compile(r"\s+")
FLUTTER_FAILURE = "Test failed. See exception logs above"
PRINT_LIMIT = 600


def _line_events(line: str) -> list[JsonObject] | None:
    """The reporter events of one output line: one event object or an array of them; None for any other line."""
    try:
        value = json.loads(line)
    except ValueError:
        return None
    items = value if isinstance(value, list) else [value]
    if not all(isinstance(item, dict) for item in items):
        return None
    return [cast(JsonObject, item) for item in items]


def dart_event_lines(text: str) -> list[JsonObject]:
    """Return reporter events from `text`, skipping raw test output that shares the stream."""
    events: list[JsonObject] = []
    for line in text.splitlines():
        events.extend(_line_events(line) or ())
    return events


def dart_events(path: Path) -> list[JsonObject]:
    """Return reporter events, skipping raw test output that shares the stream."""
    return dart_event_lines(path.read_text())


def test_place(test: JsonObject) -> str:
    url = test.get("root_url") or test.get("url")
    line = test.get("root_line") if test.get("root_url") else test.get("line")
    return f"{url}:{line}"


def failure_summary(path: Path) -> str | None:
    """Return one bounded failing-test summary from a machine-format Dart report."""
    try:
        events = dart_events(path)
    except (OSError, ValueError):
        return None
    if not any(event.get("type") in ("testStart", "testDone") for event in events):
        return unstructured_reason(path)
    return test_failure(events)


def test_failure(events: list[JsonObject]) -> str | None:
    names: dict[int, str] = {}
    places: dict[int, str] = {}
    prints: dict[int, list[str]] = {}
    failures: list[int] = []
    errors: dict[int, str] = {}
    for event in events:
        if event.get("type") == "testStart" and isinstance(event.get("test"), dict):
            test = cast(JsonObject, event["test"])
            identifier, name = test.get("id"), test.get("name")
            if type(identifier) is int and isinstance(name, str):
                names[identifier] = name
                places[identifier] = test_place(test)
        identifier = event.get("testID")
        if type(identifier) is not int:
            continue
        if event.get("type") == "testDone" and event.get("result") in (
            "failure",
            "error",
        ):
            failures.append(identifier)
        if event.get("type") == "print" and isinstance(event.get("message"), str):
            prints.setdefault(identifier, []).append(event["message"])
        if event.get("type") == "error" and isinstance(event.get("error"), str):
            errors.setdefault(identifier, event["error"])
    if not failures:
        return None
    identifier = failures[0]
    name = names.get(identifier, f"test {identifier}")
    printed = " ".join(prints.get(identifier, []))
    place = places.get(identifier, "no file")
    detail = failure_detail(errors.get(identifier), printed, place)
    return f"Dart test failure: {name}{detail}"


def plain_lines(text: str) -> list[str]:
    """The non-blank lines of a tool's output that are not reporter events."""
    return [
        line
        for line in text.splitlines()
        if line.strip() and _line_events(line) is None
    ]


def unstructured_reason(path: Path) -> str | None:
    """The tool's own words, when the run ended before any test event."""
    lines = plain_lines(path.read_text())
    if not lines:
        return None
    return "Dart test run ended before its first test:\n" + "\n".join(lines[:20])


def _says(line: str, words: tuple[str, ...]) -> bool:
    bare = " ".join(word.partition("/")[0] for word in line.lower().split())
    return any(word in bare for word in words)


def start_error(text: str) -> str | None:
    """The first line that says why a tool stopped: its first printed line at build_runner's `E ` level, else its first printed line whose words, each cut at its first slash so a file path does not count, name an error, a failure or an exception, with the next line when it ends in a colon; else the first error line, then the first failure line, of its reporter error events; else its last printed line, as a preamble comes first; else its first event line."""
    plain = [line.strip() for line in plain_lines(text)]
    events: list[str] = []
    for event in dart_event_lines(text):
        if event.get("type") == "error" and isinstance(
            error := event.get("error"), str
        ):
            events += [part.strip() for part in error.splitlines() if part.strip()]
    words = ("error", "fail")
    index = next((i for i, line in enumerate(plain) if line.startswith("E ")), None)
    if index is None:
        index = next(
            (i for i, line in enumerate(plain) if _says(line, (*words, "exception"))),
            None,
        )
    if index is not None:
        line = plain[index]
        if line.endswith(":") and index + 1 < len(plain):
            line = f"{line} {plain[index + 1]}"
        return line[:300]
    for word in words:
        if found := next((line for line in events if _says(line, (word,))), None):
            return found[:300]
    lines = plain[-1:] or events[:1]
    return lines[0][:300] if lines else None


def failure_detail(error: str | None, printed: str, place: str) -> str:
    if error is None:
        return ""
    if error.startswith(FLUTTER_FAILURE):
        text = WHITESPACE_RUN.sub(" ", printed).strip()
        return ": " + f"{text[:PRINT_LIMIT]} ({place})".strip()
    return ": " + WHITESPACE_RUN.sub(" ", error).strip()[:300]
