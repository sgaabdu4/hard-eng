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
from source_scan import blank_spans, line_starts, newline_offsets, scan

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
CSS_STRATEGIES = ("css_selector", "css selector")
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
    {tokenize.NL, tokenize.NEWLINE, tokenize.COMMENT, tokenize.INDENT, tokenize.DEDENT}
)
NTH_SELECTOR = re.compile(r":(nth-child|nth-of-type)\s*\([^)]*\)?")
XPATH_HEAD = re.compile(r"^\s*(?:\(\s*)?(?:xpath=|(?<!:)\.?//[A-Za-z_*][\w:-]*)")
NUMERIC_PREDICATE = re.compile(r"\[\s*(?:\d+|last\s*\(\s*\))\s*\]")
HASHED_CSS_MODULE = re.compile(
    r"\.[A-Za-z][A-Za-z0-9-]*(?:_[A-Za-z0-9-]+)+___?(?:[A-Za-z0-9_]|-(?!-)){5,}(?![A-Za-z0-9_-])"
    r"|\._[A-Za-z](?:[A-Za-z0-9-]|_(?!_))*_[A-Za-z0-9]{5,}_\d+(?![A-Za-z0-9_-])"
)
QUOTED_VALUE = re.compile(r"'(?:\\.|[^'\\])*'|\"(?:\\.|[^\"\\])*\"")
CY_CALL = re.compile(r"\bcy\s*\.")
MOUSE_CLICK = re.compile(r"\bmouse\s*\.\s*click\s*\(")
TAP_AT_OFFSET = re.compile(r"\.\s*tapAt\s*\(\s*(?:const\s+)?Offset\s*\(")
IMPORT_FROM = re.compile(
    r"(?<!\.)\bimport\b(?!\s+type\b)\s+([\w$*,\s{}]+?)\s*\bfrom\s*(['\"])"
)
FUNC_DOLLAR = re.compile(
    r"(?<!\.)\bfunction\s*\*?\s*(\$\$?)(?![\w$])\s*(?:<[^<>()\n]+>)?\s*\("
)
FUNC_DOLLAR_PARAM = re.compile(
    r"(?<!\.)\bfunction\s*\*?\s*[\w$]*\s*(?:<[^<>()\n]+>)?\s*\(([^()]*\$\$?[^()]*)\)"
    r"(?:\s*:\s*[^={;\n]+)?\s*\{"
)
ARROW_DOLLAR_PARAM = re.compile(r"\(([^()]*\$\$?[^()]*)\)(?:\s*:\s*[^={;\n]+)?\s*=>")
ARROW_SINGLE_DOLLAR = re.compile(r"(?<![\w.$])(\$\$?)\s*=>")
VAR_DECL = re.compile(r"(?<!\.)\b(?:const|let|var)\b")
DECLARE_BEFORE = re.compile(r"\bdeclare\s+(?:async\s+)?$")
DECLARE_OR_AS_BEFORE = re.compile(r"(?:\bdeclare|\bas)\s+$")
ENUM_AFTER = re.compile(r"\s+enum\b")
IDENT_AT = re.compile(r"[A-Za-z_$][\w$]*")
UI_DOLLAR_MODULES = re.compile(
    r"^(?:@wdio/|webdriverio(?:/|$)|@playwright/|playwright(?:/|$)"
    r"|puppeteer(?:/|$)|cypress(?:/|$))"
)
UI_DOLLAR_RHS = re.compile(
    r"^(?:await\s+)?(?:browser|page|frame|driver)(?![\w$])"
    r"(?:\s*(?:[;,\n)}\]]|$|\.\s*\$\$?(?![\w$])))"
)
REQUIRE_CALL = re.compile(r"^require\s*\(\s*['\"]")
OPTIONS_NAME = re.compile(
    r"^(?:options?|opts?|config|cfg)$|(?:Options|Opts|Config)$|_(?:options?|opts?|config)$"
)
OPTIONS_TYPE = re.compile(r"\{|\b(?:Options|Loggable|Timeoutable)\b")
CONT_BEFORE = frozenset("=,+?*:&|.-/>")
CONT_AFTER = frozenset(".,?:&|")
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


@dataclass(frozen=True)
class JsContext:
    text: str
    masked: str
    comment_blanked: str
    dollars: dict[str, list[tuple[int, int, bool]]]
    values: dict[str, list[tuple[int, int, str]]]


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
    return offsets[min(pos, len(offsets) - 1)] if offsets else offset + pos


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


def _tok_pos(point: tuple[int, int], starts: list[int]) -> int:
    return starts[point[0] - 1] + point[1]


def _python_literal_piece(
    token: tokenize.TokenInfo, starts: list[int]
) -> tuple[int, str, bool] | None:
    offset = _tok_pos(token.start, starts)
    if token.type == tokenize.FSTRING_MIDDLE:
        return offset, token.string, False
    if token.type == tokenize.STRING and (
        unwrapped := _unwrap_python_string(token.string)
    ):
        return offset + unwrapped[0], unwrapped[1], unwrapped[2]
    return None


def _flush_arg(
    text: str,
    span: tuple[int, int],
    chunks: list[tuple[int, str, bool]],
    found: list[CallArg],
    keyword: str = "",
) -> tuple[int, int]:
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
    return -1, -1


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
        at = _tok_pos(token.start, starts)
        if kind == tokenize.OP:
            depth += (value in OPENERS) - (value in CLOSERS)
            if depth == 0:
                _flush_arg(text, (arg_start, arg_end), chunks, found, kw)
                break
            if depth == 1 and value == ",":
                arg_start, arg_end = _flush_arg(
                    text, (arg_start, arg_end), chunks, found, kw
                )
                kw = prev_name = ""
                continue
            if depth == 1 and value == "=" and prev_name:
                chunks.clear()
                arg_start, arg_end, kw, prev_name = -1, -1, prev_name, ""
                continue
        if arg_start < 0:
            arg_start = at
        arg_end = _tok_pos(token.end, starts)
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


def _python_hits(
    text: str, has_click: bool, has_selector: bool
) -> list[tuple[int, str]]:
    starts, tokens = _python_tokens(text)
    comment_blanked = blank_spans(
        text,
        (
            (_tok_pos(token.start, starts), _tok_pos(token.end, starts))
            for token in tokens
            if token.type == tokenize.COMMENT
        ),
    )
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
                    for at in _line_offsets_in(comment_blanked, arg.start, arg.end)
                )
            continue
        if not has_selector or method not in PY_SELECTOR_METHODS:
            continue
        args = _python_call_args(text, tokens, index, starts)
        for offset, literal, is_raw, mode in _selected_strings(method, args):
            hits.extend(
                _literal_selector_hits(comment_blanked, literal, offset, is_raw, mode)
            )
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
            arg_start, arg_end = _flush_arg(text, (arg_start, arg_end), chunks, found)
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
    _flush_arg(text, (arg_start, arg_end), chunks, found)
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
    if any(token in lowered for token in CSS_STRATEGIES):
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


def _skip_ws(text: str, pos: int, step: int = 1) -> int:
    while 0 <= pos < len(text) and text[pos].isspace():
        pos += step
    return pos


def _split_top(body: str, sep: str = ",") -> list[str]:
    parts: list[str] = []
    depth = start = 0
    for index, ch in enumerate(body):
        depth += (ch in OPENERS) - (ch in CLOSERS)
        if ch == sep and depth == 0:
            parts.append(body[start:index])
            start = index + 1
    return [*parts, body[start:]]


def _pattern_names(pattern: str, is_param: bool = False) -> list[str]:
    clean = pattern.strip()
    if not clean:
        return []
    if is_param or (clean[0] in "{[" and clean[-1] in "}]"):
        inner = clean if is_param else clean[1:-1]
        is_obj = not is_param and clean[0] == "{"
        names: list[str] = []
        for raw in _split_top(inner):
            item = _split_top(raw, "=")[0].strip().removeprefix("...").strip()
            if not item:
                continue
            if is_param:
                item = _split_top(item, ":")[0].strip().rstrip("?").strip()
            elif is_obj:
                item = _split_top(item, ":")[-1].strip()
            names.extend(_pattern_names(item))
        return names
    return [clean] if IDENT_AT.fullmatch(clean) else []


def _import_names(clause: str) -> list[str]:
    found: list[str] = []
    for raw in clause.replace("{", ",").replace("}", ",").split(","):
        item = " ".join(raw.split())
        if item and not item.startswith("type "):
            cand = item.rpartition(" as ")[2].strip() if " as " in item else item
            if IDENT_AT.fullmatch(cand):
                found.append(cand)
    return found


def _read_quoted(text: str, quote_pos: int) -> str:
    if quote_pos >= len(text) or text[quote_pos] not in "'\"":
        return ""
    end = text.find(text[quote_pos], quote_pos + 1)
    return text[quote_pos + 1 : end] if end > quote_pos else ""


def _brace_scopes(masked: str) -> list[tuple[int, int]]:
    stack: list[int] = []
    scopes = [(0, len(masked))]
    for index, ch in enumerate(masked):
        if ch == "{":
            stack.append(index)
        elif ch == "}" and stack:
            scopes.append((stack.pop(), index + 1))
    return scopes


def _enclosing_scope(scopes: list[tuple[int, int]], at: int) -> tuple[int, int]:
    return min(
        (s for s in scopes if s[0] <= at < s[1]),
        key=lambda s: s[1] - s[0],
        default=scopes[0],
    )


def _advance_type_annot(masked: str, pos: int) -> tuple[str, int]:
    depth = angle = 0
    start = pos = pos + 1
    while pos < len(masked):
        ch = masked[pos]
        if ch == "=" and masked[pos : pos + 2] == "=>":
            pos += 2
            continue
        depth += (ch in OPENERS) - (ch in CLOSERS)
        angle += (ch == "<") - (ch == ">" and angle > 0)
        if depth < 0 or (depth == 0 and angle == 0 and ch in "=,;"):
            break
        if depth == 0 and angle == 0 and ch == "\n":
            nxt = _skip_ws(masked, pos + 1)
            if masked[start:pos].strip() and masked[nxt : nxt + 1] not in "=|&":
                break
        pos += 1
    return masked[start:pos].strip(), pos


def _skip_rhs(masked: str, pos: int) -> int:
    depth, prev = 0, ""
    while pos < len(masked):
        ch = masked[pos]
        depth += (ch in OPENERS) - (ch in CLOSERS)
        if depth < 0 or (depth == 0 and ch in ",;"):
            return pos
        if depth == 0 and ch == "\n":
            nxt = _skip_ws(masked, pos + 1)
            if prev not in CONT_BEFORE and masked[nxt : nxt + 1] not in CONT_AFTER:
                return pos
        prev = prev if ch.isspace() else ch
        pos += 1
    return pos


def _iter_js_var_decls(masked: str) -> list[tuple[int, list[str], bool, str, int]]:
    decls: list[tuple[int, list[str], bool, str, int]] = []
    for match in VAR_DECL.finditer(masked):
        if DECLARE_OR_AS_BEFORE.search(
            masked, max(0, match.start() - 16), match.start()
        ) or ENUM_AFTER.match(masked, match.end()):
            continue
        pos = match.end()
        while (pos := _skip_ws(masked, pos)) < len(masked):
            destructured = masked[pos] in "{["
            if destructured:
                close = closing(masked, pos)
                names, pos = _pattern_names(masked[pos : close + 1]), close + 1
            elif ident := IDENT_AT.match(masked, pos):
                names, pos = [ident[0]], ident.end()
            else:
                break
            pos = _skip_ws(masked, pos)
            if masked[pos : pos + 1] == "!":
                pos = _skip_ws(masked, pos + 1)
            type_annot = ""
            if masked[pos : pos + 1] == ":":
                type_annot, pos = _advance_type_annot(masked, pos)
                pos = _skip_ws(masked, pos)
            rhs_start = -1
            if masked[pos : pos + 1] == "=" and masked[pos : pos + 2] not in (
                "==",
                "=>",
            ):
                rhs_start = _skip_ws(masked, pos + 1)
                pos = _skip_rhs(masked, rhs_start)
            decls.append((match.start(), names, destructured, type_annot, rhs_start))
            if masked[pos : pos + 1] != ",":
                break
            pos += 1
    return decls


def _is_ui_dollar_rhs(text: str, comment_blanked: str, rhs_start: int) -> bool:
    if rhs_start < 0:
        return False
    head = comment_blanked[rhs_start : rhs_start + 120]
    if UI_DOLLAR_RHS.match(head):
        return True
    if req := REQUIRE_CALL.match(head):
        return bool(
            UI_DOLLAR_MODULES.match(_read_quoted(text, rhs_start + req.end() - 1))
        )
    return False


def _classify_contains_rhs(
    comment_blanked: str, name: str, type_annot: str, rhs_start: int
) -> str:
    if rhs_start >= 0:
        head = comment_blanked[rhs_start : rhs_start + 80].lstrip()
        if head.lstrip("(").startswith("{") or head.startswith("Object.assign("):
            return "options"
        if (
            head[:1] in ("'", '"', "`", "/")
            or head.lstrip("+-")[:1].isdigit()
            or head.startswith(("new RegExp", "String(", "Number("))
        ):
            return "content"
    return (
        "options"
        if OPTIONS_TYPE.search(type_annot) or OPTIONS_NAME.search(name)
        else "content"
    )


def _add_dollar_param_bindings(
    masked: str, dollars: dict[str, list[tuple[int, int, bool]]]
) -> None:
    for pattern, is_func, parse in (
        (FUNC_DOLLAR_PARAM, True, True),
        (ARROW_DOLLAR_PARAM, False, True),
        (ARROW_SINGLE_DOLLAR, False, False),
    ):
        for match in pattern.finditer(masked):
            start = match.end() - 1 if is_func else _skip_ws(masked, match.end())
            end = (
                closing(masked, start) + 1
                if masked[start : start + 1] == "{"
                else _skip_rhs(masked, start)
            )
            names = _pattern_names(match[1], is_param=True) if parse else [match[1]]
            for name in names:
                if name in ("$", "$$"):
                    dollars.setdefault(name, []).append((start, end, False))


def _js_context(text: str, masked: str, comment_blanked: str) -> JsContext:
    scopes = _brace_scopes(masked)
    dollars: dict[str, list[tuple[int, int, bool]]] = {}
    values: dict[str, list[tuple[int, int, str]]] = {}
    full = (0, len(text))
    if "$" in masked:
        for match in IMPORT_FROM.finditer(masked):
            is_ui = bool(UI_DOLLAR_MODULES.match(_read_quoted(text, match.end() - 1)))
            for name in _import_names(match[1]):
                if name in ("$", "$$"):
                    dollars.setdefault(name, []).append((*full, is_ui))
        for match in FUNC_DOLLAR.finditer(masked):
            if not DECLARE_BEFORE.search(
                masked, max(0, match.start() - 24), match.start()
            ):
                dollars.setdefault(match[1], []).append(
                    (*_enclosing_scope(scopes, match.start()), False)
                )
        _add_dollar_param_bindings(masked, dollars)
    for decl_start, names, destructured, type_annot, rhs_start in _iter_js_var_decls(
        masked
    ):
        span = _enclosing_scope(scopes, decl_start)
        for name in names:
            if name in ("$", "$$"):
                dollars.setdefault(name, []).append(
                    (*span, _is_ui_dollar_rhs(text, comment_blanked, rhs_start))
                )
            else:
                kind = _classify_contains_rhs(
                    comment_blanked,
                    name,
                    type_annot,
                    -1 if destructured else rhs_start,
                )
                values.setdefault(name, []).append((*span, kind))
    return JsContext(text, masked, comment_blanked, dollars, values)


def _lookup_binding[T](
    bindings: dict[str, list[tuple[int, int, T]]], name: str, at: int
) -> T | None:
    hits = [b for b in bindings.get(name, ()) if b[0] <= at < b[1]]
    return min(hits, key=lambda b: (b[1] - b[0], -b[0]))[2] if hits else None


def _matching_open(masked: str, close_pos: int) -> int:
    closer = masked[close_pos]
    opener = {")": "(", ">": "<"}.get(closer, "")
    depth = 0
    for pos in range(close_pos, -1, -1):
        depth += (masked[pos] == closer) - (masked[pos] == opener)
        if depth == 0:
            return pos
    return -1


def _ident_before(masked: str, end: int) -> tuple[str, int]:
    pos = _skip_ws(masked, end - 1, -1)
    if pos >= 0 and masked[pos] == ">":
        open_angle = _matching_open(masked, pos)
        if open_angle >= 0:
            pos = _skip_ws(masked, open_angle - 1, -1)
    end = start = pos + 1
    while start > 0 and (masked[start - 1].isalnum() or masked[start - 1] in "_$"):
        start -= 1
    return masked[start:end], start


def _chain_root_ui(
    masked: str, dot_pos: int, dollars: dict[str, list[tuple[int, int, bool]]]
) -> bool:
    cursor = _skip_ws(masked, dot_pos - 1, -1)
    while cursor >= 0 and masked[cursor] == ")":
        open_paren = _matching_open(masked, cursor)
        if open_paren < 0:
            return True
        callee, start = _ident_before(masked, open_paren)
        before = _skip_ws(masked, start - 1, -1)
        if before >= 0 and masked[before] == ".":
            cursor = _skip_ws(masked, before - 1, -1)
            if cursor >= 0 and masked[cursor] == ")":
                continue
            callee, start = _ident_before(masked, cursor + 1)
        return (
            callee not in ("$", "$$")
            or _lookup_binding(dollars, callee, start) is not False
        )
    return True


def _contains_strings(
    args: list[CallArg], context: JsContext
) -> list[tuple[int, str, bool, str]]:
    if len(args) < 2 or not args[0].string:
        return []
    second = args[1]
    if len(args) >= 3 or second.string is not None:
        return [(*args[0].string, "default")]
    raw = context.comment_blanked[second.start : second.end].strip()
    if (
        not raw
        or raw in ("null", "undefined")
        or raw.lstrip("(").startswith("{")
        or raw.startswith("Object.assign(")
    ):
        return []
    if IDENT_AT.fullmatch(raw):
        bound = _lookup_binding(context.values, raw, second.start)
        if bound == "options" or (bound is None and OPTIONS_NAME.search(raw)):
            return []
    return [(*args[0].string, "default")]


def _selected_strings(
    call_name: str, args: list[CallArg], context: JsContext | None = None
) -> list[tuple[int, str, bool, str]]:
    if not args:
        return []
    if call_name == "contains" and context is not None:
        return _contains_strings(args, context)
    if call_name in FIRST_ARG_CALLS:
        return _first_arg_strings(call_name, args)
    if call_name in FIND_ELEMENT_CALLS:
        return _find_element_strings(args)
    mode = {"className": "class", "xpath": "xpath"}.get(call_name, "default")
    return [
        (*arg.string, mode)
        for arg in args
        if arg.string and (not arg.keyword or arg.keyword in SELECTOR_KEYWORDS)
    ]


def _selector_segments(cleaned: str) -> list[tuple[int, str]]:
    pos = 0
    out: list[tuple[int, str]] = []
    for part in cleaned.split(">>"):
        out.append((pos, part))
        pos += len(part) + 2
    return out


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
        checks: list[tuple[re.Pattern[str], str | None]] = [(NTH_SELECTOR, None)]
        if mode == "xpath" or XPATH_HEAD.match(segment):
            checks.append((NUMERIC_PREDICATE, "indexed XPath"))
        for pattern, label in checks:
            for match in pattern.finditer(segment):
                src_start = _source_offset(offset, offsets, seg_start + match.start())
                src_end = (
                    _source_offset(
                        offset,
                        offsets,
                        max(seg_start + match.start(), seg_start + match.end() - 1),
                    )
                    + 1
                )
                found.extend(
                    (at, label or match[1])
                    for at in _line_offsets_in(source_text, src_start, src_end)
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
    kind: str, call: re.Match[str], is_ui: bool, context: JsContext
) -> str | None:
    if call["by"] or call["doc"]:
        return call["by_method"] or call["doc_method"]
    if kind != "javascript":
        method = call["method"]
        return (
            method
            if method and method not in ("$", "$$") and method not in UI_ONLY_CALLS
            else None
        )
    if call["cy"] or call["dmethod"]:
        return call["cy_method"] or call["dmethod"]
    if call["cmethod"]:
        return (
            call["cmethod"]
            if _chain_root_ui(context.masked, call.start(), context.dollars)
            else None
        )
    if call["bare"]:
        return (
            call["bare"]
            if _lookup_binding(context.dollars, call["bare"], call.start()) is not False
            else None
        )
    method = call["method"]
    return (
        None
        if (method in ("$", "$$") or method in UI_ONLY_CALLS) and not is_ui
        else method
    )


def _slash_click_hits(
    kind: str,
    suffix: str,
    context: JsContext,
    spans: list[tuple[int, int, bool]],
) -> list[tuple[int, str]]:
    pattern, label = (
        (TAP_AT_OFFSET, "tapAt(Offset)")
        if kind == "dart"
        else (MOUSE_CLICK, "mouse.click")
    )
    hits: list[tuple[int, str]] = []
    for match in pattern.finditer(context.text):
        if covered(spans, match.start(), False) or covered(
            spans, match.end() - 1, False
        ):
            continue
        args = _slash_call_args(suffix, context.text, context.masked, match.end() - 1)
        for arg in args[:2] if len(args) >= 2 else ():
            hits.extend(
                (at, label)
                for at in _line_offsets_in(context.comment_blanked, arg.start, arg.end)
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
        comment_blanked = blank_spans(
            text, ((start, close) for start, close, is_comment in spans if is_comment)
        )
        context = (
            _js_context(text, masked, comment_blanked)
            if kind == "javascript" and has_selector
            else JsContext(text, masked, comment_blanked, {}, {})
        )
        suffix = PurePosixPath(name).suffix
        hits = _slash_click_hits(kind, suffix, context, spans) if has_click else []
        if has_selector:
            for call in SELECTOR_CALL.finditer(text):
                if covered(spans, call.start(), False):
                    continue
                call_name = _slash_call_name(kind, call, is_ui, context)
                if call_name is None:
                    continue
                args = _slash_call_args(suffix, text, masked, call.end() - 1)
                for offset, literal, is_raw, mode in _selected_strings(
                    call_name, args, context
                ):
                    hits.extend(
                        _literal_selector_hits(
                            comment_blanked, literal, offset, is_raw, mode
                        )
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
