"""Positional selector and coordinate click checks for UI and E2E tests."""

import io
import re
import tokenize
from bisect import bisect_left
from pathlib import PurePosixPath

from real_clock import (
    CLOSERS,
    OPENERS,
    closing,
    covered,
    hidden_spans,
    masked_text,
    ui_test,
)
from source_scan import line_starts, newline_offsets, scan

POSITIONAL_TAIL = "use a role and accessible name, a label or a data attribute"
SELECTOR_KEYWORDS = frozenset({"selector", "value"})
UI_ONLY_CALLS = frozenset({"closest", "matches", "find", "$", "$$"})
NTH_SELECTOR = re.compile(r":(nth-child|nth-of-type)\s*\(")
INDEXED_XPATH = re.compile(
    r"(?:\(\s*)?(?:xpath=|(?<!:)//[A-Za-z_*][\w:-]*)[\s\S]*?\[\s*(?:\d+|last\s*\(\s*\))\s*\]"
)
HASHED_CSS_MODULE = re.compile(
    r"\.[A-Za-z][A-Za-z0-9-]*_[A-Za-z][A-Za-z0-9-]*___?(?:[A-Za-z0-9_]|-(?!-)){5,}(?![A-Za-z0-9_-])"
    r"|\._[A-Za-z][A-Za-z0-9-]*_[A-Za-z0-9]{5,}_\d+(?![A-Za-z0-9_-])"
)
QUOTED_VALUE = re.compile(r"'[^']*'|\"[^\"]*\"")
MOUSE_CLICK = re.compile(r"\bmouse\s*\.\s*click\s*\(")
TAP_AT_OFFSET = re.compile(r"\.\s*tapAt\s*\(\s*(?:const\s+)?Offset\s*\(")
SELECTOR_CALL = re.compile(
    r"(?:(?P<dot>\.)\s*(?P<method>locator|frameLocator|frame_locator"
    r"|querySelector(?:All)?|query_selector(?:_all)?|waitForSelector"
    r"|wait_for_selector|find_elements?|findElements?|cssSelector|xpath"
    r"|closest|matches|find|\$\$?)"
    r"|\b(?P<cy>cy)\s*\.\s*(?:get|find)"
    r"|(?<![\w.$])(?P<bare>\$\$?))(?:\s*<[^<>()\n]+>)?\s*\("
)


def _join_chunks(chunks: list[tuple[int, str]]) -> tuple[int, str]:
    base = chunks[0][0]
    parts: list[str] = []
    cursor = base
    for at, piece in chunks:
        if at > cursor:
            parts.append(" " * (at - cursor))
        parts.append(piece)
        cursor = at + len(piece)
    return base, "".join(parts)


def _flush_arg(chunks: list[tuple[int, str]], found: list[tuple[int, str]]) -> None:
    if chunks:
        found.append(_join_chunks(chunks))
        chunks.clear()


def _unwrap_python_string(raw: str) -> tuple[int, str] | None:
    start = 0
    while start < len(raw) and raw[start] in "rRbBuU":
        start += 1
    if start >= len(raw) or raw[start] not in "'\"":
        return None
    quote = (
        raw[start : start + 3]
        if raw[start : start + 3] in ("'''", '"""')
        else raw[start]
    )
    return start + len(quote), raw[start + len(quote) : len(raw) - len(quote)]


def _python_literal_piece(
    token: tokenize.TokenInfo, open_paren: int, starts: list[int]
) -> tuple[int, str] | None:
    offset = open_paren + starts[token.start[0] - 1] + token.start[1]
    if token.type == tokenize.FSTRING_MIDDLE:
        return offset, token.string
    if token.type == tokenize.STRING and (
        unwrapped := _unwrap_python_string(token.string)
    ):
        return offset + unwrapped[0], unwrapped[1]
    return None


def _python_call_strings(text: str, open_paren: int) -> list[tuple[int, str]]:
    starts = line_starts(text[open_paren:])
    found: list[tuple[int, str]] = []
    chunks: list[tuple[int, str]] = []
    depth, kw_skip, prev_name = 0, False, ""
    try:
        for token in tokenize.generate_tokens(io.StringIO(text[open_paren:]).readline):
            kind, value = token.type, token.string
            if kind == tokenize.OP:
                depth += (value in OPENERS) - (value in CLOSERS)
                if depth == 0:
                    break
                if depth == 1 and value == ",":
                    _flush_arg(chunks, found)
                    kw_skip = False
                elif depth == 1 and value == "=" and prev_name:
                    kw_skip = prev_name not in SELECTOR_KEYWORDS
                prev_name = ""
                continue
            if (
                depth == 1
                and not kw_skip
                and (piece := _python_literal_piece(token, open_paren, starts))
            ):
                chunks.append(piece)
            prev_name = value if depth == 1 and kind == tokenize.NAME else ""
    except (tokenize.TokenError, SyntaxError):
        pass
    _flush_arg(chunks, found)
    return found


def _unwrap_slash_literal(raw: str) -> tuple[int, str] | None:
    if not raw or raw[0] == "/":
        return None
    if raw[0] in "`}":
        tail = 2 if raw.endswith("${") else 1 if raw.endswith("`") else 0
        return 1, raw[1 : len(raw) - tail]
    lead = 1 if raw[0] == "r" and len(raw) > 1 and raw[1] in "'\"" else 0
    quote = (
        raw[lead : lead + 3]
        if raw[lead : lead + 3] in ("'''", '"""')
        else raw[lead : lead + 1]
    )
    return lead + len(quote), raw[lead + len(quote) : len(raw) - len(quote)]


def _slash_call_strings(
    suffix: str, text: str, masked: str, open_paren: int
) -> list[tuple[int, str]]:
    close_paren = closing(masked, open_paren)
    body = text[open_paren + 1 : close_paren]
    base = open_paren + 1
    found: list[tuple[int, str]] = []
    chunks: list[tuple[int, str]] = []
    depth, template_depth, cursor = 0, 0, 0
    for comment, start, close, _ in scan(body, suffix):
        for ch in body[cursor:start]:
            if ch in OPENERS:
                depth += 1
            elif ch in CLOSERS:
                depth -= 1
            elif ch == "," and depth == 0 and template_depth == 0:
                _flush_arg(chunks, found)
        cursor = close
        if comment:
            continue
        raw = body[start:close]
        if raw.startswith("}"):
            template_depth = max(0, template_depth - 1)
        if (
            depth == 0
            and template_depth == 0
            and (unwrapped := _unwrap_slash_literal(raw))
        ):
            chunks.append((base + start + unwrapped[0], unwrapped[1]))
        if raw.endswith("${") and raw[0] in "`}":
            template_depth += 1
    _flush_arg(chunks, found)
    return found


def _literal_selector_hits(literal: str, offset: int) -> list[tuple[int, str]]:
    found: list[tuple[int, str]] = [
        (offset + match.start(), match[1]) for match in NTH_SELECTOR.finditer(literal)
    ]
    cleaned = QUOTED_VALUE.sub(lambda m: " " * len(m[0]), literal)
    found.extend(
        (offset + match.start(), "indexed XPath")
        for match in INDEXED_XPATH.finditer(cleaned)
    )
    found.extend(
        (offset + match.start(), "hashed CSS-module class")
        for match in HASHED_CSS_MODULE.finditer(cleaned)
    )
    return found


def _selector_call_allowed(kind: str, call: re.Match[str], is_ui: bool) -> bool:
    if call["cy"]:
        return kind == "javascript"
    if call["bare"]:
        return kind == "javascript" and is_ui
    return call["method"] not in UI_ONLY_CALLS or (kind == "javascript" and is_ui)


def _click_hits(
    kind: str,
    text: str,
    spans: list[tuple[int, int, bool]],
    is_ui: bool,
) -> list[tuple[int, str]]:
    if not (
        is_ui
        or (kind == "dart" and "tester" in text)
        or (kind != "dart" and ("page" in text or "browser" in text))
    ):
        return []
    pattern, label = (
        (TAP_AT_OFFSET, "tapAt(Offset)")
        if kind == "dart"
        else (MOUSE_CLICK, "mouse.click")
    )
    return [
        (match.end() - 1, label)
        for match in pattern.finditer(text)
        if not covered(spans, match.start(), False)
        and not covered(spans, match.end() - 1, False)
    ]


def positional_selector_hits(
    name: str, text: str, kind: str, has_click: bool, has_selector: bool
) -> list[str]:
    """Each line where a UI or E2E test uses a positional selector or coordinate click."""
    is_ui = ui_test(kind, name, text)
    spans = hidden_spans(name, text, len(text))
    hits = _click_hits(kind, text, spans, is_ui) if has_click else []
    if has_selector:
        masked = masked_text(text, spans) if kind != "python" else ""
        suffix = PurePosixPath(name).suffix
        for call in SELECTOR_CALL.finditer(text):
            if covered(spans, call.start(), False) or not _selector_call_allowed(
                kind, call, is_ui
            ):
                continue
            strings = (
                _python_call_strings(text, call.end() - 1)
                if kind == "python"
                else _slash_call_strings(suffix, text, masked, call.end() - 1)
            )
            for offset, literal in strings:
                hits.extend(_literal_selector_hits(literal, offset))
    if not hits:
        return []
    lines = newline_offsets(text)
    found = dict.fromkeys(
        (bisect_left(lines, at) + 1, label) for at, label in sorted(hits)
    )
    return [
        f"{name}:{line} uses a positional selector ({label}): {POSITIONAL_TAIL}"
        for line, label in found
    ]
