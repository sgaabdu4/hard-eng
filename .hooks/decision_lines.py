"""The `Decision:` lines of a plan's ux_reference section: one parser for look and challenge."""

import re

from plans import SECTION_HEADING

DECISION = re.compile(r"Decision:\s*(\S.*?)\s+—\s+(\S.*)")
NOT_GIVEN = re.compile(
    r"\b(?:pending|awaiting|tbd|tbc|unconfirmed|not yet|to be (?:confirmed|decided|approved))\b",
    re.IGNORECASE,
)
SEGMENT = r"[\w\-\[\]]+(?:\.[\w\-\[\]]+)*"
DECISION_ROUTE = re.compile(rf"(?<![\w/.:\])-])(/(?:{SEGMENT}(?:/{SEGMENT})*)?)")


def given(match: re.Match[str] | None) -> re.Match[str] | None:
    """The match when its approval part does not say that the approval is still to come."""
    return None if match and NOT_GIVEN.search(match[2]) else match


def scan_decisions(text: str) -> list[tuple[int, str, re.Match[str] | None]]:
    """Each `Decision:` line of the ux_reference section, outside fenced code blocks, as its line number, the stripped line and its match; the match is None when the line lacks the choice, the dash or the maintainer's words."""
    lines = text.replace("\r\n", "\n").split("\n")
    found: list[tuple[int, str, re.Match[str] | None]] = []
    inside = False
    fence = ""
    for number, raw in enumerate(lines, 1):
        if raw.lstrip().startswith(("```", "~~~")):
            mark = raw.lstrip()[:3]
            fence = "" if fence == mark else fence or mark
            continue
        if fence:
            continue
        if heading := SECTION_HEADING.match(raw + "\n"):
            inside = heading[1].strip() == "ux_reference"
            continue
        line = raw.strip()
        if inside and line.startswith("Decision:"):
            found.append((number, line, given(DECISION.fullmatch(line))))
    return found
