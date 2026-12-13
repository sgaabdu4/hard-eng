"""Positional selector and coordinate click checks for UI and E2E tests."""

import io
import re
import tokenize
from bisect import bisect_left
from dataclasses import dataclass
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
UI_ONLY_CALLS = frozenset({"closest", "matches", "find"})
FIRST_ARG_CALLS = frozenset({"click", "hover", "evaluate"})
FIND_ELEMENT_CALLS = frozenset(
    {"find_element", "find_elements", "findElement", "findElements"}
)
PY_SELECTOR_METHODS = frozenset(
    {
        "locator",
        "frame_locator",
        "query_selector",
        "query_selector_all",
        "wait_for_selector",
        "find_element",
        "find_elements",
        "click",
        "hover",
    }
)
PY_BY_METHODS = frozenset({"cssSelector", "xpath"})
SELECTOR_STRATEGIES = (
    "css_selector",
    "xpath",
    "class_name",
    "css selector",
    "class name",
)
NON_SELECTOR_ENGINES = (
    "text=",
    "role=",
    "label=",
    "placeholder=",
    "alt=",
    "title=",
    "data-testid=",
    "id=",
    "internal:",
)
NTH_SELECTOR = re.compile(r":(nth-child|nth-of-type)\s*\(")
XPATH_HEAD = re.compile(r"^\s*(?:\(\s*)?(?:xpath=|(?<!:)//[A-Za-z_*][\w:-]*)")
NUMERIC_PREDICATE = re.compile(r"\[\s*(?:\d+|last\s*\(\s*\))\s*\]")
HASHED_CSS_MODULE = re.compile(
    r"\.[A-Za-z][A-Za-z0-9-]*(?:_[A-Za-z0-9-]+)+___?(?:[A-Za-z0-9_]|-(?!-)){5,}(?![A-Za-z0-9_-])"
    r"|\._[A-Za-z](?:[A-Za-z0-9-]|_(?!_))*_[A-Za-z0-9]{5,}_\d+(?![A-Za-z0-9_-])"
)
QUOTED_VALUE = re.compile(r"'[^']*'|\"[^\"]*\"")
MOUSE_CLICK = re.compile(r"\bmouse\s*\.\s*click\s*\(")
TAP_AT_OFFSET = re.compile(r"\.\s*tapAt\s*\(\s*(?:const\s+)?Offset\s*\(")
SELECTOR_CALL = re.compile(
    r"(?:\b(?P<by>By)\s*\.\s*(?P<by_method>cssSelector|xpath)"
    r"|\b(?P<cy>cy)\s*\.\s*(?P<cy_method>get|contains)"
    r"|\b(?P<doc>document)\s*\.\s*(?P<doc_method>evaluate)"
    r"|(?P<dot>\.)\s*(?P<method>locator|frameLocator|frame_locator"
    r"|querySelector(?:All)?|query_selector(?:_all)?|waitForSelector"
    r"|wait_for_selector|find_elements?|findElements?"
    r"|closest|matches|find|click|hover|\$\$?)"
    r"|(?<![\w.$])(?P<bare>\$\$?))(?:\s*<[^<>()\n]+>)?\s*\("
)


@dataclass(frozen=True)
class CallArg:
    start: int
    raw: str
    keyword: str
    string: tuple[int, str] | None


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
    token: tokenize.TokenInfo, starts: list[int]
) -> tuple[int, str] | None:
    offset = starts[token.start[0] - 1] + token.start[1]
    if token.type == tokenize.FSTRING_MIDDLE:
        return offset, token.string
    if token.type == tokenize.STRING and (
        unwrapped := _unwrap_python_string(token.string)
    ):
        return offset + unwrapped[0], unwrapped[1]
    return None


def _token_offset(token: tokenize.TokenInfo, starts: list[int]) -> int:
    return starts[token.start[0] - 1] + token.start[1]


SKIPPED_PY_TOKENS = frozenset(
    {
        tokenize.NL,
        tokenize.NEWLINE,
        tokenize.COMMENT,
        tokenize.INDENT,
        tokenize.DEDENT,
    }
)


def _flush_py_arg(
    text: str,
    arg_start: int,
    end_at: int,
    keyword: str,
    chunks: list[tuple[int, str]],
    found: list[CallArg],
) -> None:
    if arg_start >= 0:
        found.append(
            CallArg(
                arg_start,
                text[arg_start:end_at].strip(),
                keyword,
                _join_chunks(chunks) if chunks else None,
            )
        )
        chunks.clear()


def _python_call_args(
    text: str,
    tokens: list[tokenize.TokenInfo],
    open_index: int,
    starts: list[int],
) -> list[CallArg]:
    found: list[CallArg] = []
    chunks: list[tuple[int, str]] = []
    depth, arg_start, kw, prev_name = 1, -1, "", ""
    for token in tokens[open_index + 1 :]:
        kind, value = token.type, token.string
        if kind in SKIPPED_PY_TOKENS:
            continue
        at = _token_offset(token, starts)
        if kind == tokenize.OP:
            depth += (value in OPENERS) - (value in CLOSERS)
            if depth == 0:
                _flush_py_arg(text, arg_start, at, kw, chunks, found)
                break
            if depth == 1 and value == ",":
                _flush_py_arg(text, arg_start, at, kw, chunks, found)
                arg_start, kw, prev_name = -1, "", ""
                continue
            if depth == 1 and value == "=" and prev_name:
                chunks.clear()
                arg_start, kw, prev_name = -1, prev_name, ""
                continue
        if arg_start < 0:
            arg_start = at
        if depth == 1 and (piece := _python_literal_piece(token, starts)):
            chunks.append(piece)
        prev_name = value if depth == 1 and kind == tokenize.NAME else ""
    return found


def _python_tokens(text: str) -> tuple[list[int], list[tokenize.TokenInfo]]:
    starts = line_starts(text)
    tokens: list[tokenize.TokenInfo] = []
    try:
        tokens.extend(tokenize.generate_tokens(io.StringIO(text).readline))
    except (tokenize.TokenError, SyntaxError):
        pass
    return starts, tokens


def _prev_code_tokens(
    tokens: list[tokenize.TokenInfo], index: int, count: int
) -> list[tokenize.TokenInfo]:
    found: list[tokenize.TokenInfo] = []
    cursor = index - 1
    while cursor >= 0 and len(found) < count:
        if tokens[cursor].type not in (
            tokenize.NL,
            tokenize.NEWLINE,
            tokenize.COMMENT,
            tokenize.INDENT,
            tokenize.DEDENT,
        ):
            found.append(tokens[cursor])
        cursor -= 1
    return found


def _python_hits(
    text: str, has_click: bool, has_selector: bool
) -> list[tuple[int, str]]:
    starts, tokens = _python_tokens(text)
    hits: list[tuple[int, str]] = []
    for index, token in enumerate(tokens):
        if token.type != tokenize.OP or token.string != "(":
            continue
        prev = _prev_code_tokens(tokens, index, 3)
        if len(prev) < 2 or prev[0].type != tokenize.NAME or prev[1].string != ".":
            continue
        method = prev[0].string
        if (
            has_click
            and method == "click"
            and len(prev) >= 3
            and prev[2].type == tokenize.NAME
            and prev[2].string == "mouse"
        ):
            args = _python_call_args(text, tokens, index, starts)
            if len(args) >= 2:
                hits.extend((arg.start, "mouse.click") for arg in args[:2])
            continue
        if not has_selector:
            continue
        if method in PY_BY_METHODS and (len(prev) < 3 or prev[2].string != "By"):
            continue
        if method not in PY_SELECTOR_METHODS and method not in PY_BY_METHODS:
            continue
        args = _python_call_args(text, tokens, index, starts)
        for offset, literal in _selected_strings(method, args):
            hits.extend(_literal_selector_hits(literal, offset))
    return hits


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


def _flush_slash_arg(
    body: str,
    base: int,
    seg_start: int,
    end_at: int,
    chunks: list[tuple[int, str]],
    found: list[CallArg],
) -> int:
    piece = body[seg_start:end_at]
    stripped = piece.lstrip()
    if stripped:
        offset = base + seg_start + (len(piece) - len(stripped))
        found.append(
            CallArg(
                offset,
                stripped.rstrip(),
                "",
                _join_chunks(chunks) if chunks else None,
            )
        )
    chunks.clear()
    return end_at + 1


def _scan_slash_gap(
    body: str,
    base: int,
    cursor: int,
    limit: int,
    state: tuple[int, int, int],
    chunks: list[tuple[int, str]],
    found: list[CallArg],
) -> tuple[int, int, int]:
    depth, template_depth, seg_start = state
    for pos in range(cursor, limit):
        ch = body[pos]
        if ch in OPENERS:
            depth += 1
        elif ch in CLOSERS:
            depth -= 1
        elif ch == "," and depth == 0 and template_depth == 0:
            seg_start = _flush_slash_arg(body, base, seg_start, pos, chunks, found)
    return depth, template_depth, seg_start


def _slash_call_args(
    suffix: str, text: str, masked: str, open_paren: int
) -> list[CallArg]:
    close_paren = closing(masked, open_paren)
    body = text[open_paren + 1 : close_paren]
    base = open_paren + 1
    found: list[CallArg] = []
    chunks: list[tuple[int, str]] = []
    state = (0, 0, 0)
    cursor = 0
    for comment, start, close, _ in scan(body, suffix):
        depth, template_depth, seg_start = _scan_slash_gap(
            body, base, cursor, start, state, chunks, found
        )
        cursor = close
        if not comment:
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
        state = (depth, template_depth, seg_start)
    _, _, seg_start = _scan_slash_gap(
        body, base, cursor, len(body), state, chunks, found
    )
    _flush_slash_arg(body, base, seg_start, len(body), chunks, found)
    return found


def _strategy_allows_selector(strategy: str) -> bool:
    lowered = strategy.lower()
    return any(token in lowered for token in SELECTOR_STRATEGIES)


def _selected_strings(call_name: str, args: list[CallArg]) -> list[tuple[int, str]]:
    if not args:
        return []
    if call_name == "contains":
        if len(args) < 2 or args[1].raw.startswith("{"):
            return []
        return [args[0].string] if args[0].string else []
    if call_name in FIRST_ARG_CALLS:
        return [args[0].string] if args[0].string and not args[0].keyword else []
    if call_name in FIND_ELEMENT_CALLS:
        if len(args) >= 2:
            by_arg = next((arg for arg in args if arg.keyword == "by"), args[0])
            val_arg = next((arg for arg in args if arg.keyword == "value"), args[1])
            if not _strategy_allows_selector(by_arg.raw):
                return []
            return [val_arg.string] if val_arg.string else []
        return []
    return [
        arg.string
        for arg in args
        if arg.string and (not arg.keyword or arg.keyword in SELECTOR_KEYWORDS)
    ]


def _selector_segments(literal: str, offset: int) -> list[tuple[int, str]]:
    segments: list[tuple[int, str]] = []
    start = 0
    while True:
        cut = literal.find(">>", start)
        if cut < 0:
            segments.append((offset + start, literal[start:]))
            return segments
        segments.append((offset + start, literal[start:cut]))
        start = cut + 2


def _literal_selector_hits(literal: str, offset: int) -> list[tuple[int, str]]:
    found: list[tuple[int, str]] = []
    for seg_offset, segment in _selector_segments(literal, offset):
        if segment.lstrip().startswith(NON_SELECTOR_ENGINES):
            continue
        cleaned = QUOTED_VALUE.sub(lambda m: " " * len(m[0]), segment)
        found.extend(
            (seg_offset + match.start(), match[1])
            for match in NTH_SELECTOR.finditer(cleaned)
        )
        if XPATH_HEAD.match(cleaned):
            found.extend(
                (seg_offset + match.start(), "indexed XPath")
                for match in NUMERIC_PREDICATE.finditer(cleaned)
            )
        found.extend(
            (seg_offset + match.start(), "hashed CSS-module class")
            for match in HASHED_CSS_MODULE.finditer(cleaned)
        )
    return found


def _slash_call_name(kind: str, call: re.Match[str], is_ui: bool) -> str | None:
    if call["by"]:
        return call["by_method"]
    if call["cy"]:
        return call["cy_method"] if kind == "javascript" else None
    if call["doc"]:
        return call["doc_method"]
    if call["bare"]:
        return call["bare"] if kind == "javascript" else None
    method = call["method"]
    if method in ("$", "$$"):
        return method if kind == "javascript" else None
    if method in UI_ONLY_CALLS:
        return method if kind == "javascript" and is_ui else None
    return method


def _slash_click_hits(
    kind: str,
    suffix: str,
    text: str,
    masked: str,
    spans: list[tuple[int, int, bool]],
) -> list[tuple[int, str]]:
    pattern, label = (
        (TAP_AT_OFFSET, "tapAt(Offset)")
        if kind == "dart"
        else (MOUSE_CLICK, "mouse.click")
    )
    hits: list[tuple[int, str]] = []
    for match in pattern.finditer(text):
        if covered(spans, match.start(), False) or covered(
            spans, match.end() - 1, False
        ):
            continue
        args = _slash_call_args(suffix, text, masked, match.end() - 1)
        if len(args) >= 2:
            hits.extend((arg.start, label) for arg in args[:2])
    return hits


def positional_selector_hits(
    name: str, text: str, kind: str, has_click: bool, has_selector: bool
) -> list[str]:
    """Each line where a UI or E2E test uses a positional selector or coordinate click."""
    if kind == "python":
        hits = _python_hits(text, has_click, has_selector)
    else:
        is_ui = ui_test(kind, name, text)
        spans = hidden_spans(name, text, len(text))
        masked = masked_text(text, spans)
        suffix = PurePosixPath(name).suffix
        hits = _slash_click_hits(kind, suffix, text, masked, spans) if has_click else []
        if has_selector:
            for call in SELECTOR_CALL.finditer(text):
                if covered(spans, call.start(), False):
                    continue
                call_name = _slash_call_name(kind, call, is_ui)
                if call_name is None:
                    continue
                args = _slash_call_args(suffix, text, masked, call.end() - 1)
                for offset, literal in _selected_strings(call_name, args):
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
