"""Python AST test inspection: pytest parametrization, inline non-test stripping, and test/fixture splicing (#1106)."""

from __future__ import annotations

import ast
import itertools
import math

PY_CLASS_SETUP_NAMES = frozenset(
    {"setup_method", "teardown_method", "setup_class", "teardown_class"}
    | {"setUp", "tearDown", "setUpClass", "tearDownClass"}
)
PY_MOD_SETUP_NAMES = frozenset(
    {"setup_module", "teardown_module", "setup_function", "teardown_function"}
)


def _find_py_func(
    tree: ast.Module, cls_name: str | None, func_name: str
) -> (
    tuple[
        list[ast.expr],
        list[ast.expr],
        list[ast.stmt],
        ast.FunctionDef | ast.AsyncFunctionDef,
    ]
    | None
):
    for node in tree.body:
        if (
            cls_name is None
            and isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
            and node.name == func_name
        ):
            return [], list(node.decorator_list), [], node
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
                        item,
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


def _fixture_meta(
    item: ast.FunctionDef | ast.AsyncFunctionDef,
) -> tuple[str, bool] | None:
    for dec in item.decorator_list:
        if (isinstance(dec, ast.Name) and dec.id == "fixture") or (
            isinstance(dec, ast.Attribute) and dec.attr == "fixture"
        ):
            return item.name, False
        if (call := _is_call_named(dec, "fixture")) is not None:
            name = item.name
            autouse = False
            for kw in call.keywords:
                if kw.arg == "name":
                    try:
                        val = ast.literal_eval(kw.value)
                    except (ValueError, TypeError):
                        val = None
                    if isinstance(val, str) and val:
                        name = val
                elif kw.arg == "autouse":
                    try:
                        autouse = bool(ast.literal_eval(kw.value))
                    except (ValueError, TypeError):
                        autouse = False
            return name, autouse
    return None


def _is_fixture_method(item: ast.FunctionDef | ast.AsyncFunctionDef) -> bool:
    return item.name in PY_CLASS_SETUP_NAMES or _fixture_meta(item) is not None


def _is_module_fixture(item: ast.FunctionDef | ast.AsyncFunctionDef) -> bool:
    return item.name in PY_MOD_SETUP_NAMES or _fixture_meta(item) is not None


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


def _unwrap_param(
    elt: ast.expr, argnames: list[str]
) -> tuple[str | None, list[ast.expr]]:
    if (param_call := _is_call_named(elt, "param")) is not None:
        cid: str | None = None
        for kw in param_call.keywords:
            if kw.arg == "id":
                try:
                    raw = ast.literal_eval(kw.value)
                except (ValueError, TypeError):
                    raw = None
                if isinstance(raw, str):
                    cid = raw
        return cid, list(param_call.args)
    vals = (
        list(elt.elts)
        if len(argnames) > 1 and isinstance(elt, (ast.Tuple, ast.List))
        else [elt]
    )
    return None, vals


def _entry_param_id(
    elt: ast.expr,
    argnames: list[str],
    idx: int,
    explicit_id: str | None,
    id_fn: str | None = None,
) -> str | None:
    param_id, vals = _unwrap_param(elt, argnames)
    if param_id is not None:
        return param_id
    if explicit_id is not None:
        return explicit_id
    if id_fn is not None:
        if len(vals) != len(argnames):
            return None
        parts: list[str] = []
        for v in vals:
            try:
                lit = ast.literal_eval(v)
            except (ValueError, TypeError):
                return None
            parts.append(str(lit) if id_fn == "str" else repr(lit))
        return "-".join(parts)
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
    if (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id == "range"
        and not node.keywords
        and 1 <= len(node.args) <= 3
    ):
        try:
            rargs = [int(ast.literal_eval(a)) for a in node.args]
            seq = range(*rargs)
        except (ValueError, TypeError):
            return None
        return [ast.Constant(v) for v in seq] if len(seq) <= 10_000 else None
    return None


def _parse_ids_kw(
    ids_node: ast.expr | None, bindings: dict[str, ast.expr]
) -> tuple[list[str | None] | None, str | None, bool]:
    if ids_node is None:
        return None, None, True
    if isinstance(ids_node, ast.Name):
        if ids_node.id in {"str", "repr"}:
            return None, ids_node.id, True
        if ids_node.id in bindings:
            ids_node = bindings[ids_node.id]
    try:
        raw_ids = ast.literal_eval(ids_node)
    except (ValueError, TypeError):
        return None, None, False
    if isinstance(raw_ids, (list, tuple)):
        return [None if x is None else str(x) for x in raw_ids], None, True
    return None, None, False


def _resolve_param_ids(
    elts: list[ast.expr],
    argnames: list[str],
    ids_expr: ast.expr | None,
    bindings: dict[str, ast.expr],
) -> list[str] | None:
    explicit, id_fn, ok = _parse_ids_kw(ids_expr, bindings)
    if not ok:
        return None
    out: list[str] = []
    for i, elt in enumerate(elts):
        item_id = _entry_param_id(
            elt,
            argnames,
            i,
            explicit[i] if explicit is not None and i < len(explicit) else None,
            id_fn,
        )
        if item_id is None:
            return None
        out.append(item_id)
    return out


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
    return _resolve_param_ids(elts, argnames, kw.get("ids"), bindings), True


def _fixture_param_ids(
    item: ast.FunctionDef | ast.AsyncFunctionDef, bindings: dict[str, ast.expr]
) -> tuple[list[str] | None, bool]:
    for dec in item.decorator_list:
        call = _is_call_named(dec, "fixture")
        if call is None:
            continue
        kw = {k.arg: k.value for k in call.keywords if k.arg}
        if "params" not in kw:
            return None, False
        elts = _resolve_ast_seq(kw["params"], bindings)
        if elts is None:
            return None, True
        return _resolve_param_ids(elts, [item.name], kw.get("ids"), bindings), True
    return None, False


def _collect_fixture_param_lists(
    tree: ast.Module,
    func_node: ast.FunctionDef | ast.AsyncFunctionDef,
    cls_body: list[ast.stmt],
    mod_bindings: dict[str, ast.expr],
    func_bindings: dict[str, ast.expr],
) -> tuple[list[list[str]], bool]:
    fx_map: dict[
        str, tuple[ast.FunctionDef | ast.AsyncFunctionDef, dict[str, ast.expr], bool]
    ] = {}
    for stmts, bind in ((tree.body, mod_bindings), (cls_body, func_bindings)):
        for st in stmts:
            if (
                isinstance(st, (ast.FunctionDef, ast.AsyncFunctionDef))
                and (meta := _fixture_meta(st)) is not None
            ):
                fx_map[meta[0]] = (st, bind, meta[1])
    seen: set[str] = {name for name, (_, _, auto) in fx_map.items() if auto}
    queue = list(_func_param_names(func_node)) + list(seen)
    lists: list[list[str]] = []
    has_dynamic = False
    visited: set[str] = set()
    while queue:
        name = queue.pop(0)
        if name in visited or name not in fx_map:
            continue
        visited.add(name)
        node, bind, _ = fx_map[name]
        ids, has_p = _fixture_param_ids(node, bind)
        if has_p:
            if ids is None:
                has_dynamic = True
            else:
                lists.append(ids)
        queue.extend(_func_param_names(node))
    return lists, has_dynamic


def _eval_py_parametrize(source: str, raw_node: str) -> tuple[bool, bool]:
    """Return `(matched, unresolvable_dynamic)` for a Python nodeid."""
    base_node, _, rest = raw_node.partition("[")
    param_id = rest.rstrip("]")
    cls_name, func_name = (
        tuple(base_node.split("::", 1)) if "::" in base_node else (None, base_node)
    )
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return False, False
    found = _find_py_func(tree, cls_name, func_name)
    if found is None:
        return False, False
    if not param_id:
        return True, False
    cls_decs, func_decs, cls_body, func_node = found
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
    fx_lists, fx_dyn = _collect_fixture_param_lists(
        tree, func_node, cls_body, mod_bindings, func_bindings
    )
    static_lists.extend(fx_lists)
    has_dynamic = has_dynamic or fx_dyn
    if has_dynamic or not static_lists:
        return False, True
    if math.prod(len(items) for items in static_lists) > 10_000:
        return False, True
    return (
        any("-".join(combo) == param_id for combo in itertools.product(*static_lists)),
        False,
    )


def has_py_test(source: str, raw_node: str) -> bool:
    """True when Python `source` statically declares the full pytest node (`Cls::func`, `func[param]`, or `Cls::func[param]`)."""
    return _eval_py_parametrize(source, raw_node)[0]


def py_case_unresolvable(source: str, raw_node: str) -> bool:
    """True when `raw_node` names a parametrized Python case whose decorators cannot be resolved statically."""
    return "[" in raw_node and _eval_py_parametrize(source, raw_node)[1]


def _assign_target_names(stmt: ast.stmt) -> set[str]:
    if isinstance(stmt, ast.Assign):
        return {t.id for t in stmt.targets if isinstance(t, ast.Name)}
    if isinstance(stmt, ast.AnnAssign) and isinstance(stmt.target, ast.Name):
        return {stmt.target.id}
    return set()


def _strip_py_tests(
    body: list[ast.stmt], names: set[str]
) -> tuple[list[ast.stmt], list[ast.AST]]:
    kept: list[ast.stmt] = []
    stripped: list[ast.AST] = []
    for node in body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and (
            node.name in names or _is_module_fixture(node)
        ):
            stripped.append(node)
            continue
        if isinstance(node, ast.ClassDef):
            methods: list[ast.stmt] = []
            for item in node.body:
                if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)) and (
                    item.name in names
                    or f"{node.name}::{item.name}" in names
                    or _is_fixture_method(item)
                ):
                    stripped.append(item)
                else:
                    methods.append(item)
            if not methods:
                stripped.append(node)
                continue
            node.body = methods
        kept.append(node)
    return kept, stripped


def _stmt_names(node: ast.AST) -> set[str]:
    return {sub.id for sub in ast.walk(node) if isinstance(sub, ast.Name)}


def _closure_prod_used(
    assigns: list[tuple[ast.stmt, set[str]]], prod_used: set[str]
) -> set[str]:
    changed = True
    while changed:
        changed = False
        for stmt, targets in assigns:
            if targets & prod_used:
                before = len(prod_used)
                prod_used |= _stmt_names(stmt)
                changed = changed or len(prod_used) > before
    return prod_used


def _drop_test_only_data(
    body: list[ast.stmt], stripped: list[ast.AST]
) -> list[ast.stmt]:
    test_used = {n for st in stripped for n in _stmt_names(st)}
    if not test_used:
        return body
    prod_used: set[str] = set()
    assigns: list[tuple[ast.stmt, set[str]]] = []
    for stmt in body:
        if isinstance(stmt, (ast.Import, ast.ImportFrom)):
            continue
        if targets := _assign_target_names(stmt):
            assigns.append((stmt, targets))
        else:
            prod_used |= _stmt_names(stmt)
    prod_used = _closure_prod_used(assigns, prod_used)
    dropped: set[int] = set()
    changed = True
    while changed:
        changed = False
        for stmt, targets in assigns:
            if (
                id(stmt) not in dropped
                and targets <= test_used
                and targets.isdisjoint(prod_used)
            ):
                dropped.add(id(stmt))
                test_used |= _stmt_names(stmt)
                changed = True
    return [stmt for stmt in body if id(stmt) not in dropped]


def py_non_test_dump(source: str, names: set[str]) -> str | None:
    """Normalized AST dump of `source` with named tests, fixtures, test-only data, and test-only imports removed."""
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return None
    body, stripped = _strip_py_tests(tree.body, names)
    body = _drop_test_only_data(body, stripped)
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


def _module_fixtures(
    tree: ast.Module,
) -> dict[str, tuple[int, int, ast.FunctionDef | ast.AsyncFunctionDef, bool]]:
    found: dict[str, tuple[int, int, ast.FunctionDef | ast.AsyncFunctionDef, bool]] = {}
    for stmt in tree.body:
        if not isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef)):
            continue
        if stmt.end_lineno is None:
            continue
        start = min([stmt.lineno, *(d.lineno for d in stmt.decorator_list)])
        if stmt.name in PY_MOD_SETUP_NAMES:
            found[stmt.name] = (start, stmt.end_lineno, stmt, True)
        elif (meta := _fixture_meta(stmt)) is not None:
            found[meta[0]] = (start, stmt.end_lineno, stmt, meta[1])
    return found


def _func_param_names(node: ast.AST) -> set[str]:
    if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        return set()
    args = node.args
    return {a.arg for a in (*args.posonlyargs, *args.args, *args.kwonlyargs)} - {
        "self",
        "cls",
    }


def _module_fixture_edits(
    pre_tree: ast.Module,
    head_tree: ast.Module,
    seed_nodes: list[ast.AST],
    head_lines: list[str],
) -> tuple[list[tuple[int, int, list[str]]], list[str], list[ast.AST]]:
    head_fx = _module_fixtures(head_tree)
    if not head_fx:
        return [], [], []
    pre_fx = _module_fixtures(pre_tree)
    chosen: dict[str, tuple[int, int, ast.FunctionDef | ast.AsyncFunctionDef, bool]] = {
        name: entry for name, entry in head_fx.items() if entry[3]
    }
    queue: list[ast.AST] = [*seed_nodes, *(e[2] for e in chosen.values())]
    while queue:
        for param in _func_param_names(queue.pop()):
            if param in head_fx and param not in chosen:
                chosen[param] = head_fx[param]
                queue.append(head_fx[param][2])
    edits: list[tuple[int, int, list[str]]] = []
    appends: list[str] = []
    extra: list[ast.AST] = []
    for name, (h_s, h_e, node, _) in sorted(chosen.items(), key=lambda kv: kv[1][0]):
        extra.append(node)
        snippet = head_lines[h_s - 1 : h_e]
        if name in pre_fx:
            ps, pe, _, _ = pre_fx[name]
            edits.append((ps - 1, pe, snippet))
        else:
            appends.append("\n" + "".join(snippet))
    return edits, appends, extra


def _top_assign_map(tree: ast.Module) -> dict[str, tuple[int, int, ast.stmt]]:
    return {
        name: (stmt.lineno, stmt.end_lineno, stmt)
        for stmt in tree.body
        if stmt.end_lineno is not None
        for name in _assign_target_names(stmt)
    }


def _collect_data_closure(
    seed_nodes: list[ast.AST],
    head_assigns: dict[str, tuple[int, int, ast.stmt]],
    prod_used: set[str],
) -> dict[int, tuple[int, int, ast.stmt]]:
    chosen: dict[int, tuple[int, int, ast.stmt]] = {}
    queue: list[ast.AST] = list(seed_nodes)
    while queue:
        for name in _stmt_names(queue.pop()):
            if name in head_assigns and name not in prod_used:
                entry = head_assigns[name]
                if id(entry[2]) not in chosen:
                    chosen[id(entry[2])] = entry
                    queue.append(entry[2])
    return chosen


def _module_data_edits(
    pre_tree: ast.Module,
    head_tree: ast.Module,
    seed_nodes: list[ast.AST],
    head_lines: list[str],
    test_names: set[str],
) -> tuple[list[tuple[int, int, list[str]]], list[str], list[ast.AST]]:
    head_assigns = _top_assign_map(head_tree)
    if not head_assigns:
        return [], [], []
    pre_assigns = _top_assign_map(pre_tree)
    prod_body, _ = _strip_py_tests(head_tree.body, test_names)
    prod_used = {
        n
        for stmt in prod_body
        if not isinstance(stmt, (ast.Import, ast.ImportFrom))
        and not _assign_target_names(stmt)
        for n in _stmt_names(stmt)
    }
    chosen = _collect_data_closure(seed_nodes, head_assigns, prod_used)
    edits: list[tuple[int, int, list[str]]] = []
    inserts: list[str] = []
    extra: list[ast.AST] = []
    for h_s, h_e, stmt in sorted(chosen.values(), key=lambda e: e[0]):
        extra.append(stmt)
        snippet = head_lines[h_s - 1 : h_e]
        matched = next(
            (pre_assigns[n] for n in _assign_target_names(stmt) if n in pre_assigns),
            None,
        )
        if matched is not None:
            edits.append((matched[0] - 1, matched[1], snippet))
        else:
            inserts.extend(snippet)
    return edits, inserts, extra


def splice_python_tests(
    pre_fix_source: str, head_source: str, nodes: set[str]
) -> str | None:
    """Replace named tests in `pre_fix_source` with `head_source` bodies, class/module fixtures, test data, and missing imports."""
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
    seed = [*(e[2] for e in head_nodes.values()), *cls_extra, *new_extra]
    fx_edits, fx_appends, fx_extra = _module_fixture_edits(
        pre_tree, head_tree, seed, head_lines
    )
    replacements.extend(fx_edits)
    appends = [*fx_appends, *appends]
    data_edits, data_inserts, data_extra = _module_data_edits(
        pre_tree, head_tree, [*seed, *fx_extra], head_lines, wanted
    )
    replacements.extend(data_edits)
    for start, end, snippet in sorted(
        replacements, key=lambda x: (x[0], x[1]), reverse=True
    ):
        pre_lines[start:end] = snippet
    imports = _missing_test_imports(
        pre_tree, head_tree, [*seed, *fx_extra, *data_extra]
    )
    insert_at = max(
        (
            i + 1
            for i, ln in enumerate(pre_lines)
            if ln.startswith("from __future__ import ")
        ),
        default=0,
    )
    if data_inserts:
        after_imports = max(
            (
                stmt.end_lineno
                for stmt in pre_tree.body
                if isinstance(stmt, (ast.Import, ast.ImportFrom))
                and stmt.end_lineno is not None
            ),
            default=insert_at,
        )
        at = min(after_imports, len(pre_lines))
        pre_lines[at:at] = ["\n", *data_inserts]
    if imports:
        pre_lines[insert_at:insert_at] = imports
    return "".join(pre_lines) + "".join(appends)
