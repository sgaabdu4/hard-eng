"""Test-source inspection shared by plan_order and regression_red: grouped JS/Dart titles, inline Rust/Python test boundaries, full pytest identities, and Python test splicing."""

from __future__ import annotations

import ast
import itertools
import math
import re
from collections.abc import Callable
from pathlib import Path, PurePosixPath
from typing import TYPE_CHECKING

from requirement_registry import RUST_TEST_ATTR

if TYPE_CHECKING:
    from plan_order import Branch, OrderedRows

PIN_ROW = "- [ ] Pin:"
PIN_FORM = (
    f"that starts `{PIN_ROW}` and names, each in backticks, the test as "
    "`<test path>::<test>` and each file that the refactor changes"
)

RUST_CFG_TEST = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
RUST_OUTER_ATTR = re.compile(r"^\s*#\s*\[")
RUST_NOISE = re.compile(r'"(?:\\.|[^"\\])*"|//.*$')
INTERP_PART = re.compile(r"\$\{[^}\n]*\}")
JS_GROUPS = ("describe",)
DART_GROUPS = ("group",)
TEMPLATE_SUFFIXES = frozenset(
    {".dart", ".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"}
)
PY_CLASS_SETUP_NAMES = frozenset(
    {"setup_method", "teardown_method", "setup_class", "teardown_class"}
    | {"setUp", "tearDown", "setUpClass", "tearDownClass"}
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
) -> list[tuple[tuple[str, ...], str, bool, tuple[int, int]]]:
    scanned = text if group_calls == DART_GROUPS else _mask_js_regex(text)
    stack: list[tuple[int, str]] = []
    found: list[tuple[tuple[str, ...], str, bool, tuple[int, int]]] = []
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
        parsed = _read_call_title(scanned, match.end())
        if (
            parsed is None
            and any(m in mods for m in _ARG_MODS)
            and (after := _skip_call_arg(scanned, match.end())) is not None
        ):
            parsed = _read_call_title(scanned, after)
        if parsed is None:
            continue
        title, is_backtick, t_start, t_end = parsed
        if call in group_calls:
            stack.append((depth, title))
        else:
            found.append(
                (tuple(t for _, t in stack), title, is_backtick, (t_start, t_end))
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


def _caps_present(text: str, span: tuple[int, int], caps: list[str]) -> bool:
    outside = text[: span[0]] + " " + text[span[1] :]
    for cap in caps:
        if not cap:
            continue
        esc = re.escape(cap)
        if not re.search(rf"""(?:["'`]{esc}["'`]|(?<![\w$]){esc}(?![\w$]))""", outside):
            return False
    return True


def _title_matches(
    text: str,
    raw_title: str,
    span: tuple[int, int],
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
    return caps is not None and (not require_caps or _caps_present(text, span, caps))


def match_test_title(
    text: str, name: str, *, is_dart: bool, require_caps: bool = True
) -> str | None:
    """Resolve `name` (exact literal, grouped `a > b`, or interpolated template) to the full runner title declared in `text`."""
    decls = _extract_declarations(text, DART_GROUPS if is_dart else JS_GROUPS)
    for groups, title, _, _ in decls:
        if title == name:
            return " ".join([*groups, name])
    if " > " in name or " › " in name:
        parts = tuple(p.strip() for p in name.replace(" › ", " > ").split(" > "))
        need_groups, leaf = parts[:-1], parts[-1]
        for groups, title, is_bt, span in decls:
            if (
                len(groups) >= len(need_groups)
                and groups[-len(need_groups) :] == need_groups
                and _title_matches(
                    text,
                    title,
                    span,
                    leaf,
                    allow_template=is_dart or is_bt,
                    require_caps=require_caps,
                )
            ):
                return " ".join([*groups, leaf])
        return None
    for groups, title, is_bt, span in decls:
        if _title_matches(
            text,
            title,
            span,
            name,
            allow_template=is_dart or is_bt,
            require_caps=require_caps,
        ):
            return " ".join([*groups, name])
    return None


def _find_py_func(
    tree: ast.Module, cls_name: str | None, func_name: str
) -> tuple[list[ast.expr], list[ast.expr], list[ast.stmt]] | None:
    for node in tree.body:
        if (
            cls_name is None
            and isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
            and node.name == func_name
        ):
            return [], list(node.decorator_list), []
        if (
            cls_name is not None
            and isinstance(node, ast.ClassDef)
            and node.name == cls_name
        ):
            for item in node.body:
                if (
                    isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
                    and item.name == func_name
                ):
                    return (
                        list(node.decorator_list),
                        list(item.decorator_list),
                        node.body,
                    )
    return None


def _is_call_named(node: ast.expr, leaf: str) -> ast.Call | None:
    if not isinstance(node, ast.Call):
        return None
    func = node.func
    if (isinstance(func, ast.Name) and func.id == leaf) or (
        isinstance(func, ast.Attribute) and func.attr == leaf
    ):
        return node
    return None


def _parse_argnames(node: ast.expr) -> list[str] | None:
    try:
        val = ast.literal_eval(node)
    except (ValueError, TypeError):
        return None
    if isinstance(val, str):
        return [part.strip() for part in val.split(",") if part.strip()]
    if isinstance(val, (list, tuple)) and all(isinstance(x, str) for x in val):
        return [x.strip() for x in val if x.strip()]
    return None


def _format_param_atom(node: ast.expr, arg_name: str, idx: int) -> str:
    try:
        val = ast.literal_eval(node)
    except (ValueError, TypeError):
        return f"{arg_name}{idx}"
    if val is None or isinstance(val, (bool, int, float, str)):
        return str(val)
    if isinstance(val, bytes):
        return val.decode(errors="replace")
    return f"{arg_name}{idx}"


def _entry_param_id(
    elt: ast.expr, argnames: list[str], idx: int, explicit_id: str | None
) -> str:
    vals: list[ast.expr] | None = None
    if (param_call := _is_call_named(elt, "param")) is not None:
        for kw in param_call.keywords:
            if kw.arg == "id":
                try:
                    cid = ast.literal_eval(kw.value)
                except (ValueError, TypeError):
                    cid = None
                if isinstance(cid, str):
                    return cid
        vals = list(param_call.args)
    if explicit_id is not None:
        return explicit_id
    if vals is None:
        vals = (
            list(elt.elts)
            if len(argnames) > 1 and isinstance(elt, (ast.Tuple, ast.List))
            else [elt]
        )
    if len(vals) == len(argnames):
        return "-".join(
            _format_param_atom(v, argnames[j], idx) for j, v in enumerate(vals)
        )
    return f"{argnames[0]}{idx}"


def _stmts_bindings(stmts: list[ast.stmt]) -> dict[str, ast.expr]:
    bindings: dict[str, ast.expr] = {}
    for stmt in stmts:
        if isinstance(stmt, ast.Assign):
            for target in stmt.targets:
                if isinstance(target, ast.Name):
                    bindings[target.id] = stmt.value
        elif (
            isinstance(stmt, ast.AnnAssign)
            and isinstance(stmt.target, ast.Name)
            and stmt.value is not None
        ):
            bindings[stmt.target.id] = stmt.value
    return bindings


def _resolve_ast_seq(
    node: ast.expr,
    bindings: dict[str, ast.expr],
    seen: frozenset[str] = frozenset(),
) -> list[ast.expr] | None:
    if isinstance(node, (ast.List, ast.Tuple)):
        return list(node.elts)
    if isinstance(node, ast.Name) and node.id in bindings and node.id not in seen:
        return _resolve_ast_seq(bindings[node.id], bindings, seen | {node.id})
    if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
        left = _resolve_ast_seq(node.left, bindings, seen)
        right = _resolve_ast_seq(node.right, bindings, seen)
        return [*left, *right] if left is not None and right is not None else None
    return None


def _parametrize_ids(
    dec: ast.expr, bindings: dict[str, ast.expr]
) -> tuple[list[str] | None, bool]:
    call = _is_call_named(dec, "parametrize")
    if call is None:
        return None, False
    kw = {k.arg: k.value for k in call.keywords if k.arg is not None}
    names_node = call.args[0] if len(call.args) >= 1 else kw.get("argnames")
    vals_node = call.args[1] if len(call.args) >= 2 else kw.get("argvalues")
    if names_node is None or vals_node is None:
        return None, True
    if isinstance(names_node, ast.Name) and names_node.id in bindings:
        names_node = bindings[names_node.id]
    argnames = _parse_argnames(names_node)
    elts = _resolve_ast_seq(vals_node, bindings)
    if not argnames or elts is None:
        return None, True
    explicit: list[str | None] | None = None
    if (ids_node := kw.get("ids")) is not None:
        if isinstance(ids_node, ast.Name) and ids_node.id in bindings:
            ids_node = bindings[ids_node.id]
        try:
            raw_ids = ast.literal_eval(ids_node)
        except (ValueError, TypeError):
            return None, True
        if isinstance(raw_ids, (list, tuple)):
            explicit = [None if x is None else str(x) for x in raw_ids]
        else:
            return None, True
    return [
        _entry_param_id(
            elt,
            argnames,
            i,
            explicit[i] if explicit is not None and i < len(explicit) else None,
        )
        for i, elt in enumerate(elts)
    ], True


def has_py_test(source: str, raw_node: str) -> bool:
    """True when Python `source` declares the full pytest node (`Cls::func`, `func[param]`, or `Cls::func[param]`)."""
    base_node, _, rest = raw_node.partition("[")
    param_id = rest.rstrip("]")
    cls_name, func_name = (
        tuple(base_node.split("::", 1)) if "::" in base_node else (None, base_node)
    )
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return False
    found = _find_py_func(tree, cls_name, func_name)
    if found is None:
        return False
    if not param_id:
        return True
    cls_decs, func_decs, cls_body = found
    mod_bindings = _stmts_bindings(tree.body)
    func_bindings = {**mod_bindings, **_stmts_bindings(cls_body)}
    scoped = [
        *((dec, func_bindings) for dec in reversed(func_decs)),
        *((dec, mod_bindings) for dec in reversed(cls_decs)),
    ]
    static_lists: list[list[str]] = []
    has_dynamic = False
    for dec, bindings in scoped:
        ids, is_param = _parametrize_ids(dec, bindings)
        if not is_param:
            continue
        if ids is None:
            has_dynamic = True
        else:
            static_lists.append(ids)
    if (
        static_lists
        and not has_dynamic
        and math.prod(len(items) for items in static_lists) <= 10_000
    ):
        return any(
            "-".join(combo) == param_id for combo in itertools.product(*static_lists)
        )
    pattern = re.compile(rf"(?<!\w){re.escape(param_id)}(?!\w)")
    return any(
        pattern.search(seg)
        for dec, _ in scoped
        if (seg := ast.get_source_segment(source, dec))
    )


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


def _strip_py_tests(body: list[ast.stmt], names: set[str]) -> list[ast.stmt]:
    kept: list[ast.stmt] = []
    for node in body:
        if (
            isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
            and node.name in names
        ):
            continue
        if isinstance(node, ast.ClassDef):
            methods = [
                item
                for item in node.body
                if not (
                    isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
                    and (item.name in names or f"{node.name}::{item.name}" in names)
                )
            ]
            if not methods:
                continue
            node.body = methods
        kept.append(node)
    return kept


def _py_non_test_dump(source: str, names: set[str]) -> str | None:
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return None
    body = _strip_py_tests(tree.body, names)
    used = {
        sub.id
        for stmt in body
        if not isinstance(stmt, (ast.Import, ast.ImportFrom))
        for sub in ast.walk(stmt)
        if isinstance(sub, ast.Name)
    }
    filtered: list[ast.stmt] = []
    for stmt in body:
        if isinstance(stmt, (ast.Import, ast.ImportFrom)):
            aliases = [
                a for a in stmt.names if (a.asname or a.name.split(".", 1)[0]) in used
            ]
            if not aliases:
                continue
            stmt.names = aliases
        filtered.append(stmt)
    tree.body = filtered
    return ast.dump(tree)


def same_non_test_code(path: str, before: str, after: str, names: set[str]) -> bool:
    """True when `before` and `after` hold identical non-test code in an inline-test file."""
    if path.endswith(".rs"):
        return _strip_rust_tests(before) == _strip_rust_tests(after)
    if not names:
        return False
    if path.endswith(".py"):
        left = _py_non_test_dump(before, names)
        return left is not None and left == _py_non_test_dump(after, names)
    return False


def _py_test_nodes(
    tree: ast.Module, wanted: set[str]
) -> dict[tuple[str | None, str], tuple[int, int, ast.AST]]:
    spans: dict[tuple[str | None, str], tuple[int, int, ast.AST]] = {}
    for node in tree.body:
        if (
            isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
            and node.name in wanted
            and node.end_lineno is not None
        ):
            start = min([node.lineno, *(d.lineno for d in node.decorator_list)])
            spans[(None, node.name)] = (start, node.end_lineno, node)
        elif isinstance(node, ast.ClassDef):
            for item in node.body:
                if (
                    isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
                    and (item.name in wanted or f"{node.name}::{item.name}" in wanted)
                    and item.end_lineno is not None
                ):
                    start = min([item.lineno, *(d.lineno for d in item.decorator_list)])
                    spans[(node.name, item.name)] = (start, item.end_lineno, item)
    return spans


def _top_bound_names(tree: ast.Module) -> set[str]:
    bound: set[str] = set()
    for stmt in tree.body:
        if isinstance(stmt, (ast.Import, ast.ImportFrom)):
            bound.update(a.asname or a.name.split(".", 1)[0] for a in stmt.names)
        elif isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            bound.add(stmt.name)
        elif isinstance(stmt, ast.Assign):
            for target in stmt.targets:
                if isinstance(target, ast.Name):
                    bound.add(target.id)
        elif isinstance(stmt, ast.AnnAssign) and isinstance(stmt.target, ast.Name):
            bound.add(stmt.target.id)
    return bound


def _missing_test_imports(
    pre_tree: ast.Module, head_tree: ast.Module, test_nodes: list[ast.AST]
) -> list[str]:
    existing = _top_bound_names(pre_tree)
    needed = {
        sub.id
        for node in test_nodes
        for sub in ast.walk(node)
        if isinstance(sub, ast.Name)
    } - existing
    if not needed:
        return []
    added: list[str] = []
    for stmt in head_tree.body:
        if isinstance(stmt, ast.Import):
            aliases = [
                a for a in stmt.names if (a.asname or a.name.split(".", 1)[0]) in needed
            ]
            if aliases:
                added.append(ast.unparse(ast.Import(names=aliases)) + "\n")
        elif isinstance(stmt, ast.ImportFrom) and stmt.module != "__future__":
            aliases = [
                a for a in stmt.names if (a.asname or a.name.split(".", 1)[0]) in needed
            ]
            if aliases:
                node = ast.ImportFrom(
                    module=stmt.module, names=aliases, level=stmt.level
                )
                added.append(ast.unparse(node) + "\n")
    return added


def _py_classes(tree: ast.Module) -> dict[str, ast.ClassDef]:
    return {node.name: node for node in tree.body if isinstance(node, ast.ClassDef)}


def _class_dec_lines(
    cls_node: ast.ClassDef, lines: list[str]
) -> tuple[int, int, list[str]]:
    if not cls_node.decorator_list:
        return cls_node.lineno - 1, cls_node.lineno - 1, []
    start = min(d.lineno for d in cls_node.decorator_list) - 1
    end = cls_node.lineno - 1
    return start, end, lines[start:end]


def _is_fixture_method(item: ast.FunctionDef | ast.AsyncFunctionDef) -> bool:
    if item.name in PY_CLASS_SETUP_NAMES:
        return True
    return any(
        _is_call_named(dec, "fixture") is not None
        or (isinstance(dec, ast.Name) and dec.id == "fixture")
        or (isinstance(dec, ast.Attribute) and dec.attr == "fixture")
        for dec in item.decorator_list
    )


def _class_body_items(
    cls_node: ast.ClassDef,
) -> tuple[dict[str, tuple[int, int, ast.AST]], set[str]]:
    items: dict[str, tuple[int, int, ast.AST]] = {}
    attrs: set[str] = set()
    for stmt in cls_node.body:
        if stmt.end_lineno is None:
            continue
        if isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef)):
            start = min([stmt.lineno, *(d.lineno for d in stmt.decorator_list)])
            items[stmt.name] = (start, stmt.end_lineno, stmt)
        elif (
            isinstance(stmt, ast.Assign)
            and len(stmt.targets) == 1
            and isinstance(stmt.targets[0], ast.Name)
        ):
            items[stmt.targets[0].id] = (stmt.lineno, stmt.end_lineno, stmt)
            attrs.add(stmt.targets[0].id)
        elif isinstance(stmt, ast.AnnAssign) and isinstance(stmt.target, ast.Name):
            items[stmt.target.id] = (stmt.lineno, stmt.end_lineno, stmt)
            attrs.add(stmt.target.id)
    return items, attrs


def _class_needed_items(
    cls_node: ast.ClassDef, selected: dict[str, ast.AST]
) -> dict[str, tuple[int, int, ast.AST]]:
    all_items, attrs = _class_body_items(cls_node)
    chosen: dict[str, tuple[int, int, ast.AST]] = {
        name: entry
        for name, entry in all_items.items()
        if name not in selected
        and isinstance(entry[2], (ast.FunctionDef, ast.AsyncFunctionDef))
        and _is_fixture_method(entry[2])
    }
    owners = {"self", "cls", cls_node.name}
    queue: list[ast.AST] = [*selected.values(), *(e[2] for e in chosen.values())]
    while queue:
        for sub in ast.walk(queue.pop()):
            ref: str | None = None
            if (
                isinstance(sub, ast.Attribute)
                and isinstance(sub.value, ast.Name)
                and sub.value.id in owners
            ):
                ref = sub.attr
            elif isinstance(sub, ast.Name) and sub.id in attrs:
                ref = sub.id
            if ref and ref in all_items and ref not in chosen and ref not in selected:
                chosen[ref] = all_items[ref]
                queue.append(all_items[ref][2])
    return dict(sorted(chosen.items(), key=lambda kv: kv[1][0]))


def _class_body_insert_line(cls_node: ast.ClassDef) -> int:
    if not cls_node.body:
        return cls_node.lineno
    first = cls_node.body[0]
    decs = getattr(first, "decorator_list", [])
    return min([first.lineno, *(d.lineno for d in decs)]) - 1


def _append_new_classes(
    head_nodes: dict[tuple[str | None, str], tuple[int, int, ast.AST]],
    pre_classes: dict[str, ast.ClassDef],
    head_classes: dict[str, ast.ClassDef],
    head_lines: list[str],
) -> tuple[list[str], list[ast.AST]]:
    by_cls: dict[str, list[tuple[str, str, ast.AST]]] = {}
    extra_nodes: list[ast.AST] = []
    for (cls_name, fn_name), (h_start, h_end, ast_node) in head_nodes.items():
        if cls_name is not None and cls_name not in pre_classes:
            by_cls.setdefault(cls_name, []).append(
                (fn_name, "".join(head_lines[h_start - 1 : h_end]), ast_node)
            )
    chunks: list[str] = []
    for cls_name, entries in by_cls.items():
        cls_node = head_classes[cls_name]
        _, _, decs = _class_dec_lines(cls_node, head_lines)
        needed = _class_needed_items(cls_node, {n: a for n, _, a in entries})
        setup_text = "".join(
            "".join(head_lines[s - 1 : e]) for s, e, _ in needed.values()
        )
        extra_nodes.extend(node for _, _, node in needed.values())
        hdr_end = _class_body_insert_line(cls_node)
        header = "".join(decs) + "".join(head_lines[cls_node.lineno - 1 : hdr_end])
        chunks.append(
            "\n" + header + setup_text + "".join(src for _, src, _ in entries)
        )
    return chunks, extra_nodes


def _class_decorator_edits(
    head_nodes: dict[tuple[str | None, str], tuple[int, int, ast.AST]],
    pre_classes: dict[str, ast.ClassDef],
    head_classes: dict[str, ast.ClassDef],
    pre_lines: list[str],
    head_lines: list[str],
) -> tuple[list[tuple[int, int, list[str]]], list[ast.AST]]:
    edits: list[tuple[int, int, list[str]]] = []
    extra_nodes: list[ast.AST] = []
    for cls_name in dict.fromkeys(k[0] for k in head_nodes if k[0] in head_classes):
        if cls_name is None:
            continue
        head_cls = head_classes[cls_name]
        extra_nodes.extend(head_cls.decorator_list)
        if cls_name not in pre_classes:
            continue
        pre_cls = pre_classes[cls_name]
        p_start, p_end, _ = _class_dec_lines(pre_cls, pre_lines)
        _, _, h_decs = _class_dec_lines(head_cls, head_lines)
        edits.append((p_start, p_end, h_decs))
        pre_items, _ = _class_body_items(pre_cls)
        selected = {
            fn: node for (c, fn), (_, _, node) in head_nodes.items() if c == cls_name
        }
        inserts: list[str] = []
        for name, (h_s, h_e, node) in _class_needed_items(head_cls, selected).items():
            extra_nodes.append(node)
            snippet = head_lines[h_s - 1 : h_e]
            if name in pre_items:
                ps, pe, _ = pre_items[name]
                edits.append((ps - 1, pe, snippet))
            else:
                inserts.extend(snippet)
        if inserts:
            at = _class_body_insert_line(pre_cls)
            edits.append((at, at, inserts))
    return edits, extra_nodes


def splice_python_tests(
    pre_fix_source: str, head_source: str, nodes: set[str]
) -> str | None:
    """Replace named tests in `pre_fix_source` with `head_source` bodies, class decorators/setup, and missing imports."""
    wanted = {n.split("[", 1)[0] for n in nodes}
    try:
        pre_tree, head_tree = ast.parse(pre_fix_source), ast.parse(head_source)
    except SyntaxError:
        return None
    head_nodes = _py_test_nodes(head_tree, wanted)
    if not head_nodes:
        return None
    pre_nodes = _py_test_nodes(pre_tree, wanted)
    pre_classes, head_classes = _py_classes(pre_tree), _py_classes(head_tree)
    pre_lines = pre_fix_source.splitlines(keepends=True)
    head_lines = head_source.splitlines(keepends=True)
    replacements: list[tuple[int, int, list[str]]] = []
    appends: list[str] = []
    for key, (h_start, h_end, _ast_node) in head_nodes.items():
        snippet = head_lines[h_start - 1 : h_end]
        if key in pre_nodes:
            p_start, p_end, _ = pre_nodes[key]
            replacements.append((p_start - 1, p_end, snippet))
        elif key[0] is None:
            appends.append("\n" + "".join(snippet))
    cls_edits, cls_extra = _class_decorator_edits(
        head_nodes, pre_classes, head_classes, pre_lines, head_lines
    )
    replacements.extend(cls_edits)
    new_chunks, new_extra = _append_new_classes(
        head_nodes, pre_classes, head_classes, head_lines
    )
    appends.extend(new_chunks)
    for start, end, snippet in sorted(
        replacements, key=lambda x: (x[0], x[1]), reverse=True
    ):
        pre_lines[start:end] = snippet
    imports = _missing_test_imports(
        pre_tree,
        head_tree,
        [*(e[2] for e in head_nodes.values()), *cls_extra, *new_extra],
    )
    if imports:
        insert_at = max(
            (
                i + 1
                for i, ln in enumerate(pre_lines)
                if ln.startswith("from __future__ import ")
            ),
            default=0,
        )
        pre_lines[insert_at:insert_at] = imports
    return "".join(pre_lines) + "".join(appends)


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
    """First branch commit introducing `path::name` (full pytest nodes, exact JS/Dart titles, grouped chains, and templates)."""
    import plan_order

    if path.endswith(".py") and ("::" in raw_node or "[" in raw_node):
        token = None if "[" in raw_node else raw_node.rsplit("::", 1)[-1]
        return _first_blob_match(
            branch, path, token, lambda s: has_py_test(s, raw_node)
        )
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
    """True when `sha` changes only inline test code in `path` (Rust `#[cfg(test)]`/`#[test]` or Python named tests)."""
    if not names and not path.endswith(".rs"):
        return False
    import plan_order

    before = plan_order._held(root, f"{sha}^", path) or ""
    after = plan_order._held(root, sha, path) or ""
    return same_non_test_code(path, before, after, names)


def _is_repo_file(root: Path, changed: set[str], raw: str) -> str | None:
    if not raw or raw.startswith("/") or ".." in PurePosixPath(raw).parts:
        return None
    norm = PurePosixPath(raw).as_posix()
    return norm if (norm in changed or (root / norm).is_file()) else None


def pins(sections: dict[str, str], root: Path, changed: set[str]) -> OrderedRows | None:
    """Each `Pin:` row's test and refactored repository files; None when the plan has no `Pin:` row."""
    import plan_order

    rows, bad = plan_order.ordered_rows(
        sections, "Pin:", keep_file=lambda raw: _is_repo_file(root, changed, raw)
    )
    return (rows, bad) if rows or bad else None


def pin_first(branch: Branch, pin_rows: dict[str, OrderedRows]) -> list[str]:
    """A Pin row names a pin test that lands before the first commit changing any file the row names."""
    import plan_order

    problems: list[str] = []
    for plan, (rows, bad) in pin_rows.items():
        if bad:
            problems.append(f"{plan}: a Pin row needs an acceptance row {PIN_FORM}")
            continue
        problems += plan_order.row_order_problems(branch, plan, rows, "pin")[0]
    return problems
