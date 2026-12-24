"""The size rules of a PR body: its visible total, its lines, its sentences and its paragraphs."""

import re
from collections.abc import Iterator

from sentence_measure import SLOT, sentences_of

MAX_VISIBLE_CHARACTERS = 6000
MAX_LINE_CHARACTERS = 600
MAX_SENTENCE_WORDS = 20
MAX_PARAGRAPH_SENTENCES = 4
CODE_FENCE = re.compile(
    r"^[ \t]*(`{3,}|~{3,}).*?(?:^[ \t]*\1|\Z)", re.MULTILINE | re.DOTALL
)
HTML_COMMENT = re.compile(r"<!--.*?(?:-->|\Z)", re.DOTALL)
DETAILS_TAG = re.compile(r"<(/?)details\b[^>]*>", re.IGNORECASE)
LINK_TARGET = re.compile(r"\]\([^)\n]*\)")
INLINE_CODE = re.compile(r"(`+)(?:(?!\1).)+?\1")
BOLD = re.compile(r"\*\*|__")
LIST_ITEM = re.compile(r"(?:[-*+]|\d{1,9}[.)])(?:\s|$)")
TABLE_RULE = re.compile(r"\|?[ \t]*:?-+:?[ \t]*\|[ \t|:-]*")
FORM_LINE = re.compile(r"(?:Undo|Not checked|Before|After|UI appearance):")
NOT_PROSE = ("#", "|", ">", "<")
IMAGE = re.compile(
    r"!\[[^\]\n]*\](?:\([^)\n]*\)|\[[^\]\n]*\])|<img\b[^>\n]*>", re.IGNORECASE
)
CLOSING = r"(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|refs?)"
# A line that GitHub shows apart from the line before it, by the way it starts.
OWN_LINE = re.compile(
    rf"\*\*|__|•|[A-Za-z][A-Za-z0-9-]*:(?:\s|$)|(?i:{CLOSING}):?\s+(?:[\w./-]*#\d|https?://)"
)
ISSUE_LIST = re.compile(
    rf"(?:(?:{CLOSING}|and)?:?[\s,;&]*(?:[\w.-]+/[\w.-]+)?#\d+[\s,;.]*)+", re.IGNORECASE
)
# A shorter line was not wrapped, so the next line starts a sentence.
SHORT_LINE = 60


def blank(match: re.Match[str]) -> str:
    return "\n" * match.group().count("\n")


def _hide_details(text: str) -> str:
    """Blank every details block, nested ones too; an unclosed one hides the rest."""
    depth = 0
    start = 0
    parts: list[str] = []
    for tag in DETAILS_TAG.finditer(text):
        if tag.group(1):
            depth = max(depth - 1, 0)
            if depth == 0:
                parts.append("\n" * text[start : tag.end()].count("\n"))
                start = tag.end()
            continue
        if depth == 0:
            parts.append(text[start : tag.start()])
            start = tag.start()
        depth += 1
    if depth:
        return "".join(parts) + "\n" * text[start:].count("\n")
    return "".join(parts) + text[start:]


def _visible(body: str) -> str:
    """The body without code blocks, folded blocks, comments and link targets."""
    text = body.replace("\r\n", "\n")
    text = CODE_FENCE.sub(blank, text)
    text = HTML_COMMENT.sub(blank, text)
    return LINK_TARGET.sub("]()", _hide_details(text))


def _paragraphs(visible: str) -> Iterator[tuple[int, list[str]]]:
    """The first line number and the parts of each prose paragraph: no heading, quote, table, list item with its following lines, issue list, indented code or form line. A new part starts after a short line, and a new paragraph at a line that starts as its own."""
    start = 0
    lines: list[str] = []
    held = blank_before = short = False
    for number, line in enumerate([*visible.split("\n"), ""], 1):
        text = line.strip()
        if TABLE_RULE.fullmatch(text):
            lines = []
            held = True
            continue
        unmarked = BOLD.sub("", text)
        item = LIST_ITEM.match(text)
        prose = bool(text) and not (
            item
            or text.startswith(NOT_PROSE)
            or FORM_LINE.match(unmarked)
            or ISSUE_LIST.fullmatch(unmarked)
        )
        if held and prose and (line[:1] in " \t" or not blank_before):
            continue
        if prose and not lines and line.startswith(("    ", "\t")):
            continue
        blank_before = not text
        if prose:
            if lines and OWN_LINE.match(text):
                yield start, lines
                lines = []
            if not lines:
                start, lines = number, [unmarked]
            elif short:
                lines.append(unmarked)
            else:
                lines[-1] += f" {unmarked}"
            short = len(text) < SHORT_LINE
            held = False
            continue
        if lines:
            yield start, lines
            lines = []
        held = bool(item) or (held and not text)


def _sentence_problems(visible: str) -> list[str]:
    """Name each sentence and each paragraph over its limit, by the sentence measure of the screen text rule; inline code counts as one word."""
    problems: list[str] = []
    for number, parts in _paragraphs(IMAGE.sub("", visible)):
        sentences = [
            sentence
            for part in parts
            for sentence in sentences_of(INLINE_CODE.sub(SLOT, part))
        ]
        for words, sentence in sentences:
            if words > MAX_SENTENCE_WORDS:
                problems.append(
                    f"PR body line {number} has a sentence of {words} words, at most {MAX_SENTENCE_WORDS} "
                    f'(it starts "{sentence.replace(SLOT, "`…`")[:40]}"). Split it into shorter sentences'
                )
        if len(sentences) > MAX_PARAGRAPH_SENTENCES:
            problems.append(
                f"PR body line {number} has a paragraph of {len(sentences)} sentences, at most "
                f'{MAX_PARAGRAPH_SENTENCES} (it starts "{parts[0][:40]}"). Split it into short paragraphs or a list'
            )
    return problems


def size_problems(body: str) -> list[str]:
    """Name a wall of visible text, every very long visible line, sentence and paragraph; empty when short."""
    problems: list[str] = []
    visible = _visible(body)
    size = len(visible.replace("\n", ""))
    if size > MAX_VISIBLE_CHARACTERS:
        problems.append(
            f"PR body shows {size:,} characters outside folded blocks and code blocks; "
            f"the limit is {MAX_VISIBLE_CHARACTERS:,}. Put a short summary first, "
            "and move each long list into a <details> block or link the plan"
        )
    for number, line in enumerate(visible.split("\n"), 1):
        if len(line) > MAX_LINE_CHARACTERS:
            problems.append(
                f"PR body line {number} has {len(line):,} characters "
                f'(it starts "{line.strip()[:40]}"); the limit is {MAX_LINE_CHARACTERS}. '
                "Split it into a list or short paragraphs, or move it into a <details> block"
            )
    return problems + _sentence_problems(visible)
