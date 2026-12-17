"""The `Decision:` lines of a plan's ux_reference section: one parser for look and challenge."""

import re
from datetime import date
from typing import NamedTuple

from plans import SECTION_HEADING

DECISION = re.compile(r"Decision:\s*(\S.*?)\s+—\s+(\S.*)")
NOT_GIVEN = re.compile(
    r"\b(?:pending|awaiting|tbd|tbc|unconfirmed|not yet|still (?:required|needed)|to be (?:confirmed|decided|approved))\b",
    re.IGNORECASE,
)
SEGMENT = r"[\w\-\[\]%]+(?:\.[\w\-\[\]%]+)*"
ROUTE_PATH = rf"/(?:{SEGMENT}(?:/{SEGMENT})*)?"
DECISION_ROUTE = re.compile(rf"(?<![\w/.:\])-])({ROUTE_PATH}(?:#{ROUTE_PATH})?)")


QUOTED = re.compile(r"`([^`]+)`|\"([^\"]+)\"|“([^”]+)”")
DAY = re.compile(r"\b(\d{4}-\d{2}-\d{2})\b")


def folded(text: str) -> str:
    return " ".join(text.split()).lower()


def quoted_names(choice: str) -> frozenset[str]:
    """The names that the choice of a Decision line holds in backticks or quotes, as the exact names of controls and measured pairs."""
    return frozenset(
        folded(next(part for part in found if part)) for found in QUOTED.findall(choice)
    )


def exact_route(captured: str, route: str) -> bool:
    """Whether a captured page is the route itself and no page below it, its query and fragment aside; a `[name]` segment of the route matches one path segment."""
    from ui_proof import ROUTE_PARAM

    path = captured.split("?", 1)[0].split("#", 1)[0].rstrip("/") or "/"
    wanted = route.rstrip("/") or "/"
    if wanted == "/":
        return path == "/"
    pattern = "".join(
        "[^/]+" if part.startswith("[") else re.escape(part)
        for part in ROUTE_PARAM.split(wanted)
    )
    return re.fullmatch(pattern, path) is not None


def has_real_day(words: str) -> bool:
    """True when the approval part holds a date that exists in the calendar."""
    for found in DAY.findall(words):
        try:
            date.fromisoformat(found)
        except ValueError:
            continue
        return True
    return False


class Decision(NamedTuple):
    choice: str
    approval: str
    dated: bool


def read_line(line: str) -> Decision | None:
    """The parts of one `Decision:` line, the one reading that look and challenge share; None when the line lacks the choice, the dash or the owner's words, or its words say that the approval is still to come. Only a dated line answers a finding or a look item."""
    match = DECISION.fullmatch(line)
    if match is None or NOT_GIVEN.search(match[2]):
        return None
    return Decision(match[1], match[2], has_real_day(match[2]))


def scan_decisions(text: str) -> list[tuple[int, str, Decision | None]]:
    """Each `Decision:` line of the ux_reference section, outside fenced code blocks, as its line number, the stripped line and its parts; the parts are None when `read_line` refuses the line."""
    lines = text.replace("\r\n", "\n").split("\n")
    found: list[tuple[int, str, Decision | None]] = []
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
            found.append((number, line, read_line(line)))
    return found


def plan_decisions(name: str, text: str) -> list[tuple[str, str, bool]]:
    """Each `Decision:` line of the ux_reference section as its place (`<plan>:<line>`), the line and whether its approval part holds a real date; only a dated line answers a finding or a look item. A line that lacks the choice, the dash or given approval words is refused, as look refuses it."""
    found: list[tuple[str, str, bool]] = []
    for number, line, decision in scan_decisions(text):
        if decision is None:
            raise ValueError(
                f"{name}:{number}: this line has the wrong form: `{line}`. A Decision "
                "line needs this form: `Decision: <choice> — <the owner's words> "
                "YYYY-MM-DD`.\n"
                "- The owner is the person who decides product choices for this "
                "project.\n"
                "- Copy the owner's words exactly, from a place where you can read "
                "them, such as a chat, an issue, an email or a document. Quote "
                "marks are optional.\n"
                "- When the owner answered a question with a short word, give the "
                "question as it was asked and the answer: `Decision: keep the grey "
                'button — asked "keep the grey button?", the owner said "yes" '
                "2026-12-01`.\n"
                "- The date is the day of the approval.\n"
                "- Words that say the approval is still to come do not count.\n"
                "Then:\n"
                "- The owner approved the choice in writing: rewrite the line in this "
                "form. The findings that cite it then count as answered.\n"
                "- You find no words that the owner wrote: remove the line now, and "
                "leave the findings that cited it open. When the person in this "
                "session is the owner, ask them to approve the choice; their written "
                "yes counts. When not, ask them for a message that the owner wrote; "
                "their report that the owner agreed does not count. If you do not "
                "know whether the person is the owner, ask that in the same question. "
                "When you have the owner's words, write the line again in the form "
                "above.\n"
                "- You know that the owner did not approve it: remove the line, and fix in the code "
                "each finding that cited it."
            )
        found.append((f"{name}:{number}", line, decision.dated))
    return found
