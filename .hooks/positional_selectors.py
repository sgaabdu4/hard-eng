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
SELECTOR_KEYWORDS = frozenset({"selector"})
UI_ONLY_CALLS = frozenset({"closest", "matches", "find", "contains"})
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
CSS_XPATH_STRATEGIES = ("css_selector", "xpath", "css selector")
CLASS_STRATEGIES = ("class_name", "class name")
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
SKIPPED_PY_TOKENS = frozenset(
    {
        tokenize.NL,
        tokenize.NEWLINE,
        tokenize.COMMENT,
        tokenize.INDENT,
        tokenize.DEDENT,
    }
)
NTH_SELECTOR = re.compile(r":(nth-child|nth-of-type)\s*\([^)]*\)?")
XPATH_HEAD = re.compile(r"^\s*(?:\(\s*)?(?:xpath=|(?<!:)\.?//[A-Za-z_*][\w:-]*)")
NUMERIC_PREDICATE = re.compile(r"\[\s*(?:\d+|last\s*\(\s*\))\s*\]")
HASHED_CSS_MODULE = re.compile(
    r"\.[A-Za-z][A-Za-z0-9-]*(?:_[A-Za-z0-9-]+)+___?(?:[A-Za-z0-9_]|-(?!-)){5,}(?![A-Za-z0-9_-])"
    r"|\._[A-Za-z](?:[A-Za-z0-9-]|_(?!_))*_[A-Za-z0-9]{5,}_\d+(?![A-Za-z0-9_-])"
)
QUOTED_VALUE = re.compile(r"'(?:\\.|[^'\\])*'|\"(?:\\.|[^\"\\])*\"")
NON_UI_DOLLAR = re.compile(
    r"""['"](?:cheerio|jquery)['"]|\b(?:const|let|var)\s+\$\s*=\s*load\s*\("""
)
CY_CALL = re.compile(r"\bcy\s*\.")
MOUSE_CLICK = re.compile(r"\bmouse\s*\.\s*click\s*\(")
TAP_AT_OFFSET = re.compile(r"\.\s*tapAt\s*\(\s*(?:const\s+)?Offset\s*\(")
SELECTOR_CALL = re.compile(
    r"(?:\b(?P<by>By)\s*\.\s*(?P<by_method>css|xpath|className)"
    r"|\b(?P<cy>cy)\s*\.\s*(?P<cy_method>get|contains)"
    r"|\b(?P<doc>document)\s*\.\s*(?P<doc_method>evaluate)"
    r"|\b(?P<drecv>browser|page|frame|driver)\s*\.\s*(?P<dmethod>\$\$?)"
    r"|(?<=\))\s*\.\s*(?P<cmethod>\$\$?)"
    r"|(?P<dot>\.)\s*(?P<method>locator|frameLocator|frame_locator"
    r"|querySelector(?:All)?|query_selector(?:_all)?|waitForSelector"
    r"|wait_for_selector|find_elements?|findElements?"
    r"|closest|matches|find|contains|click|hover|\$\$?)"
    r"|(?<![\w.$])(?P<bare>\$\$?))(?:\s*<[^<>()\n]+>)?\s*\("
)


@dataclass(frozen=True)
class CallArg:
    start: int
    end: int
    raw: str
    keyword: str
    string: tuple[int, str, bool] | None


def _line_offsets_in(text: str, start: int, end: int) -> list[int]:
    offsets: list[int] = []
    pos = start
    while pos < end:
        line_end = text.find("\n", pos, end)
        stop = end if line_end < 0 else line_end
        segment = text[pos:stop]
        stripped = segment.lstrip()
        if stripped:
            offsets.append(pos + len(segment) - len(stripped))
        if line_end < 0:
            break
        pos = line_end + 1
    return offsets or [start]


def _unescape_literal(literal: str, offset: int) -> tuple[str, list[int]]:
    if "\\" not in literal:
        return literal, []
    chars: list[str] = []
    offsets: list[int] = []
    index = 0
    while index < len(literal):
        if literal[index] == "\\" and index + 1 < len(literal):
            nxt = literal[index + 1]
            chars.append("\n" if nxt == "n" else "\t" if nxt == "t" else nxt)
            offsets.append(offset + index)
            index += 2
        else:
            chars.append(literal[index])
            offsets.append(offset + index)
            index += 1
    return "".join(chars), offsets


def _source_offset(offset: int, offsets: list[int], pos: int) -> int:
    if not offsets:
        return offset + pos
    return offsets[min(pos, len(offsets) - 1)]


def _join_chunks(
    text: str, chunks: list[tuple[int, str, bool]]
) -> tuple[int, str, bool]:
    base = chunks[0][0]
    parts: list[str] = []
    cursor = base
    is_raw = all(flag for _, _, flag in chunks)
    for at, piece, _ in chunks:
        if at > cursor:
            parts.append("".join("\n" if ch == "\n" else " " for ch in text[cursor:at]))
        parts.append(piece)
        cursor = at + len(piece)
    return base, "".join(parts), is_raw


def _unwrap_python_string(raw: str) -> tuple[int, str, bool] | None:
    start = 0
    while start < len(raw) and raw[start] in "rRbBuU":
        start += 1
    if start >= len(raw) or raw[start] not in "'\"":
        return None
    is_raw = "r" in raw[:start].lower()
    quote = (
        raw[start : start + 3]
        if raw[start : start + 3] in ("'''", '"""')
        else raw[start]
    )
    return start + len(quote), raw[start + len(quote) : len(raw) - len(quote)], is_raw


def _python_literal_piece(
    token: tokenize.TokenInfo, starts: list[int]
) -> tuple[int, str, bool] | None:
    offset = starts[token.start[0] - 1] + token.start[1]
    if token.type == tokenize.FSTRING_MIDDLE:
        return offset, token.string, False
    if token.type == tokenize.STRING and (
        unwrapped := _unwrap_python_string(token.string)
    ):
        return offset + unwrapped[0], unwrapped[1], unwrapped[2]
    return None


def _token_offset(token: tokenize.TokenInfo, starts: list[int]) -> int:
    return starts[token.start[0] - 1] + token.start[1]


def _token_end(token: tokenize.TokenInfo, starts: list[int]) -> int:
    return starts[token.end[0] - 1] + token.end[1]


def _flush_py_arg(
    text: str,
    span: tuple[int, int],
    keyword: str,
    chunks: list[tuple[int, str, bool]],
    found: list[CallArg],
) -> None:
    arg_start, arg_end = span
    if arg_start >= 0:
        found.append(
            CallArg(
                arg_start,
                arg_end,
                text[arg_start:arg_end].strip(),
                keyword,
                _join_chunks(text, chunks) if chunks else None,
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
    chunks: list[tuple[int, str, bool]] = []
    depth, arg_start, arg_end, kw, prev_name = 1, -1, -1, "", ""
    for index in range(open_index + 1, len(tokens)):
        token = tokens[index]
        kind, value = token.type, token.string
        if kind in SKIPPED_PY_TOKENS:
            continue
        at = _token_offset(token, starts)
        if kind == tokenize.OP:
            depth += (value in OPENERS) - (value in CLOSERS)
            if depth == 0:
                _flush_py_arg(text, (arg_start, arg_end), kw, chunks, found)
                break
            if depth == 1 and value == ",":
                _flush_py_arg(text, (arg_start, arg_end), kw, chunks, found)
                arg_start, arg_end, kw, prev_name = -1, -1, "", ""
                continue
            if depth == 1 and value == "=" and prev_name:
                chunks.clear()
                arg_start, arg_end, kw, prev_name = -1, -1, prev_name, ""
                continue
        if arg_start < 0:
            arg_start = at
        arg_end = _token_end(token, starts)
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
        if tokens[cursor].type not in SKIPPED_PY_TOKENS:
            found.append(tokens[cursor])
        cursor -= 1
    return found


def _python_coordinate_args(args: list[CallArg]) -> list[CallArg]:
    by_name = {arg.keyword: arg for arg in args if arg.keyword in ("x", "y")}
    positional = [arg for arg in args if not arg.keyword]
    selected: list[CallArg] = []
    for axis, pos_index in (("x", 0), ("y", 1)):
        if axis in by_name:
            selected.append(by_name[axis])
        elif pos_index < len(positional):
            selected.append(positional[pos_index])
    return selected if len(selected) == 2 else []


def _mask_python_comments(
    text: str, tokens: list[tokenize.TokenInfo], starts: list[int]
) -> str:
    parts: list[str] = []
    last = 0
    for token in tokens:
        if token.type == tokenize.COMMENT:
            at = _token_offset(token, starts)
            end = _token_end(token, starts)
            parts.extend([text[last:at], " " * (end - at)])
            last = end
    return "".join([*parts, text[last:]]) if last else text


def _python_hits(
    text: str, has_click: bool, has_selector: bool
) -> list[tuple[int, str]]:
    starts, tokens = _python_tokens(text)
    comment_masked = _mask_python_comments(text, tokens, starts) if has_click else text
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
            coords = _python_coordinate_args(
                _python_call_args(text, tokens, index, starts)
            )
            for arg in coords:
                hits.extend(
                    (at, "mouse.click")
                    for at in _line_offsets_in(comment_masked, arg.start, arg.end)
                )
            continue
        if not has_selector or method not in PY_SELECTOR_METHODS:
            continue
        args = _python_call_args(text, tokens, index, starts)
        for offset, literal, is_raw, mode in _selected_strings(method, args):
            hits.extend(_literal_selector_hits(text, literal, offset, is_raw, mode))
    return hits


def _unwrap_slash_literal(
    raw: str, raw_template: bool = False
) -> tuple[int, str, bool] | None:
    if not raw or raw[0] == "/":
        return None
    if raw[0] in "`}":
        tail = 2 if raw.endswith("${") else 1 if raw.endswith("`") else 0
        return 1, raw[1 : len(raw) - tail], raw_template
    lead = 1 if raw[0] == "r" and len(raw) > 1 and raw[1] in "'\"" else 0
    quote = (
        raw[lead : lead + 3]
        if raw[lead : lead + 3] in ("'''", '"""')
        else raw[lead : lead + 1]
    )
    return lead + len(quote), raw[lead + len(quote) : len(raw) - len(quote)], bool(lead)


def _flush_slash_arg(
    text: str,
    span: tuple[int, int],
    chunks: list[tuple[int, str, bool]],
    found: list[CallArg],
) -> tuple[int, int]:
    arg_start, arg_end = span
    if arg_start >= 0:
        found.append(
            CallArg(
                arg_start,
                arg_end,
                text[arg_start:arg_end].strip(),
                "",
                _join_chunks(text, chunks) if chunks else None,
            )
        )
    chunks.clear()
    return -1, -1


def _scan_slash_gap(
    text: str,
    body: str,
    base: int,
    bounds: tuple[int, int],
    state: tuple[int, int, int, int],
    chunks: list[tuple[int, str, bool]],
    found: list[CallArg],
) -> tuple[int, int, int, int]:
    cursor, limit = bounds
    depth, template_depth, arg_start, arg_end = state
    for pos in range(cursor, limit):
        ch = body[pos]
        if ch in OPENERS:
            depth += 1
        elif ch in CLOSERS:
            depth -= 1
        elif ch == "," and depth == 0 and template_depth == 0:
            arg_start, arg_end = _flush_slash_arg(
                text, (arg_start, arg_end), chunks, found
            )
            continue
        if not ch.isspace():
            if arg_start < 0:
                arg_start = base + pos
            arg_end = base + pos + 1
    return depth, template_depth, arg_start, arg_end


def _slash_call_args(
    suffix: str, text: str, masked: str, open_paren: int
) -> list[CallArg]:
    close_paren = closing(masked, open_paren)
    body = text[open_paren + 1 : close_paren]
    base = open_paren + 1
    found: list[CallArg] = []
    chunks: list[tuple[int, str, bool]] = []
    state = (0, 0, -1, -1)
    raw_template = False
    cursor = 0
    for comment, start, close, _ in scan(body, suffix):
        depth, template_depth, arg_start, arg_end = _scan_slash_gap(
            text, body, base, (cursor, start), state, chunks, found
        )
        cursor = close
        if not comment:
            if arg_start < 0:
                arg_start = base + start
            arg_end = base + close
            raw = body[start:close]
            if raw.startswith("`") and depth == 0 and template_depth == 0:
                raw_template = body[:start].rstrip().endswith("String.raw")
            if raw.startswith("}"):
                template_depth = max(0, template_depth - 1)
            if (
                depth == 0
                and template_depth == 0
                and (unwrapped := _unwrap_slash_literal(raw, raw_template))
            ):
                chunks.append((base + start + unwrapped[0], unwrapped[1], unwrapped[2]))
            if raw.endswith("${") and raw[0] in "`}":
                template_depth += 1
            elif raw.endswith("`") and template_depth == 0:
                raw_template = False
        state = (depth, template_depth, arg_start, arg_end)
    _, _, arg_start, arg_end = _scan_slash_gap(
        text, body, base, (cursor, len(body)), state, chunks, found
    )
    _flush_slash_arg(text, (arg_start, arg_end), chunks, found)
    return found


def _find_element_strings(args: list[CallArg]) -> list[tuple[int, str, bool, str]]:
    if len(args) < 2:
        return []
    by_arg = next((arg for arg in args if arg.keyword == "by"), args[0])
    val_arg = next((arg for arg in args if arg.keyword == "value"), args[1])
    if not val_arg.string:
        return []
    lowered = by_arg.raw.lower()
    if any(token in lowered for token in CLASS_STRATEGIES):
        return [(*val_arg.string, "class")]
    if "xpath" in lowered:
        return [(*val_arg.string, "xpath")]
    if any(token in lowered for token in CSS_XPATH_STRATEGIES):
        return [(*val_arg.string, "default")]
    return []


def _first_arg_strings(
    call_name: str, args: list[CallArg]
) -> list[tuple[int, str, bool, str]]:
    if call_name in ("click", "hover"):
        named = next(
            (arg for arg in args if arg.keyword == "selector" and arg.string), None
        )
        if named and named.string:
            return [(*named.string, "default")]
    mode = "xpath" if call_name == "evaluate" else "default"
    return [(*args[0].string, mode)] if args[0].string and not args[0].keyword else []


def _contains_strings(args: list[CallArg]) -> list[tuple[int, str, bool, str]]:
    if len(args) < 2 or not args[0].string:
        return []
    second = args[1]
    has_content = (
        len(args) >= 3
        or second.string is not None
        or second.raw.startswith("/")
        or second.raw.lstrip("+-")[:1].isdigit()
    )
    return [(*args[0].string, "default")] if has_content else []


def _selected_strings(
    call_name: str, args: list[CallArg]
) -> list[tuple[int, str, bool, str]]:
    if not args:
        return []
    if call_name == "contains":
        return _contains_strings(args)
    if call_name in FIRST_ARG_CALLS:
        return _first_arg_strings(call_name, args)
    if call_name in FIND_ELEMENT_CALLS:
        return _find_element_strings(args)
    mode = (
        "class"
        if call_name == "className"
        else "xpath"
        if call_name == "xpath"
        else "default"
    )
    return [
        (*arg.string, mode)
        for arg in args
        if arg.string and (not arg.keyword or arg.keyword in SELECTOR_KEYWORDS)
    ]


def _selector_segments(cleaned: str) -> list[tuple[int, str]]:
    segments: list[tuple[int, str]] = []
    start = 0
    while True:
        cut = cleaned.find(">>", start)
        if cut < 0:
            segments.append((start, cleaned[start:]))
            return segments
        segments.append((start, cleaned[start:cut]))
        start = cut + 2


def _span_lines(
    source_text: str,
    offset: int,
    offsets: list[int],
    start_pos: int,
    end_pos: int,
) -> list[int]:
    src_start = _source_offset(offset, offsets, start_pos)
    src_end = _source_offset(offset, offsets, max(start_pos, end_pos - 1)) + 1
    return _line_offsets_in(source_text, src_start, src_end)


def _literal_selector_hits(
    source_text: str,
    literal: str,
    offset: int,
    is_raw: bool = False,
    mode: str = "default",
) -> list[tuple[int, str]]:
    decoded = literal
    offsets: list[int] = []
    if not is_raw:
        decoded, offsets = _unescape_literal(literal, offset)
    cleaned = QUOTED_VALUE.sub(lambda m: " " * len(m[0]), decoded)
    if mode == "class":
        return [
            (
                _source_offset(offset, offsets, max(0, match.start() - 1)),
                "hashed CSS-module class",
            )
            for match in HASHED_CSS_MODULE.finditer("." + cleaned)
        ]
    found: list[tuple[int, str]] = []
    for seg_start, segment in _selector_segments(cleaned):
        if segment.lstrip().startswith(NON_SELECTOR_ENGINES):
            continue
        for match in NTH_SELECTOR.finditer(segment):
            found.extend(
                (at, match[1])
                for at in _span_lines(
                    source_text,
                    offset,
                    offsets,
                    seg_start + match.start(),
                    seg_start + match.end(),
                )
            )
        if mode == "xpath" or XPATH_HEAD.match(segment):
            for match in NUMERIC_PREDICATE.finditer(segment):
                found.extend(
                    (at, "indexed XPath")
                    for at in _span_lines(
                        source_text,
                        offset,
                        offsets,
                        seg_start + match.start(),
                        seg_start + match.end(),
                    )
                )
        found.extend(
            (
                _source_offset(offset, offsets, seg_start + match.start()),
                "hashed CSS-module class",
            )
            for match in HASHED_CSS_MODULE.finditer(segment)
        )
    return found


def _slash_call_name(
    kind: str, call: re.Match[str], is_ui: bool, has_non_ui_dollar: bool
) -> str | None:
    if call["by"]:
        return call["by_method"]
    if call["cy"]:
        return call["cy_method"] if kind == "javascript" else None
    if call["doc"]:
        return call["doc_method"]
    if call["dmethod"]:
        return call["dmethod"] if kind == "javascript" else None
    if call["cmethod"]:
        return (
            call["cmethod"]
            if kind == "javascript"
            and (call["cmethod"] == "$$" or not has_non_ui_dollar)
            else None
        )
    if call["bare"]:
        return (
            call["bare"]
            if kind == "javascript" and (call["bare"] == "$$" or not has_non_ui_dollar)
            else None
        )
    method = call["method"]
    if method in ("$", "$$") or method in UI_ONLY_CALLS:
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
            for arg in args[:2]:
                hits.extend(
                    (at, label) for at in _line_offsets_in(masked, arg.start, arg.end)
                )
    return hits


def positional_selector_hits(
    name: str, text: str, kind: str, has_click: bool, has_selector: bool
) -> list[str]:
    """Each line where a UI or E2E test uses a positional selector or coordinate click."""
    if kind == "python":
        hits = _python_hits(text, has_click, has_selector)
    else:
        is_ui = ui_test(kind, name, text) or (
            kind == "javascript" and (".cy." in name or bool(CY_CALL.search(text)))
        )
        spans = hidden_spans(name, text, len(text))
        masked = masked_text(text, spans)
        suffix = PurePosixPath(name).suffix
        hits = _slash_click_hits(kind, suffix, text, masked, spans) if has_click else []
        if has_selector:
            has_non_ui_dollar = kind == "javascript" and bool(
                NON_UI_DOLLAR.search(text)
            )
            for call in SELECTOR_CALL.finditer(text):
                if covered(spans, call.start(), False):
                    continue
                call_name = _slash_call_name(kind, call, is_ui, has_non_ui_dollar)
                if call_name is None:
                    continue
                args = _slash_call_args(suffix, text, masked, call.end() - 1)
                for offset, literal, is_raw, mode in _selected_strings(call_name, args):
                    hits.extend(
                        _literal_selector_hits(text, literal, offset, is_raw, mode)
                    )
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
