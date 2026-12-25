"""Asks Vulture for the unused code of the files in a list, and tells it as JSON."""

import ast
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

TOOL, ROOT = sys.argv[1], Path(sys.argv[2])
sys.path.insert(0, TOOL)
sys.excepthook = lambda kind, error, _: print(f"{kind.__name__}: {error}", file=sys.stderr)

from vulture import core  # noqa: E402

# A comment switches nothing off.
core.noqa.parse_noqa = lambda _: defaultdict(set)

# These change what a function or a class is. Each other decorator can hand it to a framework, which then calls it.
PLAIN = {
    "abstractmethod",
    "cache",
    "cached_property",
    "classmethod",
    "contextmanager",
    "asynccontextmanager",
    "dataclass",
    "deprecated",
    "final",
    "lru_cache",
    "overload",
    "override",
    "property",
    "runtime_checkable",
    "staticmethod",
    "total_ordering",
    "wraps",
}
# A class with only these above it gets no call from another program.
OWN_BASES = {"ABC", "Enum", "Flag", "Generic", "IntEnum", "IntFlag", "NamedTuple", "Protocol", "StrEnum", "TypedDict", "object"}
# A program finds a class with one of these above it by its folder or by its kind.
FOUND_BASES = {"AppConfig", "BaseCommand", "Migration", "TestCase"}
# A program asks a module for these names.
FOUND_NAMES = {
    "app_name",
    "application",
    "handler400",
    "handler403",
    "handler404",
    "handler500",
    "pytest_plugins",
    "pytestmark",
    "urlpatterns",
}
# The functions that a cloud service starts, with the count of what it hands over.
STARTED = {("handler", 2), ("lambda_handler", 2), ("main", 1)}
LOWEST = 60
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)


def last_name(node):
    while isinstance(node, ast.Call | ast.Subscript):
        node = node.func if isinstance(node, ast.Call) else node.value
    if isinstance(node, ast.Attribute):
        return node.attr
    return node.id if isinstance(node, ast.Name) else ""


def is_handed_over(node):
    return any(last_name(one) not in PLAIN for one in node.decorator_list)


def is_setter(node):
    return any(
        isinstance(one, ast.Attribute) and one.attr in {"setter", "deleter"}
        for one in node.decorator_list
    )


def scan(paths):
    tool = core.Vulture()
    tool.scavenge([ROOT / path for path in paths])
    return tool.get_unused_code(min_confidence=LOWEST)


def main():
    asked = json.loads(Path(sys.argv[3]).read_text(encoding="utf-8"))
    tests = set(asked["tests"])
    trees, unread = {}, []
    for path in asked["files"]:
        try:
            trees[path] = ast.parse((ROOT / path).read_bytes())
        except (SyntaxError, ValueError, RecursionError) as error:
            unread.append({"file": path, "why": str(error)})
    classes = {
        node.name: [last_name(base) for base in node.bases]
        for tree in trees.values()
        for node in ast.walk(tree)
        if isinstance(node, ast.ClassDef)
    }

    def is_foreign(name, seen=()):
        """The class comes from a package, or a class above it does."""
        if name in OWN_BASES or name in seen:
            return False
        above = classes.get(name)
        return above is None or any(is_foreign(one, (*seen, name)) for one in above)

    def is_found(name, seen=()):
        if name in FOUND_BASES or name.endswith("TestCase"):
            return True
        above = () if name in seen else classes.get(name, ())
        return any(is_found(one, (*seen, name)) for one in above)

    # The names on these lines are used by another program: the first line, the last one, and the name or none for each.
    lines = defaultdict(list)
    private = {}
    for path, tree in trees.items():
        for node in ast.walk(tree):
            if isinstance(node, ast.ClassDef):
                if is_foreign(node.name):
                    lines[path].append((node.lineno + 1, node.end_lineno, None))
                if is_found(node.name):
                    lines[path].append((node.lineno, node.lineno, node.name))
            # What is written into another object can be read by the code that made it, as `mock.return_value`.
            if (
                isinstance(node, ast.Attribute)
                and isinstance(node.ctx, ast.Store)
                and not (isinstance(node.value, ast.Name) and node.value.id in {"self", "cls"})
            ):
                lines[path].append((node.lineno, node.lineno, node.attr))
            if not isinstance(node, (*FUNCTIONS, ast.ClassDef)):
                continue
            is_handed = is_handed_over(node) or is_setter(node)
            if is_handed:
                lines[path].append((node.lineno, node.lineno, node.name))
            if isinstance(node, FUNCTIONS):
                given = [*node.args.posonlyargs, *node.args.args, *node.args.kwonlyargs]
                is_test = path in tests and node.name.startswith("test")
                if is_handed or is_test:
                    lines[path] += [(one.lineno, one.lineno, one.arg) for one in given]
                if (node.name, len(given)) in STARTED and node in tree.body:
                    lines[path].append((node.lineno, node.lineno, node.name))
        if path not in tests:
            for node in tree.body:
                if (
                    isinstance(node, (*FUNCTIONS, ast.ClassDef))
                    and re.match("_(?!_)", node.name)
                    and not node.decorator_list
                ):
                    private[(path, node.name)] = node.lineno

    found = []
    unused = {}
    for item in scan(trees):
        try:
            path = item.filename.relative_to(ROOT).as_posix()
        except ValueError:
            continue
        unused.setdefault(path, set()).add(item.name)
        # Vulture starts at the decorator, which stands above the line of the function.
        is_used = any(
            name == item.name and item.first_lineno <= last and first <= item.last_lineno
            if name
            else first <= item.first_lineno <= last
            for first, last, name in lines[path]
        )
        is_plugin = path.endswith("conftest.py") and item.name.startswith("pytest_")
        # Python itself asks for a name such as `__getattr__`, also in a module.
        is_of_python = re.fullmatch("__.+__", item.name)
        is_asked = is_used or is_plugin or is_of_python or item.name in FOUND_NAMES
        if is_asked and item.typ not in {"import", "unreachable_code"}:
            continue
        found.append(
            {
                "file": path,
                "line": item.first_lineno,
                "rule": "unreachable-code" if item.typ == "unreachable_code" else f"unused-{item.typ}",
                "name": item.name,
            }
        )
    if private and tests:
        alone = {
            (item.filename.relative_to(ROOT).as_posix(), item.name)
            for item in scan(path for path in trees if path not in tests)
            if item.filename.is_relative_to(ROOT)
        }
        for (path, name), line in private.items():
            if (path, name) in alone and name not in unused.get(path, ()):
                found.append(
                    {"file": path, "line": line, "rule": "used-by-tests-only", "name": name}
                )
    # Such a text names what a program loads: `shop.pages.first`, `shop.app:serve`, `postgresql+psycopg://`.
    texts = {
        word
        for tree in trees.values()
        for node in ast.walk(tree)
        if isinstance(node, ast.Constant) and isinstance(node.value, str)
        for word in re.findall(r"[\w-]+(?:[.:][\w-]+)*", node.value if len(node.value) < 200 else "")
    }
    json.dump({"found": found, "unread": unread, "texts": sorted(texts)}, sys.stdout)


main()
