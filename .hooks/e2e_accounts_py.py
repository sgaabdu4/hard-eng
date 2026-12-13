"""Python AST always-run teardown analysis for hosted E2E account-restoration checks."""

import ast
from dataclasses import dataclass
from pathlib import PurePosixPath

from e2e_ports import strip_comments

PY_METHOD_TEARDOWNS = frozenset({"tearDown", "teardown_method"})
PY_CLASS_TEARDOWNS = frozenset({"tearDownClass", "teardown_class"})
PY_MODULE_TEARDOWNS = frozenset({"teardown_module", "teardown_function"})
PY_TEARDOWN_NAMES = PY_METHOD_TEARDOWNS | PY_CLASS_TEARDOWNS | PY_MODULE_TEARDOWNS
PY_METHOD_SETUPS = frozenset({"setUp", "setup_method"})
PY_CLASS_SETUPS = frozenset({"setUpClass", "setup_class"})
PY_SETUP_NAMES = PY_METHOD_SETUPS | PY_CLASS_SETUPS
PY_CLEANUP_CALLS = frozenset({"addfinalizer", "addCleanup"})

Span = tuple[int, int]
HelperKey = tuple[str | None, str]


@dataclass(frozen=True)
class AlwaysPair:
    scope: Span
    restore_spans: tuple[Span, ...]
    restore_text: str


@dataclass(frozen=True)
class PyFixture:
    td_text: str
    uses: tuple[str, ...]
    autouse: bool
    td_spans: tuple[Span, ...]


def py_imports_playwright(text: str) -> bool:
    if "playwright" not in text:
        return False
    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return False
    return any(
        (
            isinstance(node, ast.Import)
            and any(
                a.name == "playwright" or a.name.startswith("playwright.")
                for a in node.names
            )
        )
        or (
            isinstance(node, ast.ImportFrom)
            and node.module is not None
            and (node.module == "playwright" or node.module.startswith("playwright."))
        )
        for node in ast.walk(tree)
    )


def _expr_span(node: ast.AST, offsets: object) -> Span:
    from clock_scope import Offsets

    assert isinstance(offsets, Offsets)
    lineno = getattr(node, "lineno", 1)
    col = getattr(node, "col_offset", 0)
    end_lineno = getattr(node, "end_lineno", lineno) or lineno
    end_col = getattr(node, "end_col_offset", col) or col
    return offsets.at(lineno, col), offsets.at(end_lineno, end_col)


def _stmt_has_yield(stmt: ast.stmt) -> bool:
    return any(isinstance(node, (ast.Yield, ast.YieldFrom)) for node in ast.walk(stmt))


def _fixture_teardown_spans(
    node: ast.FunctionDef | ast.AsyncFunctionDef, offsets: object
) -> list[Span]:
    from clock_scope import Offsets

    assert isinstance(offsets, Offsets)
    hit = next(
        ((idx, stmt) for idx, stmt in enumerate(node.body) if _stmt_has_yield(stmt)),
        None,
    )
    if hit is None:
        return []
    index, stmt = hit
    spans: list[Span] = []
    if isinstance(stmt, ast.Try) and stmt.finalbody:
        spans.append(
            (offsets.span(stmt.finalbody[0])[0], offsets.span(stmt.finalbody[-1])[1])
        )
    after = node.body[index + 1 :]
    if after:
        spans.append((offsets.span(after[0])[0], offsets.span(after[-1])[1]))
    return spans


def _call_target_name(node: ast.Call) -> str:
    if isinstance(node.func, ast.Attribute):
        return node.func.attr
    if isinstance(node.func, ast.Name):
        return node.func.id
    return ""


def _deferred_callback_evidence(
    cb: ast.expr,
    code: str,
    offsets: object,
    class_name: str | None,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> tuple[list[Span], str] | None:
    if isinstance(cb, ast.Call):
        if _call_target_name(cb) == "partial" and cb.args:
            return _deferred_callback_evidence(
                cb.args[0], code, offsets, class_name, helpers
            )
        return None
    if isinstance(cb, ast.Lambda):
        span = _expr_span(cb, offsets)
        return [span], code[span[0] : span[1]]
    if isinstance(cb, ast.Name):
        if (found := helpers.get((None, cb.id))) is not None:
            return [found[0]], found[1]
        return [], cb.id
    if isinstance(cb, ast.Attribute):
        if isinstance(cb.value, ast.Name) and cb.value.id in {"self", "cls"}:
            if class_name and (found := helpers.get((class_name, cb.attr))) is not None:
                return [found[0]], found[1]
            return [], cb.attr
        span = _expr_span(cb, offsets)
        return [], code[span[0] : span[1]]
    return None


def _cleanup_call_entry(
    sub: ast.Call,
    code: str,
    offsets: object,
    class_name: str | None,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> tuple[Span, tuple[Span, ...], str] | None:
    if not sub.args:
        return None
    evidence = _deferred_callback_evidence(
        sub.args[0], code, offsets, class_name, helpers
    )
    if evidence is None:
        return None
    extra_spans, cb_text = evidence
    call_span = _expr_span(sub, offsets)
    return call_span, (call_span, *extra_spans), cb_text


def _stmt_cleanup_calls(stmt: ast.stmt) -> list[ast.Call]:
    if (
        isinstance(stmt, ast.Expr)
        and isinstance(stmt.value, ast.Call)
        and _call_target_name(stmt.value) in PY_CLEANUP_CALLS
    ):
        return [stmt.value]
    if isinstance(stmt, (ast.With, ast.AsyncWith)):
        return _unconditional_cleanup_calls(stmt.body)
    return []


def _unconditional_cleanup_calls(body: list[ast.stmt]) -> list[ast.Call]:
    calls: list[ast.Call] = []
    for stmt in body:
        calls.extend(_stmt_cleanup_calls(stmt))
    return calls


def _cleanup_calls_in(
    body: list[ast.stmt],
    code: str,
    offsets: object,
    class_name: str | None,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> list[tuple[Span, tuple[Span, ...], str]]:
    entries: list[tuple[Span, tuple[Span, ...], str]] = []
    for sub in _unconditional_cleanup_calls(body):
        if (
            entry := _cleanup_call_entry(sub, code, offsets, class_name, helpers)
        ) is not None:
            entries.append(entry)
    return entries


def _py_helpers(
    tree: ast.Module, code: str, offsets: object
) -> dict[HelperKey, tuple[Span, str]]:
    from clock_scope import FUNCTIONS, Offsets

    assert isinstance(offsets, Offsets)
    helpers: dict[HelperKey, tuple[Span, str]] = {}
    for node in tree.body:
        if isinstance(node, FUNCTIONS):
            span = offsets.span(node)
            helpers[(None, node.name)] = (span, code[span[0] : span[1]])
        elif isinstance(node, ast.ClassDef):
            for item in node.body:
                if isinstance(item, FUNCTIONS):
                    span = offsets.span(item)
                    helpers[(node.name, item.name)] = (span, code[span[0] : span[1]])
    return helpers


def _local_fn_helpers(
    body: list[ast.stmt],
    code: str,
    offsets: object,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> dict[HelperKey, tuple[Span, str]]:
    from clock_scope import FUNCTIONS, Offsets

    assert isinstance(offsets, Offsets)
    nested: dict[HelperKey, tuple[Span, str]] = {}
    for stmt in body:
        if isinstance(stmt, FUNCTIONS):
            span = offsets.span(stmt)
            nested[(None, stmt.name)] = (span, code[span[0] : span[1]])
    return {**helpers, **nested} if nested else helpers


def _fixture_from_node(
    node: ast.FunctionDef | ast.AsyncFunctionDef,
    text: str,
    code: str,
    offsets: object,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> tuple[str, PyFixture] | None:
    from clock_scope import AUTOUSE, FIXTURE, used_fixtures

    marks = " ".join(
        ast.get_source_segment(text, item) or "" for item in node.decorator_list
    )
    if not FIXTURE.search(marks):
        return None
    td_spans = _fixture_teardown_spans(node, offsets)
    scoped = _local_fn_helpers(node.body, code, offsets, helpers)
    calls = _cleanup_calls_in(node.body, code, offsets, None, scoped)
    all_spans = list(td_spans)
    chunks = [code[s:e] for s, e in td_spans]
    for _, spans, chunk in calls:
        all_spans.extend(spans)
        chunks.append(chunk)
    td_text = "\n".join(chunks)
    return (
        node.name,
        PyFixture(
            td_text,
            tuple(used_fixtures(text, node)),
            bool(AUTOUSE.search(marks)),
            tuple(all_spans),
        ),
    )


def _py_fixtures(text: str, code: str) -> dict[str, PyFixture]:
    from clock_scope import FUNCTIONS, Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return {}
    offsets = Offsets(text)
    helpers = _py_helpers(tree, code, offsets)
    found: dict[str, PyFixture] = {}
    for node in tree.body:
        if isinstance(node, FUNCTIONS):
            built = _fixture_from_node(node, text, code, offsets, helpers)
            if built is not None:
                found[built[0]] = built[1]
    return found


def _conftest_fixtures(name: str, texts: dict[str, str]) -> dict[str, PyFixture]:
    found: dict[str, PyFixture] = {}
    for parent in reversed(list(PurePosixPath(name).parents)):
        rel = (
            "conftest.py" if str(parent) == "." else f"{parent.as_posix()}/conftest.py"
        )
        if (raw := texts.get(rel)) is None:
            continue
        for fname, fx in _py_fixtures(raw, strip_comments(rel, raw)).items():
            found[fname] = PyFixture(fx.td_text, fx.uses, fx.autouse, ())
    return found


def _resolve_fixture_teardowns(
    fname: str, fixtures: dict[str, PyFixture], seen: frozenset[str] = frozenset()
) -> list[tuple[str, tuple[Span, ...]]]:
    fx = fixtures.get(fname)
    if fx is None or fname in seen:
        return []
    next_seen = seen | {fname}
    found: list[tuple[str, tuple[Span, ...]]] = (
        [(fx.td_text, fx.td_spans)] if fx.td_text else []
    )
    for dep in fx.uses:
        found.extend(_resolve_fixture_teardowns(dep, fixtures, next_seen))
    return found


def _teardown_target_spans(
    node_name: str,
    class_methods: list[tuple[str, Span]] | None,
    module_span: Span,
) -> list[Span]:
    if class_methods is None:
        return [module_span]
    excluded = (
        PY_SETUP_NAMES | PY_TEARDOWN_NAMES
        if node_name in PY_METHOD_TEARDOWNS
        else PY_CLASS_SETUPS | PY_TEARDOWN_NAMES
    )
    targets: list[Span] = []
    for mname, span in class_methods:
        if mname not in excluded:
            targets.append(span)
    return targets


def _cleanup_target_spans(
    node_name: str,
    call_span: Span,
    fn_span: Span,
    class_methods: list[tuple[str, Span]] | None,
) -> list[Span]:
    spans: list[Span] = [(call_span[0], fn_span[1])]
    if class_methods is not None and node_name in PY_SETUP_NAMES:
        for mname, span in class_methods:
            if mname not in PY_SETUP_NAMES and mname not in PY_TEARDOWN_NAMES:
                spans.append(span)
    return spans


def _py_fn_pairs(
    node: ast.FunctionDef | ast.AsyncFunctionDef,
    class_name: str | None,
    class_methods: list[tuple[str, Span]] | None,
    text: str,
    code: str,
    offsets: object,
    helpers: dict[HelperKey, tuple[Span, str]],
    fixtures: dict[str, PyFixture],
) -> list[AlwaysPair]:
    from clock_scope import Offsets, used_fixtures

    assert isinstance(offsets, Offsets)
    fn_span = offsets.span(node)
    if node.name in PY_TEARDOWN_NAMES:
        td_text = code[fn_span[0] : fn_span[1]]
        targets = _teardown_target_spans(node.name, class_methods, (0, len(text)))
        return [AlwaysPair(target, (fn_span,), td_text) for target in targets]
    scoped = _local_fn_helpers(node.body, code, offsets, helpers)
    pairs: list[AlwaysPair] = []
    for call_span, rspans, chunk in _cleanup_calls_in(
        node.body, code, offsets, class_name, scoped
    ):
        for target in _cleanup_target_spans(
            node.name, call_span, fn_span, class_methods
        ):
            pairs.append(AlwaysPair(target, rspans, chunk))
    active = set(used_fixtures(text, node))
    if node.name not in fixtures:
        for fname, fx in fixtures.items():
            if fx.autouse:
                active.add(fname)
    active.discard(node.name)
    for fname in active:
        for td_text, td_spans in _resolve_fixture_teardowns(fname, fixtures):
            pairs.append(AlwaysPair(fn_span, td_spans, td_text))
    return pairs


def _py_class_pairs(
    cls: ast.ClassDef,
    text: str,
    code: str,
    offsets: object,
    helpers: dict[HelperKey, tuple[Span, str]],
    fixtures: dict[str, PyFixture],
) -> list[AlwaysPair]:
    from clock_scope import FUNCTIONS, Offsets

    assert isinstance(offsets, Offsets)
    methods: list[tuple[str, Span]] = []
    for item in cls.body:
        if isinstance(item, FUNCTIONS):
            methods.append((item.name, offsets.span(item)))
    pairs: list[AlwaysPair] = []
    for item in cls.body:
        if isinstance(item, FUNCTIONS):
            pairs.extend(
                _py_fn_pairs(
                    item, cls.name, methods, text, code, offsets, helpers, fixtures
                )
            )
    return pairs


def _py_try_pair(node: ast.Try, code: str, offsets: object) -> AlwaysPair | None:
    from clock_scope import Offsets

    assert isinstance(offsets, Offsets)
    if not (node.body and node.finalbody):
        return None
    fin_span = (
        offsets.span(node.finalbody[0])[0],
        offsets.span(node.finalbody[-1])[1],
    )
    try_span = (offsets.span(node.body[0])[0], fin_span[0])
    return AlwaysPair(try_span, (fin_span,), code[fin_span[0] : fin_span[1]])


def py_always_pairs(
    name: str, text: str, code: str, texts: dict[str, str]
) -> list[AlwaysPair]:
    """Return always-run teardown pairs for a Python E2E test file."""
    from clock_scope import FUNCTIONS, Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return []
    offsets = Offsets(text)
    helpers = _py_helpers(tree, code, offsets)
    fixtures = {**_conftest_fixtures(name, texts), **_py_fixtures(text, code)}
    pairs: list[AlwaysPair] = []
    for node in ast.walk(tree):
        if (
            isinstance(node, ast.Try)
            and (pair := _py_try_pair(node, code, offsets)) is not None
        ):
            pairs.append(pair)
    for item in tree.body:
        if isinstance(item, ast.ClassDef):
            pairs.extend(_py_class_pairs(item, text, code, offsets, helpers, fixtures))
        elif isinstance(item, FUNCTIONS):
            pairs.extend(
                _py_fn_pairs(item, None, None, text, code, offsets, helpers, fixtures)
            )
    return pairs
