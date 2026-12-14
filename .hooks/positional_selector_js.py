"""Lazy JS/TS scope and binding resolver for positional selector checks."""

import re

from real_clock import CLOSERS, OPENERS, closing

type JsValue = str | dict[str, "JsValue"]
type JsDeclaration = tuple[str, int, str, bool, str, tuple[int, int]]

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
FOR_HEADER = re.compile(r"\bfor(?:\s+await)?\s*\(\s*$")
IF_HEADER = re.compile(r"if\s*\(")
ELSE_HEADER = re.compile(r"else\b\s*")
DECLARE_BEFORE = re.compile(r"\bdeclare\s+(?:async\s+)?$")
DECLARE_OR_AS_BEFORE = re.compile(r"(?:\bdeclare|\bas)\s+$")
ENUM_AFTER = re.compile(r"\s+enum\b")
IDENT_AT = re.compile(r"[A-Za-z_$][\w$]*")
MEMBER_EXPR = re.compile(r"[A-Za-z_$][\w$]*(?:\s*\.\s*[A-Za-z_$][\w$]*)*")
UI_DOLLAR_MODULES = re.compile(r"^(?:@wdio/|webdriverio(?:/|$))")
UI_DOLLAR_RECEIVERS = frozenset({"browser", "page", "frame", "driver"})
DOLLAR_MEMBER = re.compile(r"\.\s*\$\$?(?![\w$])")
WDIO_SESSION_FACTORIES = frozenset({"remote", "attach", "multiremote"})
WDIO_SESSION_RHS = re.compile(r"^(?:await\s+)?(remote|attach|multiremote)\s*\(")
REQUIRE_CALL = re.compile(r"^require\s*\(\s*['\"]")
CONTENT_TYPE = re.compile(
    r"(?:string|number|RegExp)(?:\s*\|\s*(?:string|number|RegExp))*"
)
CONT_BEFORE = frozenset("=,+?*:&|.-/>")
CONT_AFTER = frozenset(".,?:&|")


class JsBindings:
    """Lazy per-table JS/TS scope and binding cache for one test file."""

    def __init__(self, text: str, masked: str, comment_blanked: str) -> None:
        self.text = text
        self.masked = masked
        self.comment_blanked = comment_blanked
        self._scopes: list[tuple[int, int]] | None = None
        self._decls: list[JsDeclaration] | None = None
        self._dollars: dict[str, list[tuple[int, int, bool]]] | None = None
        self._values: dict[str, list[tuple[int, int, JsValue]]] | None = None

    def _get_scopes(self) -> list[tuple[int, int]]:
        if self._scopes is None:
            self._scopes = _brace_scopes(self.masked)
        return self._scopes

    def _get_decls(self) -> list[JsDeclaration]:
        if self._decls is None:
            self._decls = _iter_js_var_decls(self.masked)
        return self._decls

    def dollar_is_ui(self, name: str, at: int) -> bool:
        return _lookup_binding(self._dollar_table(), name, at) is not False

    def chain_root_is_ui(self, dot_pos: int) -> bool:
        return _chain_root_ui(self.masked, dot_pos, self._dollar_table())

    def resolves_to_content(self, expr: str, at: int) -> bool:
        return _resolve_expr(expr, at, self._value_table()) == "content"

    def _dollar_table(self) -> dict[str, list[tuple[int, int, bool]]]:
        if self._dollars is None:
            self._dollars = _collect_dollar_bindings(
                self.text,
                self.masked,
                self.comment_blanked,
                self._get_scopes(),
                self._get_decls(),
            )
        return self._dollars

    def _value_table(self) -> dict[str, list[tuple[int, int, JsValue]]]:
        if self._values is None:
            self._values = _collect_value_bindings(
                self.masked,
                self.comment_blanked,
                self._get_scopes(),
                self._get_decls(),
            )
        return self._values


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


def _loop_body_end(masked: str, body: int) -> int:
    if masked[body : body + 1] == "{":
        return closing(masked, body) + 1
    condition = IF_HEADER.match(masked, body)
    if condition is None:
        return _skip_rhs(masked, body)
    then_body = _skip_ws(masked, closing(masked, condition.end() - 1) + 1)
    end = _loop_body_end(masked, then_body)
    after = _skip_ws(masked, end + (masked[end : end + 1] == ";"))
    otherwise = ELSE_HEADER.match(masked, after)
    return _loop_body_end(masked, otherwise.end()) if otherwise else end


def _decl_scope(
    masked: str, scopes: list[tuple[int, int]], keyword: str, decl_start: int
) -> tuple[int, int]:
    if keyword != "var" and FOR_HEADER.search(
        masked, max(0, decl_start - 64), decl_start
    ):
        open_paren = masked.rfind("(", max(0, decl_start - 64), decl_start)
        body = _skip_ws(masked, closing(masked, open_paren) + 1)
        return open_paren, _loop_body_end(masked, body)
    return _enclosing_scope(scopes, decl_start)


def _iter_js_var_decls(masked: str) -> list[JsDeclaration]:
    decls: list[JsDeclaration] = []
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
                raw_pattern, pos = masked[pos : close + 1], close + 1
            elif ident := IDENT_AT.match(masked, pos):
                raw_pattern, pos = ident[0], ident.end()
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
            decls.append(
                (
                    match[0],
                    match.start(),
                    raw_pattern,
                    destructured,
                    type_annot,
                    (rhs_start, pos),
                )
            )
            if masked[pos : pos + 1] != ",":
                break
            pos += 1
    return decls


def _is_ui_dollar_rhs(
    text: str,
    comment_blanked: str,
    rhs_start: int,
    sessions: dict[str, list[tuple[int, int, bool]]],
) -> bool:
    if rhs_start < 0:
        return False
    head = comment_blanked[rhs_start : rhs_start + 120]
    if req := REQUIRE_CALL.match(head):
        return bool(
            UI_DOLLAR_MODULES.match(_read_quoted(text, rhs_start + req.end() - 1))
        )
    receiver = (
        head[5:].lstrip() if head.startswith("await") and head[5:6].isspace() else head
    )
    ident = IDENT_AT.match(receiver)
    if ident and (
        ident[0] in UI_DOLLAR_RECEIVERS
        or _lookup_binding(sessions, ident[0], rhs_start)
    ):
        after = receiver[ident.end() :].lstrip(" \t")
        return not after or after[0] in ";,\n)}]" or bool(DOLLAR_MEMBER.match(after))
    return False


def _destructure_pairs(pattern: str) -> list[tuple[str, str]]:
    pairs: list[tuple[str, str]] = []
    for raw in _split_top(pattern[1:-1]):
        item = _split_top(raw, "=")[0].strip()
        if not item or item.startswith("..."):
            continue
        parts = _split_top(item, ":")
        key = parts[0].strip()
        local = parts[-1].strip()
        if IDENT_AT.fullmatch(key) and IDENT_AT.fullmatch(local):
            pairs.append((key, local))
    return pairs


def _resolve_expr(
    expr: str, at: int, values: dict[str, list[tuple[int, int, JsValue]]]
) -> JsValue | None:
    parts = [part.strip() for part in expr.split(".")]
    val = _lookup_binding(values, parts[0], at)
    for part in parts[1:]:
        if not isinstance(val, dict):
            return None
        val = val.get(part)
    return val


def _find_top_colon(masked: str, start: int, end: int) -> int:
    depth = 0
    for idx in range(start, end):
        ch = masked[idx]
        depth += (ch in OPENERS) - (ch in CLOSERS)
        if ch == ":" and depth == 0:
            return idx
    return -1


def _parse_object_entry(
    masked: str,
    comment_blanked: str,
    span: tuple[int, int],
    values: dict[str, list[tuple[int, int, JsValue]]],
    props: dict[str, JsValue],
) -> None:
    es, pos = span
    if masked[es : es + 3] == "...":
        spread = masked[es + 3 : pos].strip()
        if MEMBER_EXPR.fullmatch(spread) and isinstance(
            base := _resolve_expr(spread, es, values), dict
        ):
            props.update(base)
        else:
            props.clear()
        return
    colon = _find_top_colon(masked, es, pos)
    if colon < 0:
        shorthand = masked[es:pos].strip()
        if IDENT_AT.fullmatch(shorthand):
            resolved = _lookup_binding(values, shorthand, es)
            props[shorthand] = "unknown" if resolved is None else resolved
        return
    raw_key = comment_blanked[es:colon].strip()
    key = (
        _read_quoted(comment_blanked, es)
        if raw_key[:1] in "'\""
        else raw_key
        if IDENT_AT.fullmatch(raw_key)
        else ""
    )
    if key:
        value = _eval_rhs_value(
            masked, comment_blanked, (_skip_ws(masked, colon + 1), pos), values
        )
        props[key] = "unknown" if value is None else value


def _parse_object_props(
    masked: str,
    comment_blanked: str,
    brace_pos: int,
    values: dict[str, list[tuple[int, int, JsValue]]],
) -> dict[str, JsValue]:
    close = closing(masked, brace_pos)
    props: dict[str, JsValue] = {}
    depth = 0
    entry_start = brace_pos + 1
    for pos in range(brace_pos + 1, close + 1):
        ch = masked[pos] if pos < close else ","
        if pos < close:
            depth += (ch in OPENERS) - (ch in CLOSERS)
        if depth == 0 and ch == ",":
            es = _skip_ws(masked, entry_start)
            entry_start = pos + 1
            if es < pos:
                _parse_object_entry(masked, comment_blanked, (es, pos), values, props)
    return props


def _eval_rhs_value(
    masked: str,
    comment_blanked: str,
    span: tuple[int, int],
    values: dict[str, list[tuple[int, int, JsValue]]],
) -> JsValue | None:
    rhs_start, rhs_end = span
    if rhs_start < 0:
        return None
    while masked[rhs_start : rhs_start + 1] == "(":
        rhs_start = _skip_ws(masked, rhs_start + 1)
    if masked[rhs_start : rhs_start + 1] == "{":
        return _parse_object_props(masked, comment_blanked, rhs_start, values)
    head = comment_blanked[rhs_start : rhs_start + 80].lstrip()
    if head.startswith("Object.assign("):
        return "options"
    if (
        head[:1] in ("'", '"', "`", "/")
        or head.lstrip("+-")[:1].isdigit()
        or head.startswith(("new RegExp", "String(", "Number(", "String.raw"))
    ):
        return "content"
    if m := MEMBER_EXPR.match(masked, rhs_start, rhs_end):
        after = _skip_ws(masked, m.end())
        tail = masked[after : min(after + 3, rhs_end)]
        if not tail or tail[0] in ",;)}\n]" or tail == "as ":
            return _resolve_expr(m[0], rhs_start, values)
    return None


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


def _add_dollar_import_and_func_bindings(
    text: str,
    masked: str,
    scopes: list[tuple[int, int]],
    dollars: dict[str, list[tuple[int, int, bool]]],
) -> set[str]:
    full = (0, len(text))
    factories: set[str] = set()
    for match in IMPORT_FROM.finditer(masked):
        module = _read_quoted(text, match.end() - 1)
        is_ui = bool(UI_DOLLAR_MODULES.match(module))
        names = _import_names(match[1])
        if module == "webdriverio":
            factories.update(WDIO_SESSION_FACTORIES.intersection(names))
        for name in names:
            if name in ("$", "$$"):
                dollars.setdefault(name, []).append((*full, is_ui))
    for match in FUNC_DOLLAR.finditer(masked):
        if not DECLARE_BEFORE.search(masked, max(0, match.start() - 24), match.start()):
            dollars.setdefault(match[1], []).append(
                (*_enclosing_scope(scopes, match.start()), False)
            )
    _add_dollar_param_bindings(masked, dollars)
    return factories


def _collect_dollar_bindings(
    text: str,
    masked: str,
    comment_blanked: str,
    scopes: list[tuple[int, int]],
    decls: list[JsDeclaration],
) -> dict[str, list[tuple[int, int, bool]]]:
    dollars: dict[str, list[tuple[int, int, bool]]] = {}
    sessions: dict[str, list[tuple[int, int, bool]]] = {}
    factories: set[str] = set()
    if "$" in masked:
        factories = _add_dollar_import_and_func_bindings(text, masked, scopes, dollars)
    for keyword, decl_start, raw_pattern, destructured, _, rhs in decls:
        rhs_start, _ = rhs
        span = _decl_scope(masked, scopes, keyword, decl_start)
        factory = (
            WDIO_SESSION_RHS.match(comment_blanked[rhs_start : rhs_start + 40])
            if rhs_start >= 0 and not destructured
            else None
        )
        browser_session = bool(
            factory
            and factory[1] in factories
            and _lookup_binding(sessions, factory[1], rhs_start) is None
        )
        names = _pattern_names(raw_pattern) if destructured else [raw_pattern]
        for name in names:
            sessions.setdefault(name, []).append((*span, browser_session))
            if name in ("$", "$$"):
                dollars.setdefault(name, []).append(
                    (
                        *span,
                        _is_ui_dollar_rhs(text, comment_blanked, rhs_start, sessions),
                    )
                )
    return dollars


def _collect_value_bindings(
    masked: str,
    comment_blanked: str,
    scopes: list[tuple[int, int]],
    decls: list[JsDeclaration],
) -> dict[str, list[tuple[int, int, JsValue]]]:
    values: dict[str, list[tuple[int, int, JsValue]]] = {}
    for keyword, decl_start, raw_pattern, destructured, type_annot, rhs in decls:
        span = _decl_scope(masked, scopes, keyword, decl_start)
        rhs_val = _eval_rhs_value(masked, comment_blanked, rhs, values)
        if destructured:
            if raw_pattern.startswith("{"):
                for key, local in _destructure_pairs(raw_pattern):
                    if isinstance(rhs_val, dict) and key in rhs_val:
                        resolved: JsValue = rhs_val[key]
                    elif type_annot and re.search(
                        rf"\b{re.escape(key)}\s*\??\s*:\s*(?:string|number|RegExp)\b",
                        type_annot,
                    ):
                        resolved = "content"
                    else:
                        resolved = "unknown"
                    values.setdefault(local, []).append((*span, resolved))
            else:
                for local in _pattern_names(raw_pattern):
                    values.setdefault(local, []).append((*span, "unknown"))
            continue
        if rhs_val is None and CONTENT_TYPE.fullmatch(type_annot):
            rhs_val = "content"
        values.setdefault(raw_pattern, []).append((*span, rhs_val or "unknown"))
    return values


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
