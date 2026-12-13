"""Test-source inspection shared by plan_order and regression_red: grouped JS/Dart titles, inline Rust/Python test boundaries, full pytest identities, and Python test splicing."""

import ast
import re

from requirement_registry import RUST_TEST_ATTR

RUST_CFG_TEST = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
RUST_NOISE = re.compile(r'"(?:\\.|[^"\\])*"|//.*$')
JS_GROUPS = ("describe",)
DART_GROUPS = ("group",)
ALL_GROUPS = ("describe", "group")
_MOD = r"(?:\.(?:only|skip|todo|each|concurrent|serial|failing|if|skipIf))*"
_TITLE = r"(?:\"((?:\\.|[^\"\\\n])+)\"|'((?:\\.|[^'\\\n])+)'|`((?:\\.|[^`\\\n])+)`)"
_SKIP = (
    r"//[^\n]*|/\*[\s\S]*?\*/|\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`"
)
TITLE_TOKENS: dict[tuple[str, ...], re.Pattern[str]] = {
    JS_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(describe|test|it){_MOD}\s*\(\s*{_TITLE}"
    ),
    DART_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(group|test|testWidgets){_MOD}\s*\(\s*{_TITLE}"
    ),
    ALL_GROUPS: re.compile(
        rf"(?:{_SKIP})|([{{}}])|(?<![\w.$])(describe|group|test|it|testWidgets){_MOD}\s*\(\s*{_TITLE}"
    ),
}


def extract_test_titles(
    text: str, group_calls: tuple[str, ...] = ALL_GROUPS
) -> list[tuple[tuple[str, ...], str]]:
    """Return `(enclosing_groups, literal_title)` for each JS/Dart test declaration, ignoring comments and string braces."""
    stack: list[tuple[int, str]] = []
    found: list[tuple[tuple[str, ...], str]] = []
    depth = 0
    for match in TITLE_TOKENS[group_calls].finditer(text):
        brace, call = match.group(1), match.group(2)
        if not brace and not call:
            continue
        title = match.group(3) or match.group(4) or match.group(5) or ""
        if brace == "{":
            depth += 1
        elif brace == "}":
            depth = max(0, depth - 1)
            while stack and depth <= stack[-1][0]:
                stack.pop()
        elif call in group_calls:
            stack.append((depth, title))
        else:
            found.append((tuple(t for _, t in stack), title))
    return found


def has_grouped_title(text: str, name: str) -> bool:
    """True when `text` declares `name` literally or under its enclosing `group > title` chain."""
    titles = extract_test_titles(text)
    if any(title == name for _, title in titles):
        return True
    parts = tuple(p.strip() for p in name.replace(" › ", " > ").split(" > "))
    return any((*groups, title)[-len(parts) :] == parts for groups, title in titles)


def _find_py_func(
    tree: ast.Module, cls_name: str | None, func_name: str
) -> list[ast.expr] | None:
    for node in tree.body:
        if (
            cls_name is None
            and isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
            and node.name == func_name
        ):
            return list(node.decorator_list)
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
                    return [*node.decorator_list, *item.decorator_list]
    return None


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
    decorators = _find_py_func(tree, cls_name, func_name)
    if decorators is None:
        return False
    if not param_id:
        return True
    pattern = re.compile(rf"(?<!\w){re.escape(param_id)}(?!\w)")
    return any(
        pattern.search(seg)
        for dec in decorators
        if (seg := ast.get_source_segment(source, dec))
    )


def _strip_rust_tests(source: str) -> str:
    kept: list[str] = []
    in_test, saw_brace, depth = False, False, 0
    for line in source.splitlines():
        clean = RUST_NOISE.sub("", line)
        if not in_test:
            if not (RUST_CFG_TEST.search(clean) or RUST_TEST_ATTR.match(clean)):
                kept.append(line)
                continue
            in_test, saw_brace, depth = True, False, 0
        if "{" in clean:
            saw_brace = True
        depth += clean.count("{") - clean.count("}")
        if (saw_brace and depth <= 0) or (
            not saw_brace and clean.rstrip().endswith(";")
        ):
            in_test = False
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
    if not names:
        return False
    if path.endswith(".rs"):
        return _strip_rust_tests(before) == _strip_rust_tests(after)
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


def splice_python_tests(
    pre_fix_source: str, head_source: str, nodes: set[str]
) -> str | None:
    """Replace named tests in `pre_fix_source` with `head_source` bodies and carry their missing imports."""
    wanted = {n.split("[", 1)[0] for n in nodes}
    wanted |= {w.rsplit("::", 1)[-1] for w in wanted}
    try:
        pre_tree, head_tree = ast.parse(pre_fix_source), ast.parse(head_source)
    except SyntaxError:
        return None
    head_nodes = _py_test_nodes(head_tree, wanted)
    if not head_nodes:
        return None
    pre_nodes = _py_test_nodes(pre_tree, wanted)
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
    for start, end, snippet in sorted(replacements, reverse=True):
        pre_lines[start:end] = snippet
    imports = _missing_test_imports(
        pre_tree, head_tree, [entry[2] for entry in head_nodes.values()]
    )
    if imports:
        insert_at = 0
        for idx, line in enumerate(pre_lines):
            if line.startswith("from __future__ import "):
                insert_at = idx + 1
        pre_lines[insert_at:insert_at] = imports
    return "".join(pre_lines) + "".join(appends)
