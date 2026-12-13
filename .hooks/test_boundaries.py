"""Test-source inspection shared by plan_order and regression_red: grouped JS/Dart titles, inline Rust/Python test boundaries, full pytest identities, and Python test splicing."""

from __future__ import annotations

import ast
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


def _test_leaf(name: str) -> str:
    return name.replace(" › ", " > ").rsplit(" > ", 1)[-1]


def _first_blob_match(
    branch: Branch,
    path: str,
    token: str,
    matches: Callable[[str], bool],
) -> int | None:
    import plan_order

    added_tok = plan_order._test_line(token)
    for index, commit in enumerate(branch.commits):
        touch = commit.files.get(path)
        if touch is None or not added_tok(touch):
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
    """First branch commit introducing `path::name` (handling full pytest node IDs and grouped JS/Dart titles)."""
    import plan_order

    if path.endswith(".py") and ("::" in raw_node or "[" in raw_node):
        token = (
            raw_node.split("[", 1)[1].rstrip("]")
            if "[" in raw_node
            else raw_node.rsplit("::", 1)[-1]
        )
        return _first_blob_match(
            branch, path, token, lambda s: has_py_test(s, raw_node)
        )
    if (
        exact := plan_order.first(branch.commits, path, plan_order._test_line(name))
    ) is not None:
        return exact
    if " > " not in name and " › " not in name:
        return None
    return _first_blob_match(
        branch, path, _test_leaf(name), lambda s: has_grouped_title(s, name)
    )


def test_only_commit(root: Path, sha: str, path: str, names: set[str]) -> bool:
    """True when `sha` changes only inline test code in `path` (Rust `#[cfg(test)]`/`#[test]` or Python named tests)."""
    if not names:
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
