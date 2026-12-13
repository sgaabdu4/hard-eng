"""Test-source inspection shared by plan_order and regression_red: grouped JS/Dart titles, inline Rust/Python test boundaries, and Python test splicing."""

import ast
import re

RUST_TEST_ATTR = re.compile(r"#\[\s*(?:cfg\s*\(\s*test\s*\)|test)\s*\]")
RUST_NOISE = re.compile(r'"(?:\\.|[^"\\])*"|//.*$')
JS_GROUPS = ("describe",)
DART_GROUPS = ("group",)
ALL_GROUPS = ("describe", "group")
TITLE_TOKENS: dict[tuple[str, ...], re.Pattern[str]] = {
    JS_GROUPS: re.compile(
        r"([{}])|(?<![\w.$])(describe|test|it)\s*\(\s*(?:\"([^\"\n]+)\"|'([^'\n]+)'|`([^`\n]+)`)"
    ),
    DART_GROUPS: re.compile(
        r"([{}])|(?<![\w.$])(group|test|testWidgets)\s*\(\s*(?:\"([^\"\n]+)\"|'([^'\n]+)'|`([^`\n]+)`)"
    ),
    ALL_GROUPS: re.compile(
        r"([{}])|(?<![\w.$])(describe|group|test|it|testWidgets)\s*\(\s*(?:\"([^\"\n]+)\"|'([^'\n]+)'|`([^`\n]+)`)"
    ),
}


def extract_test_titles(
    text: str, group_calls: tuple[str, ...] = ALL_GROUPS
) -> list[tuple[tuple[str, ...], str]]:
    """Return `(enclosing_groups, literal_title)` for each JS/Dart test declaration in `text`."""
    stack: list[tuple[int, str]] = []
    found: list[tuple[tuple[str, ...], str]] = []
    depth = 0
    for match in TITLE_TOKENS[group_calls].finditer(text):
        brace, call = match.group(1), match.group(2)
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


def _strip_rust_tests(source: str) -> str:
    kept: list[str] = []
    in_test, saw_brace, depth = False, False, 0
    for line in source.splitlines():
        clean = RUST_NOISE.sub("", line)
        if not in_test:
            if not RUST_TEST_ATTR.search(clean):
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


def _py_test_spans(
    tree: ast.Module, wanted: set[str]
) -> dict[tuple[str | None, str], tuple[int, int]]:
    spans: dict[tuple[str | None, str], tuple[int, int]] = {}
    for node in tree.body:
        if (
            isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
            and node.name in wanted
            and node.end_lineno is not None
        ):
            start = min([node.lineno, *(d.lineno for d in node.decorator_list)])
            spans[(None, node.name)] = (start, node.end_lineno)
        elif isinstance(node, ast.ClassDef):
            for item in node.body:
                if (
                    isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
                    and (item.name in wanted or f"{node.name}::{item.name}" in wanted)
                    and item.end_lineno is not None
                ):
                    start = min([item.lineno, *(d.lineno for d in item.decorator_list)])
                    spans[(node.name, item.name)] = (start, item.end_lineno)
    return spans


def splice_python_tests(
    pre_fix_source: str, head_source: str, nodes: set[str]
) -> str | None:
    """Replace named test functions/methods in `pre_fix_source` with their `head_source` bodies."""
    wanted = {n.split("[", 1)[0] for n in nodes}
    wanted |= {w.rsplit("::", 1)[-1] for w in wanted}
    try:
        pre_tree, head_tree = ast.parse(pre_fix_source), ast.parse(head_source)
    except SyntaxError:
        return None
    head_spans = _py_test_spans(head_tree, wanted)
    if not head_spans:
        return None
    pre_spans = _py_test_spans(pre_tree, wanted)
    pre_lines = pre_fix_source.splitlines(keepends=True)
    head_lines = head_source.splitlines(keepends=True)
    replacements: list[tuple[int, int, list[str]]] = []
    appends: list[str] = []
    for key, (h_start, h_end) in head_spans.items():
        snippet = head_lines[h_start - 1 : h_end]
        if key in pre_spans:
            p_start, p_end = pre_spans[key]
            replacements.append((p_start - 1, p_end, snippet))
        elif key[0] is None:
            appends.append("\n" + "".join(snippet))
    for start, end, snippet in sorted(replacements, reverse=True):
        pre_lines[start:end] = snippet
    return "".join(pre_lines) + "".join(appends)
