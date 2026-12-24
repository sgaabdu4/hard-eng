"""Which account changes of an E2E test the test answers itself, so that no real account changes (#1715); loaded only when a spec with a finding has a route."""

import ast
import re
from pathlib import PurePosixPath

from clock_scope import FUNCTIONS, Offsets
from e2e_accounts import (
    ACCOUNT_MUTATIONS,
    UI_MUTATION_LABELS,
    VAR_UI_ACTION,
    _blank_string_literals,
    _closing_delim,
    _stmt_left,
)
from e2e_accounts_py import Span

ADDRESSES = {
    "password": re.compile(
        r"[\w*/.:-]*?(?:^|/)(?:(?:change|update|reset|set)[-_]?)?passwords?\*{0,2}"
    ),
    "role": re.compile(
        r"[\w*/.:-]*?(?:(?:^|/)(?:change|update|reset|set|revoke)[-_]?(?:role|permission|membership)s?"
        r"|/(?:users|members|accounts)/[\w*:.-]+/role)\*{0,2}"
    ),
    "session": re.compile(r"[\w*/.:-]*?(?:^|/)revoke[-_]?sessions?\*{0,2}"),
    "sign-out": re.compile(r"[\w*/.:-]*?(?:^|/)(?:sign-?out|log-?out)\*{0,2}"),
}
ENDS_SESSIONS = re.compile(
    r"(?<![a-z])(?:revoke|invalidate|end|terminate)(?![a-z])", re.IGNORECASE
)
EVERY_REQUEST = ("**", "**/*")
OTHER_WAYS = re.compile(
    r"\b(?:request|requests|httpx|urllib|axios|fetch|continue_?|fallback|abort"
    r"|unroute\w*|newPage|newContext|new_page|new_context|browser)\b"
    r"|(?<!expect\()\b(?:page|context)\b(?!\s*\.)"
)
JS_TEST = re.compile(r"\btest\s*(?:\.\s*only\s*)?\(")
JS_CALLBACK = re.compile(
    r"\s*,\s*async\s*\(\s*\{\s*(?:page|context)(?:\s*,\s*(?:page|context))*\s*,?\s*\}\s*\)\s*=>\s*\{"
)
JS_ROUTE = re.compile(r"\broute\s*\(")
JS_PLAIN_ROUTE = re.compile(
    r"await\s+(?:page|context)\s*\.\s*route\s*\(\s*(['\"`])([\w*/.:-]+)\1\s*,\s*"
    r"(?:async\s*)?\(?\s*(\w+)\s*\)?\s*=>\s*(\{\s*)?(?:(?:await|return)\s+)?\3\s*\.\s*fulfill\s*\("
)
JS_ROUTE_END = re.compile(
    r"\)\s*;?\s*(\}\s*)?,?\s*\)[ \t]*(?:;|\n\s*(?!in\b|instanceof\b)[\w$}])"
)
JS_OPEN_HEAD = re.compile(r"\b(?:if|for|while|with|else|do)\b")
JS_ENDS_A_VALUE = re.compile(
    r"(?<![\w$.])(?!(?:typeof|void|delete|await|async|new|in|of|instanceof|return|throw|yield|case|default|extends)$)"
    r"[\w$]+$|[)\]'\"`]$|\.\w+$"
)
BARE_NAME = re.compile(
    r"(?<!expect\()(?<![\w$.])([A-Za-z_$][\w$]*)\b(?!\s*\.)(?:\s*=(?![=>])\s*(page\s*\.)?)?"
)
OF_THE_PAGE = re.compile(r"\s*(?:await\s+)?(?:\(\s*)?page\s*\.")
PY_TAKES = frozenset(("self", "page", "context"))
Route = tuple[int, str]


def answered(name: str, code: str, kind: str, positions: set[int]) -> set[int]:
    """The positions of changes through the page of a test that fulfils each request to the address of that kind itself."""
    python = PurePosixPath(name).suffix == ".py"
    read = _python_tests if python else _js_tests
    flat = _blank_string_literals(code, ".py" if python else ".ts")
    return {
        at
        for (start, end), routes in read(code)
        for at in positions
        if start <= at < end
        and (changed := _changed_through_the_page(code, flat, (start, end), kind, at))
        and any(
            before < at
            and (address in EVERY_REQUEST or ADDRESSES[changed].fullmatch(address))
            for before, address in routes
        )
    }


def _changed_through_the_page(
    code: str, flat: str, test: Span, kind: str, at: int
) -> str | None:
    """The key of the addresses that name the change at an offset, when it is an act on `page`, or on a name that the test sets once, from `page`, and does not hand on; a sign-out has its own addresses, by its label."""
    if ACCOUNT_MUTATIONS[kind].match(code, at):
        return None
    if code[at] in "'\"/":
        label = at if OF_THE_PAGE.match(code, _chain_left(code, flat, at)) else None
    else:
        act = VAR_UI_ACTION.match(code, at)
        named = [
            name
            for name in BARE_NAME.finditer(code, *test)
            if act and name[1] == act[1]
        ]
        label = named[0].start() if len(named) == 1 and named[0][2] else None
    text = (
        None if label is None else UI_MUTATION_LABELS[kind].search(code, label, test[1])
    )
    if text is None:
        return None
    return (
        "sign-out" if kind == "session" and not ENDS_SESSIONS.search(text[0]) else kind
    )


def _chain_left(code: str, flat: str, at: int) -> int:
    """The start of the statement at an offset; a line that starts with a dot goes on with the call chain of the line above."""
    start = _stmt_left(code, at)
    while code[start:at].lstrip().startswith("."):
        above = len(code[:start].rstrip())
        if flat[above - 1] == ")":
            above = _opening_paren(flat, above)
        start, before = _stmt_left(code, above), start
        if start >= before:
            break
    return start


def _opening_paren(flat: str, end: int) -> int:
    """The place of the parenthesis that the last character before the end closes; 0 when none does."""
    depth = 0
    for at in range(end - 1, -1, -1):
        depth += (flat[at] == ")") - (flat[at] == "(")
        if depth == 0:
            return at
    return 0


def _js_tests(code: str) -> list[tuple[Span, list[Route]]]:
    flat = _blank_string_literals(code, ".ts")
    found: list[tuple[Span, list[Route]]] = []
    for test in JS_TEST.finditer(flat):
        opened = JS_CALLBACK.match(flat, test.end())
        close = _closing_delim(flat, opened.end() - 1, "{", "}") if opened else None
        if opened is None or close is None:
            continue
        body = opened.end(), close
        if OTHER_WAYS.search(flat, *body):
            continue
        routes = [
            _js_route(code, flat, body[0], call.start())
            for call in JS_ROUTE.finditer(flat, *body)
        ]
        read = [route for route in routes if route is not None]
        if len(read) == len(routes):
            found.append((body, read))
    return found


def _js_route(code: str, flat: str, body: int, at: int) -> Route | None:
    """The place and address of the route call at an offset when it is a statement of the test body whose handler only fulfils; else None."""
    start = max(flat.rfind(mark, body - 1, at) for mark in ";{}") + 1
    line = flat.rfind("\n", start, at) + 1
    last = code[start:line].rstrip()
    if JS_ENDS_A_VALUE.search(last) and not JS_OPEN_HEAD.search(flat[start:line]):
        start = line
    start += len(flat[start:]) - len(flat[start:].lstrip())
    plain = JS_PLAIN_ROUTE.match(code, start)
    before = flat[body:start]
    if (
        plain is None
        or before.count("{") != before.count("}")
        or before.count("(") != before.count(")")
    ):
        return None
    close = _closing_delim(flat, plain.end() - 1, "(", ")")
    end = JS_ROUTE_END.match(flat, close) if close is not None else None
    if (
        end is None
        or bool(end[1]) != bool(plain[4])
        or "=>" in flat[plain.end() : close]
    ):
        return None
    return start, plain[2]


def _python_tests(code: str) -> list[tuple[Span, list[Route]]]:
    try:
        tree = ast.parse(code)
    except (SyntaxError, ValueError):
        return []
    offsets = Offsets(code)
    holders = [tree, *(node for node in tree.body if isinstance(node, ast.ClassDef))]
    found: list[tuple[Span, list[Route]]] = []
    for test in (node for holder in holders for node in holder.body):
        if not isinstance(test, FUNCTIONS) or not test.name.startswith("test"):
            continue
        body = offsets.at(test.body[0].lineno, test.body[0].col_offset)
        span = body, offsets.span(test)[1]
        if not _takes_only_the_page(test) or OTHER_WAYS.search(
            _blank_string_literals(code[slice(*span)], ".py")
        ):
            continue
        routes = _python_routes(test, offsets)
        if routes is not None:
            found.append((span, routes))
    return found


def _takes_only_the_page(test: ast.FunctionDef | ast.AsyncFunctionDef) -> bool:
    taken = test.args
    names = {arg.arg for arg in (*taken.posonlyargs, *taken.args, *taken.kwonlyargs)}
    return names <= PY_TAKES and taken.vararg is None and taken.kwarg is None


def _python_routes(
    test: ast.FunctionDef | ast.AsyncFunctionDef, offsets: Offsets
) -> list[Route] | None:
    """The routes that the test body sets as its own statements; None when the test has a route of another form."""
    calls = sum(
        isinstance(node, ast.Attribute) and node.attr == "route"
        for node in ast.walk(test)
    )
    helpers = [node for node in test.body if isinstance(node, FUNCTIONS)]
    routes: list[Route] = []
    for statement in test.body:
        call = _act(statement, isinstance(test, ast.AsyncFunctionDef))
        match call:
            case ast.Call(
                func=ast.Attribute(value=ast.Name(id="page" | "context"), attr="route"),
                args=[ast.Constant(value=str(address)), handler],
                keywords=[],
            ) if _only_fulfils(handler, helpers):
                routes.append((offsets.span(statement)[0], address))
    return routes if len(routes) == calls else None


def _act(statement: ast.stmt, awaited: bool) -> ast.expr | None:
    """The call of an expression statement: awaited in an async function, and not awaited in a plain one."""
    if not isinstance(statement, ast.Expr):
        return None
    value = statement.value
    if awaited:
        return value.value if isinstance(value, ast.Await) else None
    return value


def _only_fulfils(
    handler: ast.expr, helpers: list[ast.FunctionDef | ast.AsyncFunctionDef]
) -> bool:
    if isinstance(handler, ast.Lambda):
        return _fulfils(handler.args, handler.body)
    named = [
        node
        for node in helpers
        if isinstance(handler, ast.Name) and node.name == handler.id
    ]
    if len(named) != 1 or named[0].decorator_list or len(named[0].body) != 1:
        return False
    act = _act(named[0].body[0], isinstance(named[0], ast.AsyncFunctionDef))
    return _fulfils(named[0].args, act)


def _fulfils(taken: ast.arguments, act: ast.expr | None) -> bool:
    match act:
        case ast.Call(
            func=ast.Attribute(value=ast.Name(id=owner), attr="fulfill"), args=[]
        ):
            return (
                [arg.arg for arg in taken.args] == [owner]
                and all(keyword.arg for keyword in act.keywords)
                and not any(isinstance(node, ast.Lambda) for node in ast.walk(act))
            )
    return False
