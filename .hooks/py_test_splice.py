"""AST-based splicing of Python tests, class/module fixtures, helpers, test data, and imports (#1106)."""

from __future__ import annotations

import ast

from py_test_boundaries import (
    PY_MOD_SETUP_NAMES,
    _assign_target_names,
    _closure_prod_used,
    _fixture_meta,
    _func_param_names,
    _is_fixture_method,
    _is_module_fixture,
    _stmt_names,
    _strip_py_tests,
)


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
    needed = {n for node in test_nodes for n in _stmt_names(node)} - existing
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


def _transitive_prod_used(
    head_tree: ast.Module, test_names: set[str], candidate_funcs: set[str]
) -> set[str]:
    prod_body, _ = _strip_py_tests(head_tree.body, test_names)
    defs: list[tuple[ast.stmt, set[str]]] = []
    base_used: set[str] = set()
    for st in prod_body:
        if isinstance(st, (ast.Import, ast.ImportFrom)):
            continue
        if targets := _assign_target_names(st):
            defs.append((st, targets))
        elif (
            isinstance(st, (ast.FunctionDef, ast.AsyncFunctionDef))
            and st.name in candidate_funcs
        ):
            defs.append((st, {st.name}))
        else:
            base_used |= _stmt_names(st)
    return _closure_prod_used(defs, base_used)


def _module_helper_edits(
    pre_tree: ast.Module,
    head_tree: ast.Module,
    seed_nodes: list[ast.AST],
    head_lines: list[str],
    test_names: set[str],
) -> tuple[list[str], list[ast.AST], set[str]]:
    pre_funcs = {
        st.name
        for st in pre_tree.body
        if isinstance(st, (ast.FunctionDef, ast.AsyncFunctionDef))
    }
    head_new: dict[str, tuple[int, int, ast.FunctionDef | ast.AsyncFunctionDef]] = {}
    for st in head_tree.body:
        if (
            isinstance(st, (ast.FunctionDef, ast.AsyncFunctionDef))
            and st.end_lineno is not None
            and st.name not in pre_funcs
            and st.name not in test_names
            and not _is_module_fixture(st)
        ):
            start = min([st.lineno, *(d.lineno for d in st.decorator_list)])
            head_new[st.name] = (start, st.end_lineno, st)
    if not head_new:
        return [], [], set()
    prod_used = _transitive_prod_used(head_tree, test_names, set(head_new))
    chosen: dict[str, tuple[int, int, ast.FunctionDef | ast.AsyncFunctionDef]] = {}
    queue: list[ast.AST] = list(seed_nodes)
    while queue:
        for name in _stmt_names(queue.pop()):
            if name in head_new and name not in prod_used and name not in chosen:
                chosen[name] = head_new[name]
                queue.append(head_new[name][2])
    appends = [
        "\n" + "".join(head_lines[h_s - 1 : h_e])
        for h_s, h_e, _ in sorted(chosen.values(), key=lambda e: e[0])
    ]
    return appends, [e[2] for e in chosen.values()], set(chosen)


def _module_data_edits(
    pre_tree: ast.Module,
    head_tree: ast.Module,
    seed_nodes: list[ast.AST],
    head_lines: list[str],
    test_names: set[str],
    helper_names: set[str],
) -> tuple[list[tuple[int, int, list[str]]], list[str], list[ast.AST]]:
    head_assigns = _top_assign_map(head_tree)
    if not head_assigns:
        return [], [], []
    pre_assigns = _top_assign_map(pre_tree)
    prod_used = _transitive_prod_used(head_tree, test_names, helper_names)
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
    """Replace named tests in `pre_fix_source` with `head_source` bodies, class/module fixtures, helpers, test data, and missing imports."""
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
    help_appends, help_extra, help_names = _module_helper_edits(
        pre_tree, head_tree, [*seed, *fx_extra], head_lines, wanted
    )
    appends = [*fx_appends, *help_appends, *appends]
    data_edits, data_inserts, data_extra = _module_data_edits(
        pre_tree,
        head_tree,
        [*seed, *fx_extra, *help_extra],
        head_lines,
        wanted,
        help_names,
    )
    replacements.extend(data_edits)
    for start, end, snippet in sorted(
        replacements, key=lambda x: (x[0], x[1]), reverse=True
    ):
        pre_lines[start:end] = snippet
    imports = _missing_test_imports(
        pre_tree, head_tree, [*seed, *fx_extra, *help_extra, *data_extra]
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
