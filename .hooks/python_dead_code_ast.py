"""Module-qualified O(N) Python AST dead-code attribution and entry-point resolution."""

import ast
import tomllib
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from comments import UNOWNED
from generated_marks import generated_sources
from plans import _is_test as is_test_path

DEAD_CODE_HEADER = "Dead Python code: delete private helpers used only by tests and empty Python source files."
DYNAMIC_ATTR_CALLS = frozenset({"getattr", "hasattr", "setattr", "delattr"})


def python_module_names(rel: str) -> list[str]:
    """Candidate importable dotted module names for a repository-relative Python path."""
    posix = PurePosixPath(rel)
    parts = list(posix.parts)
    if parts[-1] == "__init__.py":
        parts = parts[:-1]
    else:
        parts[-1] = posix.stem
    if not parts:
        return []
    names = [".".join(parts)]
    if len(parts) > 1 and parts[0] in {"src", "lib", ".hooks"}:
        names.append(".".join(parts[1:]))
    return names


def python_module_index(files: list[str]) -> dict[str, str]:
    """Map dotted Python module names to tracked repository-relative file paths."""
    index: dict[str, str] = {}
    for rel in files:
        if not rel.endswith(".py"):
            continue
        for mod in python_module_names(rel):
            index.setdefault(mod, rel)
    return index


def resolve_python_relative(
    rel: str, level: int, module: str | None, py_index: dict[str, str]
) -> str | None:
    """Resolve a relative Python import (`level > 0`) to a tracked file path."""
    parts = list(PurePosixPath(rel).parts[:-1])
    if parts and parts[0] in {"src", "lib", ".hooks"}:
        parts = parts[1:]
    up = level - 1
    if up > len(parts):
        return None
    base_parts = parts[: len(parts) - up] if up else parts
    target_parts = [*base_parts, *(module.split(".") if module else [])]
    return py_index.get(".".join(target_parts))


def _extract_spec_strings(table: object) -> list[str]:
    if not isinstance(table, dict):
        return []
    specs: list[str] = []
    for value in table.values():
        if isinstance(value, str):
            specs.append(value)
        elif isinstance(value, dict):
            callable_spec = value.get("callable")
            if isinstance(callable_spec, str):
                specs.append(callable_spec)
            else:
                specs.extend(v for v in value.values() if isinstance(v, str))
    return specs


def _manifest_entry_specs(data: dict[str, object]) -> list[str]:
    specs: list[str] = []
    project = data.get("project")
    if isinstance(project, dict):
        for key in ("scripts", "gui-scripts", "entry-points"):
            specs.extend(_extract_spec_strings(project.get(key)))
    tool = data.get("tool")
    poetry = tool.get("poetry") if isinstance(tool, dict) else None
    if isinstance(poetry, dict):
        for key in ("scripts", "plugins"):
            specs.extend(_extract_spec_strings(poetry.get(key)))
    return specs


def declared_entry_points(
    root: Path,
    py_index: dict[str, str],
    texts: dict[str, str] | None = None,
) -> set[tuple[str, str]]:
    """Declared `(file_path, top_level_symbol)` pairs from `pyproject.toml` scripts/entry-points."""
    manifests: list[tuple[str, str]] = []
    if texts is not None:
        for name, content in texts.items():
            if PurePosixPath(name).name == "pyproject.toml" and not name.startswith(
                UNOWNED
            ):
                manifests.append((name, content))
    else:
        top = root / "pyproject.toml"
        if top.is_file():
            manifests.append(("pyproject.toml", top.read_text(errors="replace")))
    pairs: set[tuple[str, str]] = set()
    for _name, content in manifests:
        try:
            data = tomllib.loads(content)
        except tomllib.TOMLDecodeError:
            continue
        for spec in _manifest_entry_specs(data):
            clean = spec.split("[", 1)[0].strip()
            if ":" not in clean:
                continue
            mod_name, _, attr = clean.partition(":")
            symbol = attr.strip().split(".", 1)[0].strip()
            target = py_index.get(mod_name.strip())
            if target and symbol:
                pairs.add((target, symbol))
    return pairs


def _is_dunder(name: str) -> bool:
    return len(name) > 4 and name.startswith("__") and name.endswith("__")


def without_module_docstring(body: list[ast.stmt]) -> list[ast.stmt]:
    if (
        body
        and isinstance(body[0], ast.Expr)
        and isinstance(body[0].value, ast.Constant)
        and isinstance(body[0].value.value, str)
    ):
        return body[1:]
    return body


def dotted_name(node: ast.expr) -> str | None:
    if isinstance(node, ast.Name):
        return node.id
    if isinstance(node, ast.Attribute):
        prefix = dotted_name(node.value)
        return f"{prefix}.{node.attr}" if prefix else None
    return None


def _bind_import_from(
    caller_rel: str,
    node: ast.ImportFrom,
    py_index: dict[str, str],
    imported_modules: dict[str, str],
    imported_symbols: dict[str, tuple[str, str]],
    bucket: set[tuple[str, str]],
) -> None:
    base_target = (
        resolve_python_relative(caller_rel, node.level, node.module, py_index)
        if node.level > 0
        else py_index.get(node.module)
        if node.module
        else None
    )
    for alias in node.names:
        if alias.name == "*":
            continue
        local = alias.asname or alias.name
        sub_name = f"{node.module}.{alias.name}" if node.module else alias.name
        sub_target = (
            resolve_python_relative(caller_rel, node.level, sub_name, py_index)
            if node.level > 0
            else py_index.get(sub_name)
        )
        if sub_target:
            imported_modules[local] = sub_target
        if base_target:
            imported_symbols[local] = (base_target, alias.name)
            bucket.add((base_target, alias.name))


def _file_import_bindings(
    caller_rel: str,
    tree: ast.Module,
    py_index: dict[str, str],
    bucket: set[tuple[str, str]],
) -> tuple[dict[str, str], dict[str, tuple[str, str]]]:
    imported_modules: dict[str, str] = {}
    imported_symbols: dict[str, tuple[str, str]] = {}
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                if target := py_index.get(alias.name):
                    imported_modules[alias.asname or alias.name] = target
        elif isinstance(node, ast.ImportFrom):
            _bind_import_from(
                caller_rel, node, py_index, imported_modules, imported_symbols, bucket
            )
    return imported_modules, imported_symbols


def _dynamic_attr_ref(
    node: ast.Call, imported_modules: dict[str, str]
) -> tuple[str, str] | None:
    if (
        isinstance(node.func, ast.Name)
        and node.func.id in DYNAMIC_ATTR_CALLS
        and len(node.args) >= 2
        and isinstance(node.args[1], ast.Constant)
        and isinstance(node.args[1].value, str)
        and (dotted := dotted_name(node.args[0]))
        and (target := imported_modules.get(dotted))
    ):
        return (target, node.args[1].value)
    return None


@dataclass(frozen=True)
class _RefWalkCtx:
    caller_rel: str
    is_test: bool
    own_defs: dict[int, str]
    own_names: set[str]
    imported_modules: dict[str, str]
    imported_symbols: dict[str, tuple[str, str]]
    bucket: set[tuple[str, str]]


def _record_node_ref(node: ast.AST, ctx: _RefWalkCtx, current_def: str | None) -> None:
    if isinstance(node, ast.Name):
        if pair := ctx.imported_symbols.get(node.id):
            ctx.bucket.add(pair)
        elif not ctx.is_test and node.id in ctx.own_names and node.id != current_def:
            ctx.bucket.add((ctx.caller_rel, node.id))
    elif isinstance(node, ast.Attribute):
        if (dotted := dotted_name(node.value)) and (
            target := ctx.imported_modules.get(dotted)
        ):
            ctx.bucket.add((target, node.attr))
    elif (
        not ctx.is_test
        and isinstance(node, ast.Constant)
        and isinstance(node.value, str)
        and node.value in ctx.own_names
        and node.value != current_def
    ):
        ctx.bucket.add((ctx.caller_rel, node.value))
    elif isinstance(node, ast.Call) and (
        dyn := _dynamic_attr_ref(node, ctx.imported_modules)
    ):
        ctx.bucket.add(dyn)


def _walk_qualified_refs(
    node: ast.AST, ctx: _RefWalkCtx, current_def: str | None
) -> None:
    _record_node_ref(node, ctx, current_def)
    for child in ast.iter_child_nodes(node):
        _walk_qualified_refs(child, ctx, ctx.own_defs.get(id(child), current_def))


def _collect_candidates(
    parsed: dict[str, ast.Module],
    entry_points: set[tuple[str, str]],
) -> tuple[
    list[tuple[str, int, str]],
    dict[str, dict[int, str]],
    dict[str, set[str]],
    list[str],
]:
    candidates: list[tuple[str, int, str]] = []
    own_defs_by_file: dict[str, dict[int, str]] = {}
    own_names_by_file: dict[str, set[str]] = {}
    empty_hits: list[str] = []
    for name, tree in parsed.items():
        path = PurePosixPath(name)
        is_test = is_test_path(path)
        if (
            path.name != "__init__.py"
            and not (is_test and "fixtures" in path.parts)
            and not without_module_docstring(tree.body)
        ):
            empty_hits.append(
                f"{name}:1 is an empty Python source file with no statements"
            )
        if is_test:
            continue
        own_defs: dict[int, str] = {}
        own_names: set[str] = set()
        for stmt in tree.body:
            if (
                isinstance(stmt, ast.FunctionDef | ast.AsyncFunctionDef | ast.ClassDef)
                and stmt.name.startswith("_")
                and not _is_dunder(stmt.name)
                and not stmt.decorator_list
                and (name, stmt.name) not in entry_points
            ):
                own_defs[id(stmt)] = stmt.name
                own_names.add(stmt.name)
                candidates.append((name, stmt.lineno, stmt.name))
        own_defs_by_file[name] = own_defs
        own_names_by_file[name] = own_names
    return candidates, own_defs_by_file, own_names_by_file, empty_hits


def dead_code_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Single-pass O(N) module-qualified AST scan for test-only private helpers and empty Python files."""
    py_files = sorted(
        name for name in texts if name.endswith(".py") and not name.startswith(UNOWNED)
    )
    if not py_files:
        return []
    skipped = generated_sources(root, py_files)
    active = [name for name in py_files if name not in skipped]
    parsed: dict[str, ast.Module] = {}
    for name in active:
        try:
            parsed[name] = ast.parse(texts[name])
        except SyntaxError:
            continue
    py_index = python_module_index(active)
    entry_points = declared_entry_points(root, py_index, texts)
    candidates, own_defs_by_file, own_names_by_file, empty_hits = _collect_candidates(
        parsed, entry_points
    )
    prod_called: set[tuple[str, str]] = set()
    test_called: set[tuple[str, str]] = set()
    for name, tree in parsed.items():
        is_test = is_test_path(PurePosixPath(name))
        bucket = test_called if is_test else prod_called
        imported_modules, imported_symbols = _file_import_bindings(
            name, tree, py_index, bucket
        )
        ctx = _RefWalkCtx(
            caller_rel=name,
            is_test=is_test,
            own_defs=own_defs_by_file.get(name, {}),
            own_names=own_names_by_file.get(name, set()),
            imported_modules=imported_modules,
            imported_symbols=imported_symbols,
            bucket=bucket,
        )
        _walk_qualified_refs(tree, ctx, None)
    helper_hits = [
        f"{name}:{line} defines private {symbol} used only in tests; delete it or move it to tests"
        for name, line, symbol in candidates
        if (name, symbol) not in prod_called and (name, symbol) in test_called
    ]
    return [*helper_hits, *empty_hits]
