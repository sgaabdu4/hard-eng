"""Test-source inspection shared by plan_order_full and regression_red: grouped JS/Dart titles, loop-scoped template matching, and inline Rust/Python boundaries."""

from __future__ import annotations

import re
from collections.abc import Callable
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING

from py_test_boundaries import has_py_test, py_non_test_dump
from requirement_registry import RUST_TEST_ATTR

if TYPE_CHECKING:
    from plan_order import Branch

__all__ = ["has_py_test"]

RUST_CFG_TEST = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
RUST_OUTER_ATTR = re.compile(r"^\s*#\s*\[")
RUST_NOISE = re.compile(r'"(?:\\.|[^"\\])*"|//.*$')
INTERP_PART = re.compile(r"\$\{[^}\n]*\}")
JS_GROUPS = ("describe",)
DART_GROUPS = ("group",)
TEMPLATE_SUFFIXES = frozenset(
    {".dart", ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"}
)
REGEX_PREV_CHARS = frozenset("([=,;:!?&|+-*~%^<>{}\n")
REGEX_PREV_WORDS = frozenset(
    {"return", "case", "throw", "typeof", "void", "delete", "in", "of", "new"}
    | {"await", "yield", "else", "do"}
)
_MOD = r"(?:\.(?:only|skip|todo|each|concurrent|serial|failing|if|skipIf))*"
_ARG_MODS = (".each", ".if", ".skipIf")
_SKIP = (
    r"//[^\n]*|/\*[\s\S]*?\*/|\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`"
)
TITLE_TOKENS: dict[tuple[str, ...], re.Pattern[str]] = {
    JS_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(describe|test|it)({_MOD})\b"
    ),
    DART_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(group|test|testWidgets)({_MOD})\b"
    ),
}
FOR_LOOP_EXPR = re.compile(
    r"\bfor\s*\(\s*(?:(?:const|let|var|final)\s+)?([^()]*?)\s+\b(?:of|in)\s+([^);]+)\)"
)
FOREACH_EXPR = re.compile(
    r"(\[[^\]]*\]|[A-Za-z_$][\w$.]*)\s*\.\s*forEach\s*\(\s*(?:async\s+)?(?:\(([^)]*)\)|([A-Za-z_$][\w$]*))"
)
DESTRUCT_OBJ = re.compile(r"\{([^}]+)\}")
DESTRUCT_ARR = re.compile(r"\[([^\]]+)\]")
IDENT_RE = re.compile(r"^[A-Za-z_$][\w$]*$")
ASI_CONT = ("=", ",", "+", "?", ":", "(", "[", "{", "&&", "||", "??")


def _scan_regex_end(text: str, start: int) -> int | None:
    i, n, in_class = start + 1, len(text), False
    while i < n:
        ch = text[i]
        if ch == "\n":
            return None
        if ch == "\\":
            i += 2
            continue
        if ch == "[":
            in_class = True
        elif ch == "]":
            in_class = False
        elif ch == "/" and not in_class:
            return i + 1
        i += 1
    return None


def _scan_quoted_end(text: str, start: int, quote: str) -> int:
    i, n = start + 1, len(text)
    while i < n:
        ch = text[i]
        if ch == "\\":
            i += 2
            continue
        if ch == quote:
            return i + 1
        i += 1
    return n


def _regex_allowed(text: str, pos: int) -> bool:
    j = pos - 1
    while j >= 0 and text[j] in " \t\r":
        j -= 1
    if j < 0 or text[j] in REGEX_PREV_CHARS:
        return True
    if text[j].isalnum() or text[j] in "_$":
        start = j
        while start > 0 and (text[start - 1].isalnum() or text[start - 1] in "_$"):
            start -= 1
        return text[start : j + 1] in REGEX_PREV_WORDS
    return False


def _mask_js_regex(text: str) -> str:
    """Replace JS/TS regex literals with spaces so braces inside `/\\}/` do not skew group depth."""
    if "/" not in text:
        return text
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        ch = text[i]
        if ch in "\"'`":
            end = _scan_quoted_end(text, i, ch)
            out.append(text[i:end])
            i = end
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i)
            end = n if end < 0 else end
            out.append(text[i:end])
            i = end
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            end = n if end < 0 else end + 2
            out.append(text[i:end])
            i = end
        elif ch == "/" and _regex_allowed(text, i):
            end = _scan_regex_end(text, i)
            if end is not None:
                out.append(" " * (end - i))
                i = end
            else:
                out.append(ch)
                i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def _skip_ws(text: str, pos: int) -> int:
    n = len(text)
    while pos < n and text[pos] in " \t\r\n":
        pos += 1
    return pos


def _skip_call_arg(text: str, pos: int) -> int | None:
    i, n = _skip_ws(text, pos), len(text)
    if i >= n:
        return None
    if text[i] == "`":
        return _scan_quoted_end(text, i, "`")
    if text[i] != "(":
        return None
    depth = 0
    while i < n:
        ch = text[i]
        if ch in "\"'`":
            i = _scan_quoted_end(text, i, ch)
            continue
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return None


def _read_call_title(text: str, pos: int) -> tuple[str, bool, int, int] | None:
    i, n = _skip_ws(text, pos), len(text)
    if i >= n or text[i] != "(":
        return None
    i = _skip_ws(text, i + 1)
    if i >= n or text[i] not in "\"'`":
        return None
    quote = text[i]
    end = _scan_quoted_end(text, i, quote)
    if end <= i + 2 or text[end - 1] != quote or "\n" in text[i + 1 : end - 1]:
        return None
    return text[i + 1 : end - 1], quote == "`", i, end


def _extract_declarations(
    text: str, group_calls: tuple[str, ...]
) -> list[tuple[tuple[str, ...], str, bool, tuple[int, int], str | None]]:
    scanned = text if group_calls == DART_GROUPS else _mask_js_regex(text)
    stack: list[tuple[int, str]] = []
    found: list[tuple[tuple[str, ...], str, bool, tuple[int, int], str | None]] = []
    depth = 0
    for match in TITLE_TOKENS[group_calls].finditer(scanned):
        brace, call, mods = match.group(1), match.group(2), match.group(3) or ""
        if brace == "{":
            depth += 1
            continue
        if brace == "}":
            depth = max(0, depth - 1)
            while stack and depth <= stack[-1][0]:
                stack.pop()
            continue
        if not call:
            continue
        table_arg: str | None = None
        parsed = _read_call_title(scanned, match.end())
        if (
            parsed is None
            and any(m in mods for m in _ARG_MODS)
            and (after := _skip_call_arg(scanned, match.end())) is not None
        ):
            table_arg = text[match.end() : after] if ".each" in mods else None
            parsed = _read_call_title(scanned, after)
        if parsed is None:
            continue
        title, is_backtick, t_start, t_end = parsed
        if call in group_calls:
            stack.append((depth, title))
        else:
            found.append(
                (
                    tuple(t for _, t in stack),
                    title,
                    is_backtick,
                    (t_start, t_end),
                    table_arg,
                )
            )
    return found


def _parts_match(parts: list[str], target: str) -> list[str] | None:
    if not target.startswith(parts[0]) or not target.endswith(parts[-1]):
        return None
    pos = len(parts[0])
    limit = len(target) - len(parts[-1])
    if pos > limit:
        return None
    caps: list[str] = []
    for middle in parts[1:-1]:
        found = target.find(middle, pos, limit)
        if found < 0:
            return None
        caps.append(target[pos:found])
        pos = found + len(middle)
    caps.append(target[pos:limit])
    return caps


def _resolve_var_init(prefix: str, var_name: str) -> str | None:
    pat = re.compile(
        rf"\b(?:const|let|var|final)\s+{re.escape(var_name)}\b[^=;\n]*=\s*"
    )
    matches = list(pat.finditer(prefix))
    if not matches:
        return None
    start = matches[-1].end()
    i, n, depth = start, len(prefix), 0
    while i < n:
        ch = prefix[i]
        if ch in "\"'`":
            i = _scan_quoted_end(prefix, i, ch)
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth = max(0, depth - 1)
        elif ch == ";" and depth == 0:
            return prefix[start:i]
        elif ch == "\n" and depth == 0:
            so_far = prefix[start:i].rstrip()
            if so_far and not so_far.endswith(ASI_CONT):
                return prefix[start:i]
        i += 1
    return prefix[start:]


def _parse_destruct_map(binding: str) -> tuple[dict[str, str], dict[str, int]]:
    obj_map: dict[str, str] = {}
    arr_map: dict[str, int] = {}
    if match := DESTRUCT_OBJ.search(binding):
        for raw in match.group(1).split(","):
            part = raw.strip().lstrip(".")
            if not part:
                continue
            if ":" in part:
                prop, local = part.split(":", 1)
                prop_name = prop.strip().strip("'\"")
                local_name = local.strip().split("=", 1)[0].strip()
            else:
                prop_name = local_name = part.split("=", 1)[0].strip()
            if IDENT_RE.match(local_name) and prop_name:
                obj_map[local_name] = prop_name
    elif amatch := DESTRUCT_ARR.search(binding):
        for idx, raw in enumerate(amatch.group(1).split(",")):
            local_name = raw.strip().lstrip(".").split("=", 1)[0].strip()
            if IDENT_RE.match(local_name):
                arr_map[local_name] = idx
    return obj_map, arr_map


def _enclosing_loop(
    prefix: str,
) -> tuple[str, dict[str, str], dict[str, int], str | None] | None:
    candidates: list[tuple[int, str, str]] = []
    for match in FOR_LOOP_EXPR.finditer(prefix):
        tail = prefix[match.end() :]
        balance = tail.count("{") - tail.count("}")
        if balance >= 0 and not (balance == 0 and "}" in tail):
            candidates.append((match.start(), match.group(2).strip(), match.group(1)))
    for match in FOREACH_EXPR.finditer(prefix):
        tail = prefix[match.end() :]
        balance = tail.count("{") - tail.count("}")
        if balance >= 0 and not (balance == 0 and "}" in tail):
            binding = match.group(2) or match.group(3) or ""
            candidates.append((match.start(), match.group(1).strip(), binding))
    if not candidates:
        return None
    _, expr, binding = max(candidates, key=lambda item: item[0])
    obj_map, arr_map = _parse_destruct_map(binding)
    b_clean = binding.strip()
    loop_var = b_clean if IDENT_RE.match(b_clean) else None
    return expr, obj_map, arr_map, loop_var


def _template_scope(
    text: str, span: tuple[int, int], table_arg: str | None
) -> tuple[str | None, dict[str, str], dict[str, int], str | None]:
    prefix = text[: span[0]]
    obj_map: dict[str, str] = {}
    arr_map: dict[str, int] = {}
    loop_var: str | None = None
    if table_arg:
        expr = table_arg.strip()
        after = text[span[1] : span[1] + 120]
        if cb := re.search(r",\s*(?:async\s+)?\(([^)]*)\)\s*=>", after):
            obj_map, arr_map = _parse_destruct_map(cb.group(1))
    else:
        loop = _enclosing_loop(prefix)
        if loop is None:
            return None, {}, {}, None
        expr, obj_map, arr_map, loop_var = loop
    inner = expr.strip("() ")
    if IDENT_RE.match(inner):
        return _resolve_var_init(prefix, inner), obj_map, arr_map, loop_var
    return expr, obj_map, arr_map, loop_var


INTERP_EXPR = re.compile(r"\$\{([^}]+)\}")
PROP_ACCESS = re.compile(
    r"""(?:\.([A-Za-z_$][\w$]*)|\[['"]([A-Za-z_$][\w$]*)['"]\])$"""
)


def _object_blocks(scope: str) -> list[str]:
    blocks: list[str] = []
    i, n = 0, len(scope)
    while i < n:
        ch = scope[i]
        if ch in "\"'`":
            i = _scan_quoted_end(scope, i, ch)
            continue
        if ch == "{":
            start, depth, i = i, 1, i + 1
            while i < n and depth > 0:
                c = scope[i]
                if c in "\"'`":
                    i = _scan_quoted_end(scope, i, c)
                    continue
                if c == "{":
                    depth += 1
                elif c == "}":
                    depth -= 1
                i += 1
            blocks.append(scope[start:i])
            continue
        i += 1
    return blocks


def _prop_cap_matches(text: str, prop: str, cap: str) -> bool:
    ep, ec = re.escape(prop), re.escape(cap)
    pat = (
        rf"""(?:["']{ep}["']|\b{ep})\s*:\s*(?:["'`]{ec}["'`]|(?<![\w$]){ec}(?![\w$]))"""
    )
    return bool(re.search(pat, text))


def _prop_pairs_present(scope: str, prop_pairs: list[tuple[str, str]]) -> bool:
    blocks = _object_blocks(scope)
    if blocks:
        return any(
            all(_prop_cap_matches(blk, prop, cap) for prop, cap in prop_pairs)
            for blk in blocks
        )
    return all(_prop_cap_matches(scope, prop, cap) for prop, cap in prop_pairs)


def _value_in_text(text: str, cap: str) -> bool:
    return bool(
        re.search(
            rf"""(?:["'`]{re.escape(cap)}["'`]|(?<![\w$]){re.escape(cap)}(?![\w$]))""",
            text,
        )
    )


def _scan_array_row(inner: str, start: int) -> tuple[list[str], int]:
    parts: list[str] = []
    i, n, depth, seg = start + 1, len(inner), 1, start + 1
    while i < n and depth > 0:
        c = inner[i]
        if c in "\"'`":
            i = _scan_quoted_end(inner, i, c)
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
            if depth == 0:
                parts.append(inner[seg:i])
                return parts, i + 1
        elif c == "," and depth == 1:
            parts.append(inner[seg:i])
            seg = i + 1
        i += 1
    return parts, i


def _array_rows(scope: str) -> list[list[str]]:
    inner = scope.strip()
    if inner.startswith("[") and inner.endswith("]"):
        inner = inner[1:-1]
    rows: list[list[str]] = []
    i, n = 0, len(inner)
    while i < n:
        ch = inner[i]
        if ch in "\"'`":
            i = _scan_quoted_end(inner, i, ch)
        elif ch == "[":
            row, i = _scan_array_row(inner, i)
            rows.append(row)
        else:
            i += 1
    return rows


def _arr_pairs_present(scope: str, arr_pairs: list[tuple[int, str]]) -> bool:
    rows = _array_rows(scope)
    return bool(rows) and any(
        all(idx < len(r) and _value_in_text(r[idx], cap) for idx, cap in arr_pairs)
        for r in rows
    )


def _standalone_cap_matches(prefix: str, expr: str, cap: str) -> bool:
    name = expr.strip()
    if m := PROP_ACCESS.search(name):
        base = name[: m.start()].strip()
        if not IDENT_RE.match(base):
            return False
        init = _resolve_var_init(prefix, base)
        return init is not None and _prop_cap_matches(
            init, m.group(1) or m.group(2), cap
        )
    if not IDENT_RE.match(name):
        return False
    init = _resolve_var_init(prefix, name)
    return init is not None and _value_in_text(init, cap)


def _classify_loop_cap(
    prefix: str,
    clean: str,
    cap: str,
    destr: dict[str, str],
    arr_destr: dict[str, int],
    loop_var: str | None,
) -> tuple[str, object] | None:
    if (m := PROP_ACCESS.search(clean)) is not None:
        base = clean[: m.start()].strip()
        if (
            loop_var is not None
            and base != loop_var
            and IDENT_RE.match(base)
            and _resolve_var_init(prefix, base) is not None
        ):
            return ("ok", None) if _standalone_cap_matches(prefix, clean, cap) else None
        return ("prop", (m.group(1) or m.group(2), cap))
    if clean in destr:
        return ("prop", (destr[clean], cap))
    if clean in arr_destr:
        return ("arr", (arr_destr[clean], cap))
    if (
        clean != loop_var
        and IDENT_RE.match(clean)
        and _resolve_var_init(prefix, clean) is not None
    ):
        return ("ok", None) if _standalone_cap_matches(prefix, clean, cap) else None
    return ("plain", cap)


def _caps_present(
    text: str,
    span: tuple[int, int],
    table_arg: str | None,
    exprs: list[str],
    caps: list[str],
) -> bool:
    prefix = text[: span[0]]
    scope, destr, arr_destr, loop_var = _template_scope(text, span, table_arg)
    if scope is None:
        return (
            False
            if table_arg
            else all(
                _standalone_cap_matches(prefix, e, c)
                for e, c in zip(exprs, caps, strict=False)
                if c
            )
        )
    prop_pairs: list[tuple[str, str]] = []
    arr_pairs: list[tuple[int, str]] = []
    plain_caps: list[str] = []
    for expr, cap in zip(exprs, caps, strict=False):
        if not cap:
            continue
        res = _classify_loop_cap(prefix, expr.strip(), cap, destr, arr_destr, loop_var)
        if res is None:
            return False
        kind, payload = res
        if kind == "prop" and isinstance(payload, tuple):
            prop_pairs.append(payload)
        elif kind == "arr" and isinstance(payload, tuple):
            arr_pairs.append(payload)
        elif kind == "plain" and isinstance(payload, str):
            plain_caps.append(payload)
    if prop_pairs and not _prop_pairs_present(scope, prop_pairs):
        return False
    if arr_pairs and not _arr_pairs_present(scope, arr_pairs):
        return False
    return all(_value_in_text(scope, cap) for cap in plain_caps)


def _title_matches(
    text: str,
    raw_title: str,
    span: tuple[int, int],
    table_arg: str | None,
    wanted: str,
    *,
    allow_template: bool,
    require_caps: bool = True,
) -> bool:
    if raw_title == wanted:
        return True
    if not allow_template or "${" not in raw_title:
        return False
    parts = INTERP_PART.split(raw_title)
    if len(parts) <= 1 or not "".join(parts).strip():
        return False
    caps = _parts_match(parts, wanted)
    if caps is None:
        return False
    if not require_caps:
        return True
    exprs = INTERP_EXPR.findall(raw_title)
    return _caps_present(text, span, table_arg, exprs, caps)


def match_test_title(
    text: str, name: str, *, is_dart: bool, require_caps: bool = True
) -> str | None:
    """Resolve `name` (exact literal, grouped `a > b`, or loop-scoped template) to the full runner title declared in `text`."""
    decls = _extract_declarations(text, DART_GROUPS if is_dart else JS_GROUPS)
    for groups, title, _, _, _ in decls:
        if title == name:
            return " ".join([*groups, name])
    if " > " in name or " › " in name:
        parts = tuple(p.strip() for p in name.replace(" › ", " > ").split(" > "))
        need_groups, leaf = parts[:-1], parts[-1]
        for groups, title, is_bt, span, table_arg in decls:
            if (
                len(groups) >= len(need_groups)
                and groups[-len(need_groups) :] == need_groups
                and _title_matches(
                    text,
                    title,
                    span,
                    table_arg,
                    leaf,
                    allow_template=is_dart or is_bt,
                    require_caps=require_caps,
                )
            ):
                return " ".join([*groups, leaf])
        return None
    for groups, title, is_bt, span, table_arg in decls:
        if _title_matches(
            text,
            title,
            span,
            table_arg,
            name,
            allow_template=is_dart or is_bt,
            require_caps=require_caps,
        ):
            return " ".join([*groups, name])
    return None


def _strip_rust_tests(source: str) -> str:
    kept: list[str] = []
    pending: list[str] = []
    in_test, saw_brace, depth = False, False, 0
    for line in source.splitlines():
        clean = RUST_NOISE.sub("", line)
        if not in_test:
            if RUST_CFG_TEST.search(clean) or RUST_TEST_ATTR.match(clean):
                pending.clear()
                in_test, saw_brace, depth = True, False, 0
            elif RUST_OUTER_ATTR.match(clean) or (
                pending and (not clean.strip() or clean.strip().startswith("///"))
            ):
                pending.append(line)
                continue
            else:
                kept.extend(pending)
                pending.clear()
                kept.append(line)
                continue
        if "{" in clean:
            saw_brace = True
        depth += clean.count("{") - clean.count("}")
        if (saw_brace and depth <= 0) or (
            not saw_brace and clean.rstrip().endswith(";")
        ):
            in_test = False
    kept.extend(pending)
    return "\n".join(kept).strip()


def same_non_test_code(path: str, before: str, after: str, names: set[str]) -> bool:
    """True when `before` and `after` hold identical non-test code in an inline-test file."""
    if path.endswith(".rs"):
        return _strip_rust_tests(before) == _strip_rust_tests(after)
    if not names:
        return False
    if path.endswith(".py"):
        left = py_non_test_dump(before, names)
        return left is not None and left == py_non_test_dump(after, names)
    return False


def _first_blob_match(
    branch: Branch,
    path: str,
    token: str | None,
    matches: Callable[[str], bool],
) -> int | None:
    import plan_order

    added_tok = plan_order._test_line(token) if token is not None else None
    for index, commit in enumerate(branch.commits):
        touch = commit.files.get(path)
        if touch is None:
            continue
        if added_tok is not None:
            if not added_tok(touch):
                continue
        elif not any(line[:1] == "+" for line in touch.patch):
            continue
        after = plan_order._held(branch.root, commit.sha, path) or ""
        if not matches(after):
            continue
        before = plan_order._held(branch.root, f"{commit.sha}^", path) or ""
        if not matches(before):
            return index
    return None


def first_test_commit(
    branch: Branch, path: str, name: str, raw_node: str = ""
) -> int | None:
    """First branch commit introducing `path::name` (full pytest nodes, exact JS/Dart titles, grouped chains, and loop-scoped templates)."""
    import plan_order

    if path.endswith(".py") and ("::" in raw_node or "[" in raw_node):
        return _first_blob_match(branch, path, None, lambda s: has_py_test(s, raw_node))
    suffix = PurePosixPath(path).suffix.lower()
    if suffix in TEMPLATE_SUFFIXES:
        is_dart = suffix == ".dart"
        found = _first_blob_match(
            branch,
            path,
            None,
            lambda s: match_test_title(s, name, is_dart=is_dart) is not None,
        )
        return (
            found
            if found is not None
            else plan_order.first(branch.commits, path, plan_order._test_line(name))
        )
    return plan_order.first(branch.commits, path, plan_order._test_line(name))


def test_only_commit(root: Path, sha: str, path: str, names: set[str]) -> bool:
    """True when `sha` changes only inline test code in `path` (Rust `#[cfg(test)]`/`#[test]` or Python named tests and fixtures)."""
    if not names and not path.endswith(".rs"):
        return False
    import plan_order

    before = plan_order._held(root, f"{sha}^", path) or ""
    after = plan_order._held(root, sha, path) or ""
    return same_non_test_code(path, before, after, names)
