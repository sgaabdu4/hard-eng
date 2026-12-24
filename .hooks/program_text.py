"""Whether a refused command is one Python script text that starts no program and writes only data files, so that a landing command in it is data (#1716); loaded only when a guard is about to refuse a heredoc."""

import ast
import builtins
import re
from collections import Counter

FORM = re.compile(
    r"\s*(?:cd [\w./~-]+ *&& *)?python(?:3(?:\.\d+)?)?(?: +-)? *<< *(['\"])(\w+)\1 *\n(.*)",
    re.DOTALL,
)
MODULES = {
    "json": {"dumps", "loads", "dump", "load"},
    "pathlib": {"Path"},
    "re": {"compile", "sub", "findall", "finditer", "search", "match", "fullmatch"}
    | {"split", "escape", "M", "S", "I", "MULTILINE", "DOTALL", "IGNORECASE"},
    "textwrap": {"dedent", "indent", "fill"},
}
CALLS = frozenset(
    ("print", "open", "Path", "str", "int", "len", "range", "enumerate", "zip")
    + ("sorted", "list", "dict", "set", "tuple", "sum", "min", "max", "any", "all")
)
METHODS = frozenset(
    ("write_text", "read_text", "write", "writelines", "read", "readlines", "close")
    + ("mkdir", "exists", "is_file", "is_dir", "iterdir", "glob", "open", "joinpath")
    + ("with_suffix", "with_name", "cwd", "home", "join", "strip", "lstrip", "rstrip")
    + ("replace", "split", "rsplit", "splitlines", "partition", "startswith")
    + ("endswith", "removeprefix", "removesuffix", "upper", "lower", "title", "count")
    + ("find", "index", "items", "keys", "values", "get", "append", "extend", "add")
    + ("insert", "sort", "group", "groups", "start", "end", "sub", "search", "match")
    + ("findall", "finditer")
)
VALUES = frozenset(("name", "stem", "suffix", "parent", "parts"))
KEYWORDS = frozenset(
    ("encoding", "mode", "newline", "parents", "exist_ok", "indent", "ensure_ascii")
    + ("sort_keys", "sep", "end", "file", "flush", "reverse", "count", "flags")
)
PLAIN = (
    (ast.Module, ast.Expr, ast.Assign, ast.AugAssign, ast.Assert, ast.For, ast.If)
    + (ast.With, ast.withitem, ast.Pass, ast.Break, ast.Continue, ast.Constant)
    + (ast.Name, ast.Call, ast.Attribute, ast.keyword)
    + (ast.List, ast.Tuple, ast.Dict, ast.Set, ast.Slice)
    + (ast.Subscript, ast.JoinedStr, ast.FormattedValue, ast.BinOp, ast.UnaryOp)
    + (ast.BoolOp, ast.Compare, ast.IfExp, ast.ListComp, ast.SetComp, ast.DictComp)
    + (ast.GeneratorExp, ast.comprehension, ast.expr_context, ast.operator)
    + (ast.unaryop, ast.boolop, ast.cmpop)
)
CODING = re.compile(r"[ \t\f]*#.*?coding[:=]")
DATA_ENDS = (".md", ".txt", ".json", ".csv", ".tsv") + (
    ".yml",
    ".yaml",
    ".html",
    ".log",
)
READS = ("r", "rt", "rb", "tr", "br")
MOST_VALUES = {"open": 2, "str": 1, ".open": 1, ".read_text": 0, ".write_text": 1}
MOST_ITEMS = 10_000

UNKNOWN = ast.Constant(None)

type Bound = dict[str, list[ast.expr]]


def only_works_on_text(command: str) -> bool:
    """Whether the whole command is `python3 - <<'WORD'`, the `-` or not, with a script that can only read text and write data files."""
    form = None if "\r" in command else FORM.fullmatch(command)
    if form is None:
        return False
    lines = form[3].split("\n")
    if form[2] not in lines:
        return False
    end = lines.index(form[2])
    if "".join(lines[end + 1 :]).strip() or any(map(CODING.match, lines[:2])):
        return False
    try:
        return _harmless(ast.parse("\n".join(lines[:end])))
    except (SyntaxError, ValueError, RecursionError, MemoryError):
        return False


def _harmless(script: ast.Module) -> bool:
    """Imports first and only of the listed modules; after them only the plain nodes, no name that the script did not set, and no listed call or module used as a value."""
    known, body = set[str](), script.body
    while body and isinstance(body[0], (ast.Import, ast.ImportFrom)):
        names = _imported(body[0])
        if not names:
            return False
        known |= names
        body = body[1:]
    nodes = [node for statement in body for node in ast.walk(statement)]
    if not all(isinstance(node, PLAIN) for node in nodes):
        return False
    stored = {
        node.id
        for node in nodes
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store)
    }
    if stored & (MODULES.keys() | {"Path"} | vars(builtins).keys()):
        return False
    called = {id(node.func) for node in nodes if isinstance(node, ast.Call)}
    bases = {
        id(node.value)
        for node in nodes
        if isinstance(node, ast.Attribute)
        and (_module_part(node, known) or node.attr in ("cwd", "home"))
    }
    bound = _bound(nodes)
    ends = dict[str, bool]()
    return all(
        _allowed(node, known, stored, called, bases) and _writes_data(node, bound, ends)
        for node in nodes
    )


def _imported(statement: ast.Import | ast.ImportFrom) -> set[str]:
    names = {name.name for name in statement.names if name.asname is None}
    if len(names) != len(statement.names):
        return set()
    if isinstance(statement, ast.Import):
        return names if names <= MODULES.keys() else set()
    return names if statement.module == "pathlib" and names == {"Path"} else set()


def _module_part(node: ast.Attribute, known: set[str]) -> bool:
    base = node.value
    return (
        isinstance(base, ast.Name)
        and base.id in known & MODULES.keys()
        and node.attr in MODULES[base.id]
    )


def _allowed(
    node: ast.AST, known: set[str], stored: set[str], called: set[int], bases: set[int]
) -> bool:
    """Whether one node keeps to the lists; a function is named only where it is called, so no call can get another function."""
    match node:
        case ast.Name(id=name):
            if name in CALLS:
                return id(node) in called | bases and (name != "Path" or name in known)
            return id(node) in bases or (name in stored and id(node) not in called)
        case ast.Attribute(attr=name, ctx=ast.Load()):
            if _module_part(node, known):
                return id(node) in called or name.isupper()
            return name in METHODS if id(node) in called else name in VALUES
        case ast.Attribute() | ast.Subscript(ctx=ast.Store()):
            return False
        case _:
            return _plain_form(node)


def _plain_form(node: ast.AST) -> bool:
    """Whether a call, a keyword, a `with`, a `+=` or a constant has its plain form; `replace` with one value would rename a file."""
    match node:
        case ast.Call(func=ast.Attribute(attr="replace"), args=[_] | []):
            return False
        case ast.Call(func=ast.Name(id=name), args=values):
            return len(values) <= MOST_VALUES.get(name, len(values))
        case ast.Call(func=ast.Attribute(attr=name), args=values):
            return len(values) <= MOST_VALUES.get(f".{name}", len(values))
        case ast.Call():
            return False
        case ast.keyword(arg="encoding", value=value):
            return isinstance(value, ast.Constant) and value.value in ("utf-8", "utf8")
        case ast.keyword(arg=name):
            return name in KEYWORDS
        case ast.withitem(context_expr=opened, optional_vars=name):
            return isinstance(opened, ast.Call) and isinstance(name, ast.Name)
        case ast.AugAssign(target=target, op=change):
            return isinstance(target, ast.Name) and isinstance(change, ast.Add)
        case ast.Constant(value=value):
            return not isinstance(value, bytes)
        case _:
            return True


def _writes_data(node: ast.AST, bound: Bound, ends: dict[str, bool]) -> bool:
    """Whether a call that can write a file shows that the file name has a data end, so that no Python can import or run the file."""
    match node:
        case ast.Call(func=ast.Name(id="open"), args=values):
            target, modes = values[0] if values else UNKNOWN, values[1:]
        case ast.Call(func=ast.Attribute(value=target, attr="open"), args=modes):
            pass
        case ast.Call(func=ast.Attribute(value=target, attr="write_text")):
            return _data_end(target, bound, ends)
        case _:
            return True
    modes = modes + [word.value for word in node.keywords if word.arg == "mode"]
    only_reads = all(
        isinstance(mode, ast.Constant) and mode.value in READS for mode in modes
    )
    return only_reads or _data_end(target, bound, ends)


def _data_end(node: ast.expr, bound: Bound, ends: dict[str, bool]) -> bool:
    """Whether the last part of a file name is written in the script and is a data end; a name counts only when each value that the script gives it does. `ends` keeps the answer for each name, so that names in a circle have none."""
    match node:
        case ast.Constant(value=str(text)):
            return text.endswith(DATA_ENDS)
        case ast.Name(id=name):
            if name not in ends:
                ends[name] = False
                ends[name] = name in bound and all(
                    _data_end(one, bound, ends) for one in bound[name]
                )
            return ends[name]
        case (
            ast.JoinedStr(values=[*_, last])
            | ast.FormattedValue(value=last, conversion=-1, format_spec=None)
            | ast.BinOp(op=ast.Add() | ast.Div(), right=last)
            | ast.Call(func=ast.Name(id="Path"), args=[*_, last])
            | ast.Call(func=ast.Attribute(attr="Path" | "joinpath"), args=[*_, last])
        ):
            return _data_end(last, bound, ends)
        case _:
            return False


def _bound(nodes: list[ast.AST]) -> Bound:
    """Each name with every value that the script gives it; UNKNOWN is a value that the text does not show."""
    named = _named_literals(nodes)
    bound: Bound = {}
    room = MOST_ITEMS
    for node in nodes:
        match node:
            case ast.Assign(targets=targets, value=value):
                for target in targets:
                    _bind(target, value, bound)
            case ast.AugAssign(target=target, value=value):
                _bind(target, value, bound)
            case (
                ast.For(target=target, iter=source)
                | ast.comprehension(target=target, iter=source)
            ):
                items = _items(source, named)
                room -= len(items)
                if room < 0:
                    raise ValueError("more loop items than the reader follows")
                for value in items:
                    _bind(target, value, bound)
            case ast.withitem(optional_vars=ast.Name() as target):
                _bind(target, UNKNOWN, bound)
            case _:
                pass
    return bound


def _bind(target: ast.expr, value: ast.expr, bound: Bound) -> None:
    match target:
        case ast.Name(id=name):
            bound.setdefault(name, []).append(value)
        case ast.Tuple(elts=parts) | ast.List(elts=parts):
            given = value.elts if isinstance(value, ast.Tuple) else []
            if len(given) != len(parts):
                given = [UNKNOWN] * len(parts)
            for part, one in zip(parts, given, strict=True):
                _bind(part, one, bound)
        case _:
            pass


def _named_literals(nodes: list[ast.AST]) -> dict[str, ast.expr]:
    """Each name that holds one written tuple, dict, list or set for the whole script. No listed method changes a tuple or a dict; a list or a set counts only when the script does nothing but loop over its name or print it."""
    names = [node for node in nodes if isinstance(node, ast.Name)]
    stored = Counter(name.id for name in names if isinstance(name.ctx, ast.Store))
    read: list[ast.expr] = []
    for node in nodes:
        match node:
            case ast.For(iter=source) | ast.comprehension(iter=source):
                read.append(source)
            case ast.Call(func=ast.Name(id="print" | "len" | "sorted" | "enumerate")):
                read += node.args
            case _:
                pass
    kept = {id(node) for node in read}
    used = {
        name.id
        for name in names
        if isinstance(name.ctx, ast.Load) and id(name) not in kept
    }
    found = dict[str, ast.expr]()
    for node in nodes:
        match node:
            case ast.Assign(targets=[ast.Name(id=name)], value=value) if (
                stored[name] == 1
                and isinstance(value, (ast.Tuple, ast.Dict, ast.List, ast.Set))
                and (isinstance(value, (ast.Tuple, ast.Dict)) or name not in used)
            ):
                found[name] = value
            case _:
                pass
    return found


def _items(source: ast.expr, named: dict[str, ast.expr]) -> list[ast.expr]:
    """What a loop gets from a written tuple, dict, list or set, or from a name that holds one."""
    match source:
        case ast.Name(id=name) if name in named:
            return _items(named[name], {})
        case ast.Tuple(elts=parts) | ast.List(elts=parts) | ast.Set(elts=parts):
            return parts
        case ast.Dict(keys=keys):
            return [key or UNKNOWN for key in keys]
        case ast.Call(func=ast.Name(id="sorted"), args=[inner]):
            return _items(inner, named)
        case ast.Call(func=ast.Name(id="enumerate"), args=[inner, *_]):
            return [
                ast.Tuple([UNKNOWN, item], ast.Load()) for item in _items(inner, named)
            ]
        case ast.Call(func=ast.Attribute(value=inner, attr="items" | "keys" as part)):
            whole = named.get(inner.id) if isinstance(inner, ast.Name) else inner
            if isinstance(whole, ast.Dict):
                return [
                    ast.Tuple([key or UNKNOWN, value], ast.Load())
                    if part == "items"
                    else key or UNKNOWN
                    for key, value in zip(whole.keys, whole.values, strict=True)
                ]
        case _:
            pass
    return [UNKNOWN]
