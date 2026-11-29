"""Module-qualified O(N) Python AST dead-code attribution and entry-point resolution."""

import ast
import os
import tomllib
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from comments import UNOWNED
from generated_marks import generated_sources
from plans import _is_test as is_test_path

DEAD_CODE_HEADER = "Dead Python code: delete private helpers used only by tests and empty Python source files."
DYNAMIC_ATTR_CALLS = frozenset({"getattr", "hasattr", "setattr", "delattr"})
SCOPE_NODES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
BRANCH_NODES = (
    ast.If,
    ast.Try,
    ast.TryStar,
    ast.Match,
    ast.For,
    ast.AsyncFor,
    ast.While,
)
PY_MANIFEST_NAMES = frozenset({"pyproject.toml", "setup.py", "setup.cfg"})


def _join_rel_dir(manifest_dir: str, rel_dir: str) -> str:
    base = PurePosixPath(manifest_dir) if manifest_dir else PurePosixPath(".")
    joined = os.path.normpath((base / rel_dir).as_posix())
    return "" if joined == "." else joined


def python_module_names(
    rel: str,
    manifest_dirs: set[str] | None = None,
    extra_roots: tuple[str, ...] = (),
) -> list[str]:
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
        owner = "/".join(parts[:src_at])
        if manifest_dirs is None or owner in manifest_dirs:
            names.append(".".join(parts[src_at + 1 :]))
    for root_dir in extra_roots:
        if not root_dir:
            continue
        root_parts = list(PurePosixPath(root_dir).parts)
        if len(parts) > len(root_parts) and parts[: len(root_parts)] == root_parts:
            names.append(".".join(parts[len(root_parts) :]))
    return list(dict.fromkeys(names))


@dataclass(frozen=True)
class PyLayout:
    index: dict[str, list[str]]
    file_set: set[str]
    manifest_dirs: tuple[str, ...]
    configured_roots: dict[str, tuple[str, ...]]


def _setuptools_roots(tool: dict[str, object]) -> list[str]:
    setuptools = tool.get("setuptools")
    if not isinstance(setuptools, dict):
        return []
    roots: list[str] = []
    packages = setuptools.get("packages")
    find = packages.get("find") if isinstance(packages, dict) else None
    where = find.get("where") if isinstance(find, dict) else None
    if isinstance(where, str):
        roots.append(where)
    elif isinstance(where, list):
        roots.extend(item for item in where if isinstance(item, str))
    pkg_dir = setuptools.get("package-dir")
    if isinstance(pkg_dir, dict) and isinstance(root_pkg := pkg_dir.get(""), str):
        roots.append(root_pkg)
    return roots


def _hatch_poetry_roots(tool: dict[str, object]) -> list[str]:
    roots: list[str] = []
    hatch = tool.get("hatch")
    build = hatch.get("build") if isinstance(hatch, dict) else None
    targets = build.get("targets") if isinstance(build, dict) else None
    wheel = targets.get("wheel") if isinstance(targets, dict) else None
    if isinstance(wheel, dict):
        pkgs = wheel.get("packages")
        if isinstance(pkgs, list):
            for item in pkgs:
                if isinstance(item, str) and item.strip("/"):
                    roots.append(PurePosixPath(item.strip("/")).parent.as_posix())
        sources = wheel.get("sources")
        if isinstance(sources, dict):
            roots.extend(
                k for k, v in sources.items() if isinstance(k, str) and v == ""
            )
    poetry = tool.get("poetry")
    poetry_pkgs = poetry.get("packages") if isinstance(poetry, dict) else None
    if isinstance(poetry_pkgs, list):
        for item in poetry_pkgs:
            if isinstance(item, dict):
                src = item.get("from", ".")
                if isinstance(src, str):
                    roots.append(src)
    return roots


def _configured_source_roots(
    data: dict[str, object], manifest_dir: str
) -> tuple[str, ...]:
    tool = data.get("tool")
    if not isinstance(tool, dict):
        return ()
    raw = [*_setuptools_roots(tool), *_hatch_poetry_roots(tool)]
    return tuple(dict.fromkeys(_join_rel_dir(manifest_dir, item) for item in raw))


def _manifest_dir_of(rel: str) -> str:
    parent = PurePosixPath(rel).parent.as_posix()
    return "" if parent == "." else parent


def _discover_manifests(
    root: Path, texts: dict[str, str] | None, repo_paths: list[str] | None
) -> tuple[set[str], list[tuple[str, str]]]:
    manifest_dirs: set[str] = {""}
    pyprojects: list[tuple[str, str]] = []
    if texts is not None:
        for name, content in texts.items():
            if name.startswith(UNOWNED):
                continue
            fname = PurePosixPath(name).name
            if fname in PY_MANIFEST_NAMES:
                manifest_dirs.add(_manifest_dir_of(name))
            if fname == "pyproject.toml":
                pyprojects.append((name, content))
        return manifest_dirs, pyprojects
    candidates = repo_paths if repo_paths is not None else list(PY_MANIFEST_NAMES)
    for name in candidates:
        if name.startswith(UNOWNED):
            continue
        fname = PurePosixPath(name).name
        if fname not in PY_MANIFEST_NAMES or not (root / name).is_file():
            continue
        manifest_dirs.add(_manifest_dir_of(name))
        if fname == "pyproject.toml":
            pyprojects.append((name, (root / name).read_text(errors="replace")))
    return manifest_dirs, pyprojects


def build_py_layout(
    root: Path,
    files: list[str],
    texts: dict[str, str] | None = None,
    repo_paths: list[str] | None = None,
) -> PyLayout:
    """Index Python modules with manifest-backed package roots and configured source dirs."""
    manifest_dirs, pyprojects = _discover_manifests(root, texts, repo_paths)
    configured_roots: dict[str, tuple[str, ...]] = {}
    all_configured: list[str] = []
    for manifest_rel, content in pyprojects:
        try:
            data = tomllib.loads(content)
        except tomllib.TOMLDecodeError:
            continue
        m_dir = _manifest_dir_of(manifest_rel)
        if roots := _configured_source_roots(data, m_dir):
            configured_roots[m_dir] = roots
            all_configured.extend(roots)
    extra = tuple(dict.fromkeys(all_configured))
    index: dict[str, list[str]] = {}
    ordered = sorted(
        (rel for rel in files if rel.endswith(".py")),
        key=lambda rel: (len(PurePosixPath(rel).parts), rel),
    )
    for rel in ordered:
        for mod in python_module_names(rel, manifest_dirs, extra):
            bucket = index.setdefault(mod, [])
            if rel not in bucket:
                bucket.append(rel)
    sorted_dirs = tuple(sorted(manifest_dirs, key=lambda d: (-len(d), d)))
    return PyLayout(
        index=index,
        file_set=set(ordered),
        manifest_dirs=sorted_dirs,
        configured_roots=configured_roots,
    )


def _lookup_in_roots(
    roots: tuple[str, ...] | list[str], mod_name: str, file_set: set[str]
) -> list[str]:
    rel_sub = PurePosixPath(*mod_name.split("."))
    hits: list[str] = []
    for base in roots:
        stem = (
            (PurePosixPath(base) / rel_sub).as_posix() if base else rel_sub.as_posix()
        )
        for candidate in (f"{stem}.py", f"{stem}/__init__.py"):
            if candidate in file_set and candidate not in hits:
                hits.append(candidate)
    return hits


def _enclosing_manifest_dir(caller_rel: str, manifest_dirs: tuple[str, ...]) -> str:
    for m_dir in manifest_dirs:
        if not m_dir or caller_rel.startswith(f"{m_dir}/"):
            return m_dir
    return ""


def resolve_py_targets(
    caller_rel: str, mod_name: str, layout: PyLayout
) -> tuple[str, ...]:
    """Resolve a dotted Python module against the caller's manifest source roots first."""
    m_dir = _enclosing_manifest_dir(caller_rel, layout.manifest_dirs)
    if (configured := layout.configured_roots.get(m_dir)) and (
        hits := _lookup_in_roots(configured, mod_name, layout.file_set)
    ):
        return tuple(hits)
    sub_dirs = (".", "src", "lib", ".hooks") if not m_dir else (".", "src", "lib")
    defaults = [_join_rel_dir(m_dir, sub) for sub in sub_dirs]
    if hits := _lookup_in_roots(defaults, mod_name, layout.file_set):
        return tuple(hits)
    return tuple(layout.index.get(mod_name, ()))


def _match_relative_parts(
    rel: str, target_parts: list[str], layout: PyLayout
) -> tuple[str, ...]:
    if not target_parts:
        return ()
    prefix = "/".join(target_parts)
    for hit in (f"{prefix}.py", f"{prefix}/__init__.py"):
        if hit in layout.file_set:
            return (hit,)
    return resolve_py_targets(rel, ".".join(target_parts), layout)


def resolve_python_relative(
    rel: str, level: int, module: str | None, layout: PyLayout
) -> tuple[str, ...]:
    """Resolve a relative Python import (`level > 0`) to tracked file path(s)."""
    parts = list(PurePosixPath(rel).parts[:-1])
    suffix = module.split(".") if module else []
    up = level - 1
    if up <= len(parts):
        base = parts[: len(parts) - up] if up else parts
        if hits := _match_relative_parts(rel, [*base, *suffix], layout):
            return hits
    stripped = parts[1:] if parts and parts[0] in {"src", "lib", ".hooks"} else parts
    if up > len(stripped):
        return ()
    base = stripped[: len(stripped) - up] if up else stripped
    return resolve_py_targets(rel, ".".join([*base, *suffix]), layout)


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


def _resolve_manifest_module(
    manifest_rel: str,
    mod_name: str,
    configured: tuple[str, ...],
    layout: PyLayout,
) -> str | None:
    m_dir = _manifest_dir_of(manifest_rel)
    roots = [*configured, m_dir, _join_rel_dir(m_dir, "src")]
    if hits := _lookup_in_roots(roots, mod_name, layout.file_set):
        return hits[0]
    hits_fallback = resolve_py_targets(manifest_rel, mod_name, layout)
    return hits_fallback[0] if hits_fallback else None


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
    layout: PyLayout,
    pairs: set[tuple[str, str]],
    modules: set[str],
) -> None:
    try:
        data = tomllib.loads(content)
    except tomllib.TOMLDecodeError:
        return
    configured = _configured_source_roots(data, _manifest_dir_of(manifest_rel))
    for spec in _manifest_entry_specs(data):
        clean = spec.split("[", 1)[0].strip()
        mod_name, has_colon, attr = clean.partition(":")
        mod_name = mod_name.strip()
        if not mod_name:
            continue
        target = _resolve_manifest_module(manifest_rel, mod_name, configured, layout)
        if not target:
            continue
        modules.add(target)
        if has_colon:
            symbol = attr.strip().split(".", 1)[0].strip()
            if symbol:
                pairs.add((target, symbol))


def declared_entry_points(
    root: Path,
    layout: PyLayout,
    texts: dict[str, str] | None = None,
    manifest_paths: list[str] | None = None,
) -> tuple[set[tuple[str, str]], set[str]]:
    """Return `(callable_pairs, entry_modules)` declared in tracked `pyproject.toml` files."""
    pairs: set[tuple[str, str]] = set()
    modules: set[str] = set()
    for manifest_rel, content in _load_manifest_texts(root, texts, manifest_paths):
        _collect_manifest_entries(manifest_rel, content, layout, pairs, modules)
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
    layout: PyLayout
    bucket: set[tuple[str, str]]


@dataclass(frozen=True)
class _ScopeEnv:
    mods: dict[str, set[str]]
    syms: dict[str, set[tuple[str, str]]]
    current_def: str | None = None


def _store_binding[T](
    table: dict[str, set[T]], key: str, values: tuple[T, ...], merge: bool
) -> None:
    if merge:
        table.setdefault(key, set()).update(values)
    else:
        table[key] = set(values)


def _bind_import_from(
    fctx: _FileContext, node: ast.ImportFrom, env: _ScopeEnv, merge: bool
) -> None:
    base_targets = (
        resolve_python_relative(fctx.caller_rel, node.level, node.module, fctx.layout)
        if node.level > 0
        else resolve_py_targets(fctx.caller_rel, node.module, fctx.layout)
        if node.module
        else ()
    )
    for alias in node.names:
        if alias.name == "*":
            continue
        local = alias.asname or alias.name
        sub_name = f"{node.module}.{alias.name}" if node.module else alias.name
        sub_targets = (
            resolve_python_relative(fctx.caller_rel, node.level, sub_name, fctx.layout)
            if node.level > 0
            else resolve_py_targets(fctx.caller_rel, sub_name, fctx.layout)
        )
        if sub_targets:
            _store_binding(env.mods, local, sub_targets, merge)
        if base_targets:
            pairs = tuple((target, alias.name) for target in base_targets)
            _store_binding(env.syms, local, pairs, merge)
            fctx.bucket.update(pairs)


def _bind_import_node(
    node: ast.Import | ast.ImportFrom,
    fctx: _FileContext,
    env: _ScopeEnv,
    merge: bool,
) -> None:
    if isinstance(node, ast.Import):
        for alias in node.names:
            if targets := resolve_py_targets(fctx.caller_rel, alias.name, fctx.layout):
                _store_binding(env.mods, alias.asname or alias.name, targets, merge)
        return
    _bind_import_from(fctx, node, env, merge)


def _prebind_scope_imports(
    stmts: list[ast.stmt], fctx: _FileContext, env: _ScopeEnv
) -> None:
    local_env = _ScopeEnv(mods={}, syms={}, current_def=env.current_def)
    stack: list[ast.AST] = list(reversed(stmts))
    while stack:
        node = stack.pop()
        if isinstance(node, SCOPE_NODES):
            continue
        if isinstance(node, ast.Import | ast.ImportFrom):
            _bind_import_node(node, fctx, local_env, merge=True)
            continue
        stack.extend(reversed(list(ast.iter_child_nodes(node))))
    for name, targets in local_env.mods.items():
        env.mods[name] = targets
    for name, pairs in local_env.syms.items():
        env.syms[name] = pairs


def _dynamic_attr_ref(
    node: ast.Call, imported_modules: dict[str, set[str]]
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
        _walk_node(stmt, fctx, env, in_branch=False)


def _walk_node(
    node: ast.AST, fctx: _FileContext, env: _ScopeEnv, in_branch: bool
) -> None:
    if isinstance(node, ast.Import | ast.ImportFrom):
        _bind_import_node(node, fctx, env, merge=in_branch)
        return
    if isinstance(node, SCOPE_NODES):
        for field, value in ast.iter_fields(node):
            if field == "body":
                continue
            for item in value if isinstance(value, list) else [value]:
                if isinstance(item, ast.AST):
                    _walk_node(item, fctx, env, in_branch)
        nested_env = _ScopeEnv(
            mods={k: set(v) for k, v in env.mods.items()},
            syms={k: set(v) for k, v in env.syms.items()},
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
    child_branch = in_branch or isinstance(node, BRANCH_NODES)
    for child in ast.iter_child_nodes(node):
        _walk_node(child, fctx, env, child_branch)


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
    layout = build_py_layout(root, active, texts=texts)
    entry_points, _ = declared_entry_points(root, layout, texts=texts)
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
            layout=layout,
            bucket=test_called if is_test else prod_called,
        )
        _walk_scope_body(tree.body, fctx, _ScopeEnv(mods={}, syms={}), prebind=True)
    helper_hits = [
        f"{name}:{line} defines private {symbol} used only in tests; delete it or move it to tests"
        for name, line, symbol in candidates
        if (name, symbol) not in prod_called and (name, symbol) in test_called
    ]
    return [*helper_hits, *empty_hits]
