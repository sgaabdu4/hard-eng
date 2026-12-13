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
    name: str, text: str
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], tuple[int, int]]]]:
    from source_scan import blank_spans, scan

    suffix = PurePosixPath(name).suffix.lower()
    flat = blank_spans(
        text, ((start, close) for _, start, close, _ in scan(text, suffix))
    )
    describes: list[tuple[int, int]] = []
    for match in DESCRIBE_CALL.finditer(flat):
        if (end := _closing_delim(flat, match.end() - 1, "(", ")")) is not None:
            describes.append((match.start(), end + 1))
    pairs: list[tuple[tuple[int, int], tuple[int, int]]] = []
    for match in TRY_OPEN.finditer(flat):
        if (pair := _try_finally_at(flat, match.end() - 1)) is not None:
            pairs.append(pair)
    pairs += _js_after_hook_pairs(flat, describes, len(text))
    return [restore for _, restore in pairs], pairs


def _py_node_pairs(
    node: ast.AST, offsets: object
) -> list[tuple[tuple[int, int], tuple[int, int]]]:
    from clock_scope import Offsets

    assert isinstance(offsets, Offsets)
    if isinstance(node, ast.Try) and node.body and node.finalbody:
        try_span = (offsets.span(node.body[0])[0], offsets.span(node.body[-1])[1])
        fin_span = (
            offsets.span(node.finalbody[0])[0],
            offsets.span(node.finalbody[-1])[1],
        )
        return [(try_span, fin_span)]
    if isinstance(node, ast.ClassDef):
        cls_span = offsets.span(node)
        return [
            (cls_span, offsets.span(item))
            for item in node.body
            if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
            and item.name in PY_TEARDOWN_NAMES
        ]
    return []


def _py_always_scopes(
    text: str,
) -> tuple[list[tuple[int, int]], list[tuple[tuple[int, int], tuple[int, int]]]]:
    from clock_scope import Offsets

    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return [], []
    offsets = Offsets(text)
    pairs: list[tuple[tuple[int, int], tuple[int, int]]] = []
    for node in ast.walk(tree):
        pairs += _py_node_pairs(node, offsets)
    for item in tree.body:
        if (
            isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef))
            and item.name in PY_TEARDOWN_NAMES
        ):
            pairs.append(((0, len(text)), offsets.span(item)))
    return [restore for _, restore in pairs], pairs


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
    pairs: list[tuple[tuple[int, int], tuple[int, int]]],
) -> bool:
    if any(start <= pos < end for start, end in always):
        return True
    line_start = code.rfind("\n", 0, pos) + 1
    line_end = code.find("\n", pos)
    if EXPECT_LINE.match(code[line_start : len(code) if line_end < 0 else line_end]):
        return True
    return any(
        scope[0] <= pos < scope[1]
        and _restores_kind(code[restore[0] : restore[1]], kind)
        for scope, restore in pairs
    )


def _uncovered_kind_hits(
    name: str,
    code: str,
    kind: str,
    pattern: re.Pattern[str],
    always: list[tuple[int, int]],
    pairs: list[tuple[tuple[int, int], tuple[int, int]]],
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
            _py_always_scopes(text)
            if name.endswith(".py")
            else _js_always_scopes(name, text)
        )
        for kind, pattern in ACCOUNT_MUTATIONS.items():
            hits += _uncovered_kind_hits(name, code, kind, pattern, always, pairs)
    return hits
