"""Hosted E2E spec check: mutations to passwords, roles or sessions must restore state in an always-run block."""

import ast
import re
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
    r"https?://(?!(?:localhost|127\.0\.0\.1|0\.0\.0\.0)\b)[^\s'\"`]+"
)
HOSTED_TARGET_WORD = re.compile(r"staging|preview|prod|deployed", re.IGNORECASE)
HOSTED_CONFIG_ENV = re.compile(
    r"\b(?:STAGING|PREVIEW|PROD|DEPLOYED|HOSTED)_\w*URL\b", re.IGNORECASE
)
EXPECT_LINE = re.compile(r"^\s*(?:await\s+)?(?:expect|assert)\b")
TRY_OPEN = re.compile(r"\btry\s*\{")
CATCH_OPEN = re.compile(r"\s*catch\b")
FINALLY_OPEN = re.compile(r"\s*finally\s*\{")
NON_SPACE = re.compile(r"\S")
DESCRIBE_CALL = re.compile(
    r"\b(?:test\s*\.\s*)?(?:describe|context)(?:\s*\.\s*(?:only|skip|serial|parallel|configure))*\s*\("
)
AFTER_HOOK = re.compile(r"(?<!\.)\b(?:test\s*\.\s*)?(?:afterEach|afterAll|after)\s*\(")
E2E_SPEC_EXT = re.compile(r"\.(?:e2e|cy)\.[^/]+$", re.IGNORECASE)
PY_TEARDOWN_NAMES = frozenset(
    {
        "tearDown",
        "tearDownClass",
        "teardown_method",
        "teardown_class",
        "teardown_module",
        "teardown_function",
    }
)
PY_SETUP_NAMES = frozenset({"setUp", "setUpClass", "setup_method", "setup_class"})
PY_CLEANUP_CALLS = frozenset({"addfinalizer", "addCleanup"})
ACCOUNT_MUTATIONS: dict[str, re.Pattern[str]] = {
    "password": re.compile(
        r"\b(?:update|change|reset|set|rotate)(?:_?user)?_?password\b"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;\n]*\bpassword\s*[:=]"
        r"|\b(?:post|put|patch)\s*\(\s*['\"`][^'\"`]*password[^'\"`]*['\"`]"
        r"|\bcy\.request\s*\(\s*['\"](?:POST|PUT|PATCH)['\"]\s*,\s*['\"`][^'\"`]*password[^'\"`]*['\"`]"
        r"|\.update\s*\(\s*\{[^}\n]*\bpassword(?:_hash)?\s*:"
        r"|\bUPDATE\s+\w+\s+SET\b[^;\n]*\bpassword\b"
        r"|['\"][^'\"\n]*(?:new[\s_-]+password|confirm[\s_-]+password|(?:change|update|reset|save)[\s_-]+password)[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
    "role": re.compile(
        r"\b(?:update|change|set|assign|revoke|grant|promote|demote)(?:_?(?:user|staff|member))?_?(?:roles?|permissions?|labels|membership)\b"
        r"|\bupdate_?user(?:_?by_?id)?\s*\([^;\n]*\broles?\s*[:=]"
        r"|\b(?:post|put|patch|delete)\s*\(\s*['\"`][^'\"`]*/(?:roles?|permissions?|memberships?)\b"
        r"|\bcy\.request\s*\(\s*['\"](?:POST|PUT|PATCH|DELETE)['\"]\s*,\s*['\"`][^'\"`]*/(?:roles?|permissions?|memberships?)\b"
        r"|\.update\s*\(\s*\{[^}\n]*\broles?\s*:"
        r"|\bUPDATE\s+\w+\s+SET\b[^;\n]*\broles?\s*="
        r"|['\"][^'\"\n]*(?:change|update|set|assign|revoke)[\s_-]+role[^'\"\n]*['\"]",
        re.IGNORECASE,
    ),
    "session": re.compile(
        r"\b(?:delete|revoke|invalidate|terminate|expire|rotate|update|clear)_?sessions?\b"
        r"|\badmin\.sign_?out\b"
        r"|\bsign_?out\s*\([^)\n]*\bscope\s*[:=]\s*['\"](?:global|others)['\"]"
        r"|\b(?:delete|put|patch)\s*\(\s*['\"`][^'\"`]*/sessions?(?:/|\b)"
        r"|\bpost\s*\(\s*['\"`][^'\"`]*/sessions?/(?:revoke|invalidate|delete|terminate|expire|rotate)\b"
        r"|\bcy\.request\s*\(\s*['\"](?:DELETE|PUT|PATCH)['\"]\s*,\s*['\"`][^'\"`]*/sessions?(?:/|\b)"
        r"|\.from\s*\(\s*['\"]\w*sessions?\w*['\"]\s*\)\s*\.\s*(?:delete|update)\s*\("
        r"|\b(?:DELETE\s+FROM|UPDATE)\s+\w*sessions?\w*\b"
        r"|['\"][^'\"\n]*(?:(?:revoke|invalidate|end|terminate)[\s_-]+(?:all[\s_-]+)?sessions?|(?:sign|log)[\s_-]+out[\s_-]+(?:all|everywhere|other))[^'\"\n]*['\"]",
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


def has_hosted_config(texts: dict[str, str]) -> bool:
    for name, text in texts.items():
        if name.startswith(UNOWNED) or not is_e2e_config(PurePosixPath(name)):
            continue
        code = strip_comments(name, text)
        if (
            HOSTED_TARGET_WORD.search(name)
            or HOSTED_URL_RE.search(code)
            or HOSTED_CONFIG_ENV.search(code)
        ):
            return True
    return False


def _is_e2e_spec(name: str, text: str) -> bool:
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
    return "@playwright/test" in text or "cypress" in path.name.lower()


def _closing_delim(flat: str, start: int, opener: str, closer: str) -> int | None:
    depth = 0
    for index in range(start, len(flat)):
        if flat[index] == opener:
            depth += 1
        elif flat[index] == closer:
            depth -= 1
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


def _try_finally_at(
    flat: str, try_brace: int
) -> tuple[tuple[int, int], tuple[int, int]] | None:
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
    return (try_brace, try_end + 1), (fin_brace, fin_end + 1)


def _js_after_hook_pairs(
    flat: str, describes: list[tuple[int, int]], length: int
) -> list[tuple[tuple[int, int], tuple[int, int]]]:
    pairs: list[tuple[tuple[int, int], tuple[int, int]]] = []
    for match in AFTER_HOOK.finditer(flat):
        end = _closing_delim(flat, match.end() - 1, "(", ")")
        if end is None:
            continue
        enclosing = [d for d in describes if d[0] < match.start() < d[1]]
        scope = max(enclosing, key=lambda d: d[0]) if enclosing else (0, length)
        pairs.append((scope, (match.start(), end + 1)))
    return pairs


def _js_always_scopes(
    name: str, text: str, code: str
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], str]]]:
    from source_scan import blank_spans, scan

    suffix = PurePosixPath(name).suffix.lower()
    flat = blank_spans(
        text, ((start, close) for _, start, close, _ in scan(text, suffix))
    )
    describes: list[tuple[int, int]] = []
    for match in DESCRIBE_CALL.finditer(flat):
        if (end := _closing_delim(flat, match.end() - 1, "(", ")")) is not None:
            describes.append((match.start(), end + 1))
    span_pairs: list[tuple[tuple[int, int], tuple[int, int]]] = []
    for match in TRY_OPEN.finditer(flat):
        if (pair := _try_finally_at(flat, match.end() - 1)) is not None:
            span_pairs.append(pair)
    span_pairs += _js_after_hook_pairs(flat, describes, len(text))
    always = [restore for _, restore in span_pairs]
    pairs = [(scope, code[r[0] : r[1]]) for scope, r in span_pairs]
    return always, pairs


def _stmt_has_yield(stmt: ast.stmt) -> bool:
    return any(isinstance(node, (ast.Yield, ast.YieldFrom)) for node in ast.walk(stmt))


def _fixture_teardown_spans(
    node: ast.FunctionDef | ast.AsyncFunctionDef, offsets: object
) -> list[tuple[int, int]]:
    from clock_scope import Offsets

    assert isinstance(offsets, Offsets)
    spans: list[tuple[int, int]] = []
    for index, stmt in enumerate(node.body):
        if not _stmt_has_yield(stmt):
            continue
        if isinstance(stmt, ast.Try) and stmt.finalbody:
            spans.append(
                (
                    offsets.span(stmt.finalbody[0])[0],
                    offsets.span(stmt.finalbody[-1])[1],
                )
            )
        after = node.body[index + 1 :]
        if after:
            spans.append((offsets.span(after[0])[0], offsets.span(after[-1])[1]))
        break
    return spans


def _call_target_name(node: ast.Call) -> str:
    if isinstance(node.func, ast.Attribute):
        return node.func.attr
    if isinstance(node.func, ast.Name):
        return node.func.id
    return ""


def _callback_names(call: ast.Call) -> list[str]:
    names: list[str] = []
    for arg in call.args:
        if isinstance(arg, ast.Name):
            names.append(arg.id)
        elif isinstance(arg, ast.Attribute):
            names.append(arg.attr)
    return names


def _cleanup_calls_in(
    body: list[ast.stmt],
    text: str,
    offsets: object,
    helpers: dict[str, tuple[tuple[int, int], str]],
) -> tuple[list[tuple[int, int]], list[str]]:
    from clock_scope import Offsets

    assert isinstance(offsets, Offsets)
    always: list[tuple[int, int]] = []
    chunks: list[str] = []
    for stmt in body:
        for sub in ast.walk(stmt):
            if not (
                isinstance(sub, ast.Call) and _call_target_name(sub) in PY_CLEANUP_CALLS
            ):
                continue
            call_span = offsets.span(stmt)
            always.append(call_span)
            chunks.append(text[call_span[0] : call_span[1]])
            for cb in _callback_names(sub):
                if cb in helpers:
                    helper_span, helper_text = helpers[cb]
                    always.append(helper_span)
                    chunks.append(helper_text)
    return always, chunks


def _py_helpers(
    tree: ast.Module, code: str, offsets: object
) -> dict[str, tuple[tuple[int, int], str]]:
    from clock_scope import FUNCTIONS, Offsets

    assert isinstance(offsets, Offsets)
    found: dict[str, tuple[tuple[int, int], str]] = {}
    for node in ast.walk(tree):
        if isinstance(node, FUNCTIONS):
            span = offsets.span(node)
            found[node.name] = (span, code[span[0] : span[1]])
    return found


def _py_yield_fixtures(
    text: str, code: str
) -> tuple[dict[str, tuple[str, bool]], list[tuple[int, int]]]:
    from clock_scope import AUTOUSE, FIXTURE, FUNCTIONS, Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return {}, []
    offsets = Offsets(text)
    helpers = _py_helpers(tree, code, offsets)
    found: dict[str, tuple[str, bool]] = {}
    always: list[tuple[int, int]] = []
    for node in tree.body:
        if not isinstance(node, FUNCTIONS):
            continue
        marks = " ".join(
            ast.get_source_segment(text, item) or "" for item in node.decorator_list
        )
        if not FIXTURE.search(marks):
            continue
        td_spans = _fixture_teardown_spans(node, offsets)
        call_always, call_chunks = _cleanup_calls_in(node.body, code, offsets, helpers)
        td_text = "\n".join([*(code[s:e] for s, e in td_spans), *call_chunks])
        if td_text:
            found[node.name] = (td_text, bool(AUTOUSE.search(marks)))
            always += td_spans + call_always
    return found, always


def _conftest_fixtures(name: str, texts: dict[str, str]) -> dict[str, tuple[str, bool]]:
    found: dict[str, tuple[str, bool]] = {}
    for parent in reversed(list(PurePosixPath(name).parents)):
        rel = (
            "conftest.py" if str(parent) == "." else f"{parent.as_posix()}/conftest.py"
        )
        if (raw := texts.get(rel)) is not None:
            fixtures, _ = _py_yield_fixtures(raw, strip_comments(rel, raw))
            found.update(fixtures)
    return found


def _py_fn_pairs(
    node: ast.FunctionDef | ast.AsyncFunctionDef,
    scope: tuple[int, int],
    text: str,
    code: str,
    offsets: object,
    helpers: dict[str, tuple[tuple[int, int], str]],
    fixtures: dict[str, tuple[str, bool]],
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], str]]]:
    from clock_scope import Offsets, used_fixtures

    assert isinstance(offsets, Offsets)
    always: list[tuple[int, int]] = []
    pairs: list[tuple[tuple[int, int], str]] = []
    fn_span = offsets.span(node)
    if node.name in PY_TEARDOWN_NAMES:
        always.append(fn_span)
        pairs.append((scope, code[fn_span[0] : fn_span[1]]))
        return always, pairs
    call_always, call_chunks = _cleanup_calls_in(node.body, code, offsets, helpers)
    target_scope = scope if node.name in PY_SETUP_NAMES else fn_span
    always += call_always
    for chunk in call_chunks:
        pairs.append((target_scope, chunk))
    used = set(used_fixtures(text, node))
    for fname, (td_text, is_autouse) in fixtures.items():
        if is_autouse or fname in used:
            pairs.append((fn_span, td_text))
    return always, pairs


def _py_always_scopes(
    name: str, text: str, code: str, texts: dict[str, str]
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], str]]]:
    from clock_scope import FUNCTIONS, Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return [], []
    offsets = Offsets(text)
    helpers = _py_helpers(tree, code, offsets)
    local_fixtures, always = _py_yield_fixtures(text, code)
    fixtures = {**_conftest_fixtures(name, texts), **local_fixtures}
    pairs: list[tuple[tuple[int, int], str]] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Try) and node.body and node.finalbody:
            try_span = (offsets.span(node.body[0])[0], offsets.span(node.body[-1])[1])
            fin_span = (
                offsets.span(node.finalbody[0])[0],
                offsets.span(node.finalbody[-1])[1],
            )
            always.append(fin_span)
            pairs.append((try_span, code[fin_span[0] : fin_span[1]]))
        elif isinstance(node, ast.ClassDef):
            cls_span = offsets.span(node)
            for item in node.body:
                if isinstance(item, FUNCTIONS):
                    item_always, item_pairs = _py_fn_pairs(
                        item, cls_span, text, code, offsets, helpers, fixtures
                    )
                    always += item_always
                    pairs += item_pairs
    for item in tree.body:
        if isinstance(item, FUNCTIONS):
            item_always, item_pairs = _py_fn_pairs(
                item, (0, len(text)), text, code, offsets, helpers, fixtures
            )
            always += item_always
            pairs += item_pairs
    return always, pairs


def _restores_kind(block: str, kind: str) -> bool:
    return bool(
        GENERIC_ACCOUNT_RESTORE.search(block)
        or ACCOUNT_RESTORES[kind].search(block)
        or ACCOUNT_MUTATIONS[kind].search(block)
    )


def _is_mutation_covered(
    code: str,
    pos: int,
    kind: str,
    always: list[tuple[int, int]],
    pairs: list[tuple[tuple[int, int], str]],
) -> bool:
    if any(start <= pos < end for start, end in always):
        return True
    line_start = code.rfind("\n", 0, pos) + 1
    line_end = code.find("\n", pos)
    if EXPECT_LINE.match(code[line_start : len(code) if line_end < 0 else line_end]):
        return True
    return any(
        scope[0] <= pos < scope[1] and _restores_kind(restore_text, kind)
        for scope, restore_text in pairs
    )


def _uncovered_kind_hits(
    name: str,
    code: str,
    kind: str,
    pattern: re.Pattern[str],
    always: list[tuple[int, int]],
    pairs: list[tuple[tuple[int, int], str]],
) -> list[str]:
    seen: set[int] = set()
    hits: list[str] = []
    for match in pattern.finditer(code):
        if _is_mutation_covered(code, match.start(), kind, always, pairs):
            continue
        line_no = line_of(code, match.start())
        if line_no not in seen:
            seen.add(line_no)
            hits.append(
                f"{name}:{line_no} mutates {kind} in a hosted E2E spec without restoring it in finally, afterEach or afterAll"
            )
    return hits


def hosted_spec_hits(texts: dict[str, str], repo_hosted: bool) -> list[str]:
    """Fail when a hosted E2E spec mutates a password, role or session without an always-run restore."""
    hits: list[str] = []
    for name, text in sorted(texts.items()):
        if not _is_e2e_spec(name, text):
            continue
        code = strip_comments(name, text)
        if not (
            repo_hosted or HOSTED_TARGET_WORD.search(name) or HOSTED_URL_RE.search(code)
        ):
            continue
        if not any(pattern.search(code) for pattern in ACCOUNT_MUTATIONS.values()):
            continue
        always, pairs = (
            _py_always_scopes(name, text, code, texts)
            if name.endswith(".py")
            else _js_always_scopes(name, text, code)
        )
        for kind, pattern in ACCOUNT_MUTATIONS.items():
            hits += _uncovered_kind_hits(name, code, kind, pattern, always, pairs)
    return hits
