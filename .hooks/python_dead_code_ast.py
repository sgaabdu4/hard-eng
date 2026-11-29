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
SCOPE_NODES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)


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
    if "src" in parts[1:-1]:
        src_at = parts.index("src")
        names.append(".".join(parts[src_at + 1 :]))
    return list(dict.fromkeys(names))


def _module_root(rel: str) -> str:
    parts = PurePosixPath(rel).parts[:-1]
    if "src" in parts:
        return "/".join(parts[: parts.index("src")])
    return ""


def python_module_index(files: list[str]) -> dict[str, list[str]]:
    """Map dotted Python module names to tracked file paths, shallowest first."""
    index: dict[str, list[str]] = {}
    ordered = sorted(
        (rel for rel in files if rel.endswith(".py")),
        key=lambda rel: (len(PurePosixPath(rel).parts), rel),
    )
    for rel in ordered:
        for mod in python_module_names(rel):
            bucket = index.setdefault(mod, [])
            if rel not in bucket:
                bucket.append(rel)
    return index


def resolve_py_targets(
    caller_rel: str, mod_name: str, py_index: dict[str, list[str]]
) -> tuple[str, ...]:
    """Resolve a dotted Python module name against the caller's package root, else all matches."""
    candidates = py_index.get(mod_name)
    if not candidates:
        return ()
    if len(candidates) == 1:
        return (candidates[0],)
    rooted = [(c, _module_root(c)) for c in candidates]
    enclosed = [(c, r) for c, r in rooted if r and caller_rel.startswith(f"{r}/")]
    if enclosed:
        deepest = max(len(r) for _, r in enclosed)
        return tuple(c for c, r in enclosed if len(r) == deepest)
    top_level = tuple(c for c, r in rooted if not r)
    return top_level if top_level else tuple(candidates)


def _match_relative_parts(
    rel: str,
    target_parts: list[str],
    py_index: dict[str, list[str]],
    file_set: set[str] | None,
) -> tuple[str, ...]:
    if not target_parts:
        return ()
    if file_set is not None:
        prefix = "/".join(target_parts)
        for hit in (f"{prefix}.py", f"{prefix}/__init__.py"):
            if hit in file_set:
                return (hit,)
    return resolve_py_targets(rel, ".".join(target_parts), py_index)


def resolve_python_relative(
    rel: str,
    level: int,
    module: str | None,
    py_index: dict[str, list[str]],
    file_set: set[str] | None = None,
) -> tuple[str, ...]:
    """Resolve a relative Python import (`level > 0`) to tracked file path(s)."""
    parts = list(PurePosixPath(rel).parts[:-1])
    suffix = module.split(".") if module else []
    up = level - 1
    if up <= len(parts):
        base = parts[: len(parts) - up] if up else parts
        if hits := _match_relative_parts(rel, [*base, *suffix], py_index, file_set):
            return hits
    stripped = parts[1:] if parts and parts[0] in {"src", "lib", ".hooks"} else parts
    if up > len(stripped):
        return ()
    base = stripped[: len(stripped) - up] if up else stripped
    return resolve_py_targets(rel, ".".join([*base, *suffix]), py_index)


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


def _setuptools_where_dirs(data: dict[str, object]) -> list[str]:
    tool = data.get("tool")
    setuptools = tool.get("setuptools") if isinstance(tool, dict) else None
    packages = setuptools.get("packages") if isinstance(setuptools, dict) else None
    find = packages.get("find") if isinstance(packages, dict) else None
    where = find.get("where") if isinstance(find, dict) else None
    if isinstance(where, str):
        return [where]
    if isinstance(where, list):
        return [item for item in where if isinstance(item, str)]
    return []


def _resolve_manifest_module(
    manifest_rel: str,
    mod_name: str,
    where_dirs: list[str],
    file_set: set[str],
    py_index: dict[str, list[str]],
) -> str | None:
    parent = PurePosixPath(manifest_rel).parent
    rel_sub = PurePosixPath(*mod_name.split("."))
    roots = [*(parent / w for w in where_dirs), parent, parent / "src"]
    for base in roots:
        stem = (base / rel_sub).as_posix().removeprefix("./")
        for candidate in (f"{stem}.py", f"{stem}/__init__.py"):
            if candidate in file_set:
                return candidate
    hits = resolve_py_targets(manifest_rel, mod_name, py_index)
    return hits[0] if hits else None


def _load_manifest_texts(
    root: Path, texts: dict[str, str] | None, manifest_paths: list[str] | None
) -> list[tuple[str, str]]:
    if texts is not None:
        return [
            (name, content)
            for name, content in texts.items()
            if PurePosixPath(name).name == "pyproject.toml"
            and not name.startswith(UNOWNED)
        ]
    names = (
        manifest_paths
        if manifest_paths is not None
        else (["pyproject.toml"] if (root / "pyproject.toml").is_file() else [])
    )
    return [
        (name, (root / name).read_text(errors="replace"))
        for name in names
        if (root / name).is_file()
    ]


def _collect_manifest_entries(
    manifest_rel: str,
    content: str,
    file_set: set[str],
    py_index: dict[str, list[str]],
    pairs: set[tuple[str, str]],
    modules: set[str],
) -> None:
    try:
        data = tomllib.loads(content)
    except tomllib.TOMLDecodeError:
        return
    where_dirs = _setuptools_where_dirs(data)
    for spec in _manifest_entry_specs(data):
        clean = spec.split("[", 1)[0].strip()
        mod_name, has_colon, attr = clean.partition(":")
        mod_name = mod_name.strip()
        if not mod_name:
            continue
        target = _resolve_manifest_module(
            manifest_rel, mod_name, where_dirs, file_set, py_index
        )
        if not target:
            continue
        modules.add(target)
        if has_colon:
            symbol = attr.strip().split(".", 1)[0].strip()
            if symbol:
                pairs.add((target, symbol))


def declared_entry_points(
    root: Path,
    py_index: dict[str, list[str]],
    files: list[str],
    texts: dict[str, str] | None = None,
    manifest_paths: list[str] | None = None,
) -> tuple[set[tuple[str, str]], set[str]]:
    """Return `(callable_pairs, entry_modules)` declared in tracked `pyproject.toml` files."""
    file_set = set(files)
    pairs: set[tuple[str, str]] = set()
    modules: set[str] = set()
    for manifest_rel, content in _load_manifest_texts(root, texts, manifest_paths):
        _collect_manifest_entries(
            manifest_rel, content, file_set, py_index, pairs, modules
        )
    return pairs, modules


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


@dataclass(frozen=True)
class _FileContext:
    caller_rel: str
    is_test: bool
    own_defs: dict[int, str]
    own_names: set[str]
    py_index: dict[str, list[str]]
    file_set: set[str]
    bucket: set[tuple[str, str]]


@dataclass(frozen=True)
class _ScopeEnv:
    mods: dict[str, tuple[str, ...]]
    syms: dict[str, tuple[tuple[str, str], ...]]
    current_def: str | None = None


def _bind_import_from(fctx: _FileContext, node: ast.ImportFrom, env: _ScopeEnv) -> None:
    base_targets = (
        resolve_python_relative(
            fctx.caller_rel, node.level, node.module, fctx.py_index, fctx.file_set
        )
        if node.level > 0
        else resolve_py_targets(fctx.caller_rel, node.module, fctx.py_index)
        if node.module
        else ()
    )
    for alias in node.names:
        if alias.name == "*":
            continue
        local = alias.asname or alias.name
        sub_name = f"{node.module}.{alias.name}" if node.module else alias.name
        sub_targets = (
            resolve_python_relative(
                fctx.caller_rel, node.level, sub_name, fctx.py_index, fctx.file_set
            )
            if node.level > 0
            else resolve_py_targets(fctx.caller_rel, sub_name, fctx.py_index)
        )
        if sub_targets:
            env.mods[local] = sub_targets
        if base_targets:
            pairs = tuple((target, alias.name) for target in base_targets)
            env.syms[local] = pairs
            fctx.bucket.update(pairs)


def _bind_import_node(
    node: ast.Import | ast.ImportFrom, fctx: _FileContext, env: _ScopeEnv
) -> None:
    if isinstance(node, ast.Import):
        for alias in node.names:
            if targets := resolve_py_targets(
                fctx.caller_rel, alias.name, fctx.py_index
            ):
                env.mods[alias.asname or alias.name] = targets
        return
    _bind_import_from(fctx, node, env)


def _prebind_scope_imports(
    stmts: list[ast.stmt], fctx: _FileContext, env: _ScopeEnv
) -> None:
    stack: list[ast.AST] = list(reversed(stmts))
    while stack:
        node = stack.pop()
        if isinstance(node, SCOPE_NODES):
            continue
        if isinstance(node, ast.Import | ast.ImportFrom):
            _bind_import_node(node, fctx, env)
            continue
        stack.extend(reversed(list(ast.iter_child_nodes(node))))


def _dynamic_attr_ref(
    node: ast.Call, imported_modules: dict[str, tuple[str, ...]]
) -> list[tuple[str, str]]:
    if (
        isinstance(node.func, ast.Name)
        and node.func.id in DYNAMIC_ATTR_CALLS
        and len(node.args) >= 2
        and isinstance(node.args[1], ast.Constant)
        and isinstance(node.args[1].value, str)
        and (dotted := dotted_name(node.args[0]))
        and (targets := imported_modules.get(dotted))
    ):
        return [(target, node.args[1].value) for target in targets]
    return []


def _record_node_ref(node: ast.AST, fctx: _FileContext, env: _ScopeEnv) -> None:
    if isinstance(node, ast.Name):
        if pairs := env.syms.get(node.id):
            fctx.bucket.update(pairs)
        elif (
            not fctx.is_test
            and node.id in fctx.own_names
            and node.id != env.current_def
        ):
            fctx.bucket.add((fctx.caller_rel, node.id))
    elif isinstance(node, ast.Attribute):
        if (dotted := dotted_name(node.value)) and (targets := env.mods.get(dotted)):
            fctx.bucket.update((target, node.attr) for target in targets)
    elif (
        not fctx.is_test
        and isinstance(node, ast.Constant)
        and isinstance(node.value, str)
        and node.value in fctx.own_names
        and node.value != env.current_def
    ):
        fctx.bucket.add((fctx.caller_rel, node.value))
    elif isinstance(node, ast.Call) and (dyn := _dynamic_attr_ref(node, env.mods)):
        fctx.bucket.update(dyn)


def _walk_scope_body(
    stmts: list[ast.stmt],
    fctx: _FileContext,
    env: _ScopeEnv,
    prebind: bool = False,
) -> None:
    if prebind:
        _prebind_scope_imports(stmts, fctx, env)
    for stmt in stmts:
        _walk_node(stmt, fctx, env)


def _walk_node(node: ast.AST, fctx: _FileContext, env: _ScopeEnv) -> None:
    if isinstance(node, ast.Import | ast.ImportFrom):
        _bind_import_node(node, fctx, env)
        return
    if isinstance(node, SCOPE_NODES):
        for field, value in ast.iter_fields(node):
            if field == "body":
                continue
            for item in value if isinstance(value, list) else [value]:
                if isinstance(item, ast.AST):
                    _walk_node(item, fctx, env)
        nested_env = _ScopeEnv(
            mods=dict(env.mods),
            syms=dict(env.syms),
            current_def=fctx.own_defs.get(id(node), env.current_def),
        )
        _walk_scope_body(
            node.body,
            fctx,
            nested_env,
            prebind=isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef),
        )
        return
    _record_node_ref(node, fctx, env)
    for child in ast.iter_child_nodes(node):
        _walk_node(child, fctx, env)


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
                isinstance(stmt, SCOPE_NODES)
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
    file_set = set(active)
    entry_points, _ = declared_entry_points(root, py_index, active, texts)
    candidates, own_defs_by_file, own_names_by_file, empty_hits = _collect_candidates(
        parsed, entry_points
    )
    prod_called: set[tuple[str, str]] = set()
    test_called: set[tuple[str, str]] = set()
    for name, tree in parsed.items():
        is_test = is_test_path(PurePosixPath(name))
        fctx = _FileContext(
            caller_rel=name,
            is_test=is_test,
            own_defs=own_defs_by_file.get(name, {}),
            own_names=own_names_by_file.get(name, set()),
            py_index=py_index,
            file_set=file_set,
            bucket=test_called if is_test else prod_called,
        )
        _walk_scope_body(tree.body, fctx, _ScopeEnv(mods={}, syms={}), prebind=True)
    helper_hits = [
        f"{name}:{line} defines private {symbol} used only in tests; delete it or move it to tests"
        for name, line, symbol in candidates
        if (name, symbol) not in prod_called and (name, symbol) in test_called
    ]
    return [*helper_hits, *empty_hits]
