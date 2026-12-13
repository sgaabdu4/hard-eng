"""Hosted E2E spec check: mutations to passwords, roles or sessions must restore state in an always-run block."""

import ast
import posixpath
import re
from dataclasses import dataclass
from pathlib import PurePosixPath

from comments import UNOWNED
from e2e_ports import (
    E2E_FOLDERS,
    JS_SUFFIXES,
    SPEC_NAME,
    is_e2e_config,
    line_of,
    strip_comments,
)

HOSTED_URL_RE = re.compile(
    r"https?://(?!(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?::|/|\s|['\"`]|$))[^\s'\"`]+",
    re.IGNORECASE,
)
HOSTED_TARGET_WORD = re.compile(r"staging|preview|prod|deployed", re.IGNORECASE)
HOSTED_CONFIG_ENV = re.compile(
    r"\b(?:STAGING|PREVIEW|PROD|DEPLOYED|HOSTED)_\w*URL\b", re.IGNORECASE
)
CONFIG_TARGET_URL = re.compile(
    r"""(?:['"]?(?:baseURL|baseUrl)['"]?\s*[:=]|\b(?:E2E|PLAYWRIGHT|CYPRESS|BASE|APP|SITE|TARGET)_\w*URL\b\s*[:=])\s*[^\n;,}]*?(https?://(?!(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?::|/|\s|['"`]|$))[^\s'"`]+)""",
    re.IGNORECASE,
)
SPEC_TARGET_URL = re.compile(
    r"""(?:\.(?:goto|visit)\s*\(|\b(?:baseURL|baseUrl)\s*:\s*)\s*['"`](https?://(?!(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?::|/|\s|['"`]|$))[^\s'"`]+)""",
    re.IGNORECASE,
)
CONFIG_TEST_DIR = re.compile(r"""\btestDir\s*:\s*(['"])(?:\./)?([^'"\\]+)\1""")
CONFIG_SPEC_DIR = re.compile(
    r"""\bspecPattern\s*:\s*(['"])(?:\./)?([A-Za-z0-9_./-]+?)/\*"""
)
TRY_OPEN = re.compile(r"\btry\s*\{")
CATCH_OPEN = re.compile(r"\s*catch\b")
FINALLY_OPEN = re.compile(r"\s*finally\s*\{")
NON_SPACE = re.compile(r"\S")
DESCRIBE_CALL = re.compile(
    r"\b(?:[A-Za-z_$]\w*\s*\.\s*)?(?:describe|context)(?:\s*\.\s*(?:only|skip|serial|parallel|configure))*\s*\("
)
AFTER_HOOK = re.compile(
    r"(?:(?<!\.)\b(?:afterEach|afterAll|after)|\b[A-Za-z_$]\w*\s*\.\s*(?:afterEach|afterAll))\s*\("
)
E2E_SPEC_EXT = re.compile(r"\.(?:e2e|cy)\.[^/]+$", re.IGNORECASE)
PY_METHOD_TEARDOWNS = frozenset({"tearDown", "teardown_method"})
PY_CLASS_TEARDOWNS = frozenset({"tearDownClass", "teardown_class"})
PY_MODULE_TEARDOWNS = frozenset({"teardown_module", "teardown_function"})
PY_TEARDOWN_NAMES = PY_METHOD_TEARDOWNS | PY_CLASS_TEARDOWNS | PY_MODULE_TEARDOWNS
PY_METHOD_SETUPS = frozenset({"setUp", "setup_method"})
PY_CLASS_SETUPS = frozenset({"setUpClass", "setup_class"})
PY_SETUP_NAMES = PY_METHOD_SETUPS | PY_CLASS_SETUPS
PY_CLEANUP_CALLS = frozenset({"addfinalizer", "addCleanup"})
UI_ACTION = re.compile(
    r"\.(?:fill|type|click|dblclick|tap|press|selectOption|select_option|"
    r"check|uncheck|submit|setValue|set_value|clear|send_keys)\s*\("
)
ACCOUNT_MUTATIONS: dict[str, re.Pattern[str]] = {
    "password": re.compile(
        r"\b(?:update|change|reset|set|rotate)(?:_?user)?_?password\b"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;{}]{0,120}\{[^}]{0,200}\bpassword\s*[:=]"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;)]{0,120}\bpassword\s*[:=]"
        r"|\b(?:post|put|patch)\s*\(\s*['\"`][^'\"`]*password[^'\"`]*['\"`]"
        r"|\bcy\.request\s*\(\s*['\"](?:POST|PUT|PATCH)['\"]\s*,\s*['\"`][^'\"`]*password[^'\"`]*['\"`]"
        r"|\.update\s*\(\s*\{[^}]{0,200}\bpassword(?:_hash)?\s*:"
        r"|\bUPDATE\s+\w+\s+SET\b[^;\n]*\bpassword\b",
        re.IGNORECASE,
    ),
    "role": re.compile(
        r"\b(?:update|change|set|assign|revoke|grant|promote|demote)(?:_?(?:user|staff|member))?_?(?:roles?|permissions?|labels|membership)\b"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;{}]{0,120}\{[^}]{0,200}\broles?\s*[:=]"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;)]{0,120}\broles?\s*[:=]"
        r"|\b(?:post|put|patch|delete)\s*\(\s*['\"`][^'\"`]*/(?:roles?|permissions?|memberships?)\b"
        r"|\bcy\.request\s*\(\s*['\"](?:POST|PUT|PATCH|DELETE)['\"]\s*,\s*['\"`][^'\"`]*/(?:roles?|permissions?|memberships?)\b"
        r"|\.update\s*\(\s*\{[^}]{0,200}\broles?\s*:"
        r"|\bUPDATE\s+\w+\s+SET\b[^;\n]*\broles?\s*=",
        re.IGNORECASE,
    ),
    "session": re.compile(
        r"\b(?:delete|revoke|invalidate|terminate|expire|rotate|update|clear)_?sessions?\b"
        r"|\badmin\.sign_?out\b"
        r"|\bsign_?out\s*\([^)]{0,120}\bscope\s*[:=]\s*['\"](?:global|others)['\"]"
        r"|\b(?:delete|put|patch)\s*\(\s*['\"`][^'\"`]*/sessions?(?:/|\b)"
        r"|\bpost\s*\(\s*['\"`][^'\"`]*/sessions?/(?:revoke|invalidate|delete|terminate|expire|rotate)\b"
        r"|\bcy\.request\s*\(\s*['\"](?:DELETE|PUT|PATCH)['\"]\s*,\s*['\"`][^'\"`]*/sessions?(?:/|\b)"
        r"|\.from\s*\(\s*['\"]\w*sessions?\w*['\"]\s*\)\s*\.\s*(?:delete|update)\s*\("
        r"|\b(?:DELETE\s+FROM|UPDATE)\s+\w*sessions?\w*\b",
        re.IGNORECASE,
    ),
}
UI_MUTATION_LABELS: dict[str, re.Pattern[str]] = {
    "password": re.compile(
        r"['\"][^'\"\n]*(?:new[\s_-]+password|confirm[\s_-]+password|(?:change|update|reset|save)[\s_-]+password)[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
    "role": re.compile(
        r"['\"][^'\"\n]*(?:change|update|set|assign|revoke)[\s_-]+role[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
    "session": re.compile(
        r"['\"][^'\"\n]*(?:(?:revoke|invalidate|end|terminate)[\s_-]+(?:all[\s_-]+)?sessions?|(?:sign|log)[\s_-]+out[\s_-]+(?:all|everywhere|other))[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
}
GENERIC_ACCOUNT_RESTORE = re.compile(
    r"\b(?:restore|reset|revert)(?:_?(?:account|user|staff|member|auth|credentials?|state))\b",
    re.IGNORECASE,
)
ACCOUNT_RESTORES: dict[str, re.Pattern[str]] = {
    "password": re.compile(
        r"\b(?:restore|reset|revert)(?:_?(?:user|staff))?_?password\b", re.IGNORECASE
    ),
    "role": re.compile(
        r"\b(?:restore|reset|revert)(?:_?(?:user|staff))?_?(?:roles?|permissions?|labels|membership)\b",
        re.IGNORECASE,
    ),
    "session": re.compile(
        r"\b(?:restore|reset|recreate|create|refresh)_?sessions?\b"
        r"|\b(?:sign_?in|log_?in|authenticate|reauthenticate)\w*\s*\(",
        re.IGNORECASE,
    ),
}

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


def _normalize_dir(base_dir: str, raw: str) -> str:
    joined = posixpath.join(base_dir, raw) if base_dir and base_dir != "." else raw
    return posixpath.normpath(joined).strip("/")


def config_test_dirs(name: str, text: str) -> set[str]:
    base = PurePosixPath(name).parent.as_posix()
    code = strip_comments(name, text)
    raw = [m[2] for m in CONFIG_TEST_DIR.finditer(code)] + [
        m[2] for m in CONFIG_SPEC_DIR.finditer(code)
    ]
    if raw:
        return {_normalize_dir(base, item) for item in raw}
    return {base} if base and base != "." else set()


def _config_is_hosted(name: str, code: str) -> bool:
    return bool(
        HOSTED_TARGET_WORD.search(name)
        or CONFIG_TARGET_URL.search(code)
        or HOSTED_CONFIG_ENV.search(code)
    )


def hosted_config_scope(texts: dict[str, str]) -> tuple[bool, set[str], set[str]]:
    hosted_all = False
    hosted_dirs: set[str] = set()
    configured_dirs: set[str] = set()
    configs = [
        (name, text)
        for name, text in texts.items()
        if not name.startswith(UNOWNED) and is_e2e_config(PurePosixPath(name))
    ]
    for name, text in configs:
        dirs = config_test_dirs(name, text)
        configured_dirs |= dirs
        if _config_is_hosted(name, strip_comments(name, text)):
            if dirs:
                hosted_dirs |= dirs
            else:
                hosted_all = True
    return hosted_all, hosted_dirs, configured_dirs


def _path_in_dirs(name: str, dirs: set[str]) -> bool:
    return any(d == "." or name == d or name.startswith(f"{d}/") for d in dirs)


def _py_imports_playwright(text: str) -> bool:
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


def _js_imports_playwright(name: str, text: str, code: str) -> bool:
    if "@playwright/test" not in code:
        return False
    from coverage_sources import PLAYWRIGHT_IMPORT
    from source_scan import scan

    suffix = PurePosixPath(name).suffix.lower()
    literals = [(s, e) for is_comment, s, e, _ in scan(text, suffix) if not is_comment]
    return any(
        not any(s <= match.start() < e for s, e in literals)
        for match in PLAYWRIGHT_IMPORT.finditer(code)
    )


def _is_e2e_spec(name: str, text: str, code: str, configured_dirs: set[str]) -> bool:
    if name.startswith(UNOWNED):
        return False
    path = PurePosixPath(name)
    suffix = path.suffix.lower()
    if suffix not in JS_SUFFIXES | {".py"} or path.name.lower() == "conftest.py":
        return False
    if E2E_SPEC_EXT.search(path.name):
        return True
    if not SPEC_NAME.search(path.name):
        return False
    if any(part.lower() in E2E_FOLDERS for part in path.parts[:-1]):
        return True
    if _path_in_dirs(name, configured_dirs):
        return True
    if suffix == ".py":
        return _py_imports_playwright(text)
    return _js_imports_playwright(name, text, code) or "cypress" in path.name.lower()


def _step_delim(ch: str, opener: str, closer: str, depth: int) -> int:
    if ch == opener:
        return depth + 1
    return depth - 1 if ch == closer else depth


def _closing_delim(flat: str, start: int, opener: str, closer: str) -> int | None:
    depth = 0
    for index in range(start, len(flat)):
        depth = _step_delim(flat[index], opener, closer, depth)
        if depth == 0:
            return index
    return None


def _next_non_space(flat: str, pos: int) -> int:
    found = NON_SPACE.search(flat, pos)
    return len(flat) if found is None else found.start()


def _skip_catch(flat: str, pos: int) -> int | None:
    catch = CATCH_OPEN.match(flat, pos)
    if catch is None:
        return pos
    pos = _next_non_space(flat, catch.end())
    if flat[pos : pos + 1] == "(":
        paren_end = _closing_delim(flat, pos, "(", ")")
        if paren_end is None:
            return None
        pos = _next_non_space(flat, paren_end + 1)
    if flat[pos : pos + 1] != "{":
        return pos
    catch_end = _closing_delim(flat, pos, "{", "}")
    return None if catch_end is None else catch_end + 1


def _try_finally_at(flat: str, try_brace: int) -> tuple[Span, Span] | None:
    try_end = _closing_delim(flat, try_brace, "{", "}")
    if try_end is None:
        return None
    pos = _skip_catch(flat, try_end + 1)
    if pos is None:
        return None
    fin = FINALLY_OPEN.match(flat, pos)
    if fin is None:
        return None
    fin_brace = fin.end() - 1
    fin_end = _closing_delim(flat, fin_brace, "{", "}")
    if fin_end is None:
        return None
    return (try_brace, fin.start()), (fin_brace, fin_end + 1)


def _after_hook_pair(
    flat: str, match: re.Match[str], describes: list[Span], length: int
) -> tuple[Span, Span] | None:
    end = _closing_delim(flat, match.end() - 1, "(", ")")
    if end is None:
        return None
    enclosing = [d for d in describes if d[0] < match.start() < d[1]]
    scope = max(enclosing, key=lambda d: d[0]) if enclosing else (0, length)
    return scope, (match.start(), end + 1)


def _js_always_pairs(name: str, text: str, code: str) -> list[AlwaysPair]:
    from source_scan import blank_spans, scan

    suffix = PurePosixPath(name).suffix.lower()
    flat = blank_spans(
        text, ((start, close) for _, start, close, _ in scan(text, suffix))
    )
    describes = [
        (m.start(), end + 1)
        for m in DESCRIBE_CALL.finditer(flat)
        if (end := _closing_delim(flat, m.end() - 1, "(", ")")) is not None
    ]
    try_pairs = [
        pair
        for m in TRY_OPEN.finditer(flat)
        if (pair := _try_finally_at(flat, m.end() - 1)) is not None
    ]
    hook_pairs = [
        pair
        for m in AFTER_HOOK.finditer(flat)
        if (pair := _after_hook_pair(flat, m, describes, len(text))) is not None
    ]
    return [
        AlwaysPair(scope, (restore,), code[restore[0] : restore[1]])
        for scope, restore in try_pairs + hook_pairs
    ]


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
        if (found := helpers.get((None, cb.attr))) is not None:
            return [found[0]], f"{code[span[0] : span[1]]}\n{found[1]}"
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


def _cleanup_calls_in(
    body: list[ast.stmt],
    code: str,
    offsets: object,
    class_name: str | None,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> list[tuple[Span, tuple[Span, ...], str]]:
    calls = [
        sub
        for stmt in body
        for sub in ast.walk(stmt)
        if isinstance(sub, ast.Call) and _call_target_name(sub) in PY_CLEANUP_CALLS
    ]
    return [
        entry
        for sub in calls
        if (entry := _cleanup_call_entry(sub, code, offsets, class_name, helpers))
        is not None
    ]


def _py_helpers(
    tree: ast.Module, code: str, offsets: object
) -> dict[HelperKey, tuple[Span, str]]:
    from clock_scope import FUNCTIONS, Offsets

    assert isinstance(offsets, Offsets)
    top = {
        (None, node.name): (span := offsets.span(node), code[span[0] : span[1]])
        for node in tree.body
        if isinstance(node, FUNCTIONS)
    }
    methods = {
        (cls.name, item.name): (span := offsets.span(item), code[span[0] : span[1]])
        for cls in tree.body
        if isinstance(cls, ast.ClassDef)
        for item in cls.body
        if isinstance(item, FUNCTIONS)
    }
    return {**top, **methods}


def _local_fn_helpers(
    body: list[ast.stmt],
    code: str,
    offsets: object,
    helpers: dict[HelperKey, tuple[Span, str]],
) -> dict[HelperKey, tuple[Span, str]]:
    from clock_scope import FUNCTIONS, Offsets

    assert isinstance(offsets, Offsets)
    nested = {
        (None, stmt.name): (span := offsets.span(stmt), code[span[0] : span[1]])
        for stmt in body
        if isinstance(stmt, FUNCTIONS)
    }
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
    all_spans = tuple(td_spans + [s for _, spans, _ in calls for s in spans])
    td_text = "\n".join(
        [*(code[s:e] for s, e in td_spans), *(chunk for _, _, chunk in calls)]
    )
    return (
        node.name,
        PyFixture(
            td_text,
            tuple(used_fixtures(text, node)),
            bool(AUTOUSE.search(marks)),
            all_spans,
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
    entries = [
        built
        for node in tree.body
        if isinstance(node, FUNCTIONS)
        and (built := _fixture_from_node(node, text, code, offsets, helpers))
        is not None
    ]
    return dict(entries)


def _conftest_fixtures(name: str, texts: dict[str, str]) -> dict[str, PyFixture]:
    found: dict[str, PyFixture] = {}
    parents = reversed(list(PurePosixPath(name).parents))
    conftests = [
        (rel, raw)
        for parent in parents
        if (
            raw := texts.get(
                rel := (
                    "conftest.py"
                    if str(parent) == "."
                    else f"{parent.as_posix()}/conftest.py"
                )
            )
        )
        is not None
    ]
    for rel, raw in conftests:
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
    own = [(fx.td_text, fx.td_spans)] if fx.td_text else []
    inherited = [
        item
        for dep in fx.uses
        for item in _resolve_fixture_teardowns(dep, fixtures, next_seen)
    ]
    return own + inherited


def _teardown_target_spans(
    node_name: str,
    class_methods: list[tuple[str, Span]] | None,
    module_span: Span,
) -> list[Span]:
    if class_methods is None:
        return [module_span]
    if node_name in PY_METHOD_TEARDOWNS:
        return [
            span
            for mname, span in class_methods
            if mname not in PY_SETUP_NAMES and mname not in PY_TEARDOWN_NAMES
        ]
    return [
        span
        for mname, span in class_methods
        if mname not in PY_CLASS_SETUPS and mname not in PY_TEARDOWN_NAMES
    ]


def _cleanup_target_spans(
    node_name: str,
    call_span: Span,
    fn_span: Span,
    class_methods: list[tuple[str, Span]] | None,
) -> list[Span]:
    spans = [(call_span[0], fn_span[1])]
    if class_methods is not None and node_name in PY_SETUP_NAMES:
        spans += [
            span
            for mname, span in class_methods
            if mname not in PY_SETUP_NAMES and mname not in PY_TEARDOWN_NAMES
        ]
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
    calls = _cleanup_calls_in(node.body, code, offsets, class_name, scoped)
    call_pairs = [
        AlwaysPair(target, rspans, chunk)
        for call_span, rspans, chunk in calls
        for target in _cleanup_target_spans(
            node.name, call_span, fn_span, class_methods
        )
    ]
    autouse = (
        set()
        if node.name in fixtures
        else {fname for fname, fx in fixtures.items() if fx.autouse}
    )
    active_fixtures = (set(used_fixtures(text, node)) | autouse) - {node.name}
    fx_pairs = [
        AlwaysPair(fn_span, td_spans, td_text)
        for fname in active_fixtures
        for td_text, td_spans in _resolve_fixture_teardowns(fname, fixtures)
    ]
    return call_pairs + fx_pairs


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
    methods = [
        (item.name, offsets.span(item))
        for item in cls.body
        if isinstance(item, FUNCTIONS)
    ]
    return [
        pair
        for item in cls.body
        if isinstance(item, FUNCTIONS)
        for pair in _py_fn_pairs(
            item, cls.name, methods, text, code, offsets, helpers, fixtures
        )
    ]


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


def _py_always_pairs(
    name: str, text: str, code: str, texts: dict[str, str]
) -> list[AlwaysPair]:
    from clock_scope import FUNCTIONS, Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return []
    offsets = Offsets(text)
    helpers = _py_helpers(tree, code, offsets)
    fixtures = {**_conftest_fixtures(name, texts), **_py_fixtures(text, code)}
    try_pairs = [
        pair
        for node in ast.walk(tree)
        if isinstance(node, ast.Try)
        and (pair := _py_try_pair(node, code, offsets)) is not None
    ]
    class_pairs = [
        pair
        for node in tree.body
        if isinstance(node, ast.ClassDef)
        for pair in _py_class_pairs(node, text, code, offsets, helpers, fixtures)
    ]
    fn_pairs = [
        pair
        for item in tree.body
        if isinstance(item, FUNCTIONS)
        for pair in _py_fn_pairs(
            item, None, None, text, code, offsets, helpers, fixtures
        )
    ]
    return try_pairs + class_pairs + fn_pairs


def _statement_around(code: str, start: int, end: int) -> str:
    left = max(code.rfind(";", 0, start), code.rfind("\n", 0, start)) + 1
    semi = code.find(";", end)
    nl = code.find("\n", end)
    right = min([p for p in (semi, nl) if p >= 0] or [len(code)])
    if right < len(code) and code[right] == "\n":
        rest = code[right + 1 : right + 160]
        if rest.lstrip(" \t").startswith("."):
            next_semi = rest.find(";")
            next_nl = rest.find("\n")
            step = min([p for p in (next_semi, next_nl) if p >= 0] or [len(rest)])
            right = right + 1 + step
    return code[left:right]


def _kind_mutation_positions(code: str, kind: str) -> list[int]:
    direct = [m.start() for m in ACCOUNT_MUTATIONS[kind].finditer(code)]
    ui = [
        m.start()
        for m in UI_MUTATION_LABELS[kind].finditer(code)
        if UI_ACTION.search(_statement_around(code, m.start(), m.end()))
    ]
    return sorted(set(direct + ui))


def _restores_kind(block: str, kind: str) -> bool:
    if kind == "session":
        if _kind_mutation_positions(block, "session"):
            return False
        return bool(
            GENERIC_ACCOUNT_RESTORE.search(block)
            or ACCOUNT_RESTORES["session"].search(block)
        )
    if GENERIC_ACCOUNT_RESTORE.search(block) or ACCOUNT_RESTORES[kind].search(block):
        return True
    return bool(_kind_mutation_positions(block, kind))


def _in_spans(pos: int, spans: tuple[Span, ...]) -> bool:
    return any(s <= pos < e for s, e in spans)


def _pair_covers_mutation(
    pair: AlwaysPair, pos: int, kind: str, all_positions: list[int]
) -> bool:
    if _in_spans(pos, pair.restore_spans):
        if kind == "session":
            return False
        return any(
            pair.scope[0] <= other < pair.scope[1]
            and not _in_spans(other, pair.restore_spans)
            for other in all_positions
        )
    return pair.scope[0] <= pos < pair.scope[1] and _restores_kind(
        pair.restore_text, kind
    )


def _uncovered_kind_hits(
    name: str, code: str, kind: str, pairs: list[AlwaysPair]
) -> list[str]:
    positions = _kind_mutation_positions(code, kind)
    if not positions:
        return []
    uncovered_lines = sorted(
        {
            line_of(code, pos)
            for pos in positions
            if not any(
                _pair_covers_mutation(pair, pos, kind, positions) for pair in pairs
            )
        }
    )
    return [
        f"{name}:{line_no} mutates {kind} in a hosted E2E spec without restoring it in finally, afterEach or afterAll"
        for line_no in uncovered_lines
    ]


def _spec_hits(
    name: str,
    text: str,
    texts: dict[str, str],
    *,
    hosted_all: bool,
    hosted_dirs: set[str],
    configured_dirs: set[str],
) -> list[str]:
    code = strip_comments(name, text)
    if not _is_e2e_spec(name, text, code, configured_dirs):
        return []
    is_hosted = (
        hosted_all
        or _path_in_dirs(name, hosted_dirs)
        or bool(HOSTED_TARGET_WORD.search(name))
        or bool(SPEC_TARGET_URL.search(code))
    )
    if not is_hosted:
        return []
    if not any(_kind_mutation_positions(code, kind) for kind in ACCOUNT_MUTATIONS):
        return []
    pairs = (
        _py_always_pairs(name, text, code, texts)
        if name.endswith(".py")
        else _js_always_pairs(name, text, code)
    )
    return [
        hit
        for kind in ACCOUNT_MUTATIONS
        for hit in _uncovered_kind_hits(name, code, kind, pairs)
    ]


def hosted_spec_hits(
    texts: dict[str, str],
    *,
    hosted_all: bool,
    hosted_dirs: set[str],
) -> list[str]:
    """Fail when a hosted E2E spec mutates a password, role or session without an always-run restore."""
    cfg_all, cfg_hosted_dirs, configured_dirs = hosted_config_scope(texts)
    all_hosted = hosted_all or cfg_all
    dirs = hosted_dirs | cfg_hosted_dirs
    return [
        hit
        for name, text in sorted(texts.items())
        for hit in _spec_hits(
            name,
            text,
            texts,
            hosted_all=all_hosted,
            hosted_dirs=dirs,
            configured_dirs=configured_dirs,
        )
    ]
