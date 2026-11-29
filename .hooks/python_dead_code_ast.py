"""Module-qualified O(N) Python AST dead-code attribution and entry-point resolution."""

import ast
import os
import tomllib
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from comments import UNOWNED
from generated_marks import generated_sources
from plans import _is_test as is_test_path

DEAD_CODE_HEADER = "Dead Python code: delete private helpers used only by tests and empty Python source files."
DYNAMIC_ATTR_CALLS = frozenset({"getattr", "hasattr", "setattr", "delattr"})
SCOPE_NODES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
PY_MANIFEST_NAMES = frozenset({"pyproject.toml", "setup.py", "setup.cfg"})
PY_PACKAGING_TOOLS = frozenset(
    {"setuptools", "hatch", "poetry", "flit", "pdm", "maturin"}
)


def ancestor_dirs(rel: str) -> Iterator[str]:
    """Yield repository-relative parent directories from deepest to root `""` in O(depth)."""
    cur = PurePosixPath(rel).parent
    while True:
        text = cur.as_posix()
        yield "" if text == "." else text
        if text == ".":
            break
        cur = cur.parent


def _join_rel_dir(manifest_dir: str, rel_dir: str) -> str:
    base = PurePosixPath(manifest_dir) if manifest_dir else PurePosixPath(".")
    joined = os.path.normpath((base / rel_dir).as_posix())
    return "" if joined == "." else joined


def _manifest_dir_of(rel: str) -> str:
    parent = PurePosixPath(rel).parent.as_posix()
    return "" if parent == "." else parent


def _add_pkg_map(mapping: dict[str, list[str]], pkg_name: str, target_dir: str) -> None:
    clean = pkg_name.strip(".")
    if not clean:
        return
    bucket = mapping.setdefault(clean, [])
    if target_dir not in bucket:
        bucket.append(target_dir)


def _is_packaging_pyproject(data: dict[str, object]) -> bool:
    if isinstance(data.get("project"), dict) or isinstance(
        data.get("build-system"), dict
    ):
        return True
    tool = data.get("tool")
    return isinstance(tool, dict) and any(
        isinstance(tool.get(key), dict) for key in PY_PACKAGING_TOOLS
    )


def _setuptools_manifest(
    tool: dict[str, object],
    m_dir: str,
    explicit: dict[str, list[str]],
    roots: list[str],
) -> None:
    setuptools = tool.get("setuptools")
    if not isinstance(setuptools, dict):
        return
    pkg_dir: dict[str, str] = {}
    raw_pkg_dir = setuptools.get("package-dir")
    if isinstance(raw_pkg_dir, dict):
        for key, val in raw_pkg_dir.items():
            if not isinstance(key, str) or not isinstance(val, str):
                continue
            pkg_dir[key] = val
            if not key:
                roots.append(_join_rel_dir(m_dir, val))
            else:
                _add_pkg_map(explicit, key, _join_rel_dir(m_dir, val))
    packages = setuptools.get("packages")
    if isinstance(packages, list):
        default_base = pkg_dir.get("", "")
        for item in packages:
            if not isinstance(item, str) or not item.strip() or item in pkg_dir:
                continue
            sub = item.replace(".", "/")
            rel = f"{default_base}/{sub}" if default_base else sub
            _add_pkg_map(explicit, item, _join_rel_dir(m_dir, rel))
    elif isinstance(packages, dict):
        find = packages.get("find")
        where = find.get("where") if isinstance(find, dict) else None
        items = (
            [where]
            if isinstance(where, str)
            else where
            if isinstance(where, list)
            else []
        )
        roots.extend(_join_rel_dir(m_dir, w) for w in items if isinstance(w, str))


def _hatch_target_name(clean_pkg: str, sources: dict[str, str]) -> str:
    for src_prefix, dest in sorted(sources.items(), key=lambda kv: -len(kv[0])):
        trimmed = src_prefix.strip("/")
        if clean_pkg == trimmed:
            return dest.strip("/").replace("/", ".") or PurePosixPath(clean_pkg).name
        if trimmed and clean_pkg.startswith(f"{trimmed}/"):
            tail = clean_pkg[len(trimmed) + 1 :]
            joined = f"{dest.strip('/')}/{tail}" if dest.strip("/") else tail
            return joined.replace("/", ".")
    return PurePosixPath(clean_pkg).name


def _hatch_sources_map(raw_sources: object) -> dict[str, str]:
    if isinstance(raw_sources, dict):
        return {
            k: v
            for k, v in raw_sources.items()
            if isinstance(k, str) and isinstance(v, str)
        }
    if isinstance(raw_sources, list):
        return {item: "" for item in raw_sources if isinstance(item, str)}
    return {}


def _hatch_manifest(
    tool: dict[str, object],
    m_dir: str,
    explicit: dict[str, list[str]],
    roots: list[str],
) -> None:
    hatch = tool.get("hatch")
    build = hatch.get("build") if isinstance(hatch, dict) else None
    targets = build.get("targets") if isinstance(build, dict) else None
    wheel = targets.get("wheel") if isinstance(targets, dict) else None
    if not isinstance(wheel, dict):
        return
    sources = _hatch_sources_map(wheel.get("sources"))
    pkgs = wheel.get("packages")
    if isinstance(pkgs, list):
        for item in pkgs:
            if not isinstance(item, str) or not item.strip("/"):
                continue
            clean = item.strip("/")
            pkg_name = _hatch_target_name(clean, sources)
            _add_pkg_map(explicit, pkg_name, _join_rel_dir(m_dir, clean))
    elif sources:
        roots.extend(_join_rel_dir(m_dir, k) for k, v in sources.items() if not v)


def _poetry_manifest(
    tool: dict[str, object],
    m_dir: str,
    explicit: dict[str, list[str]],
    roots: list[str],
) -> None:
    poetry = tool.get("poetry")
    pkgs = poetry.get("packages") if isinstance(poetry, dict) else None
    if not isinstance(pkgs, list):
        return
    for item in pkgs:
        if not isinstance(item, dict):
            continue
        inc = item.get("include")
        raw_from = item.get("from", ".")
        if not isinstance(inc, str) or not isinstance(raw_from, str):
            continue
        if "*" in inc or "?" in inc:
            roots.append(_join_rel_dir(m_dir, raw_from))
            continue
        clean = inc.strip("/").removesuffix(".py")
        if not clean:
            continue
        rel = f"{raw_from}/{clean}" if raw_from not in ("", ".") else clean
        to_prefix = item.get("to")
        pkg_name = clean.replace("/", ".")
        if isinstance(to_prefix, str) and to_prefix.strip("/"):
            pkg_name = f"{to_prefix.strip('/').replace('/', '.')}.{pkg_name}"
        _add_pkg_map(explicit, pkg_name, _join_rel_dir(m_dir, rel))


@dataclass(frozen=True)
class _PkgManifest:
    manifest_dir: str
    explicit_packages: dict[str, tuple[str, ...]]
    dir_to_pkg: dict[str, tuple[str, ...]]
    search_roots: tuple[str, ...]
    search_root_set: frozenset[str]


def _default_roots_for(m_dir: str) -> tuple[str, ...]:
    subs = (".", "src", "lib", ".hooks") if not m_dir else (".", "src", "lib")
    return tuple(dict.fromkeys(_join_rel_dir(m_dir, sub) for sub in subs))


def _build_manifest(m_dir: str, data: dict[str, object] | None = None) -> _PkgManifest:
    explicit: dict[str, list[str]] = {}
    roots: list[str] = []
    tool = data.get("tool") if isinstance(data, dict) else None
    if isinstance(tool, dict):
        _setuptools_manifest(tool, m_dir, explicit, roots)
        _hatch_manifest(tool, m_dir, explicit, roots)
        _poetry_manifest(tool, m_dir, explicit, roots)
    rev: dict[str, list[str]] = {}
    for pkg_name, dirs in explicit.items():
        for target_dir in dirs:
            bucket = rev.setdefault(target_dir, [])
            if pkg_name not in bucket:
                bucket.append(pkg_name)
    unique_roots = tuple(dict.fromkeys(roots))
    return _PkgManifest(
        manifest_dir=m_dir,
        explicit_packages={k: tuple(v) for k, v in explicit.items()},
        dir_to_pkg={k: tuple(v) for k, v in rev.items()},
        search_roots=unique_roots,
        search_root_set=frozenset(unique_roots),
    )


def _py_module_parts(rel: str) -> list[str]:
    posix = PurePosixPath(rel)
    parts = list(posix.parts)
    if parts[-1] == "__init__.py":
        return parts[:-1]
    parts[-1] = posix.stem
    return parts


def python_module_names(rel: str) -> list[str]:
    """Candidate importable dotted module names for a repository-relative Python path."""
    parts = _py_module_parts(rel)
    if not parts:
        return []
    names = [".".join(parts)]
    if len(parts) > 1 and parts[0] in {"src", "lib", ".hooks"}:
        names.append(".".join(parts[1:]))
    return list(dict.fromkeys(names))


def _file_module_names(rel: str, manifest: _PkgManifest) -> list[str]:
    """Compute importable dotted module names for `rel` from its owning manifest in O(depth)."""
    parts = _py_module_parts(rel)
    if not parts:
        return []
    names = [".".join(parts)]
    full_stem = "/".join(parts)
    if pkgs := manifest.dir_to_pkg.get(full_stem):
        names.extend(pkgs)
    has_configured = bool(manifest.explicit_packages or manifest.search_roots)
    root_set = (
        manifest.search_root_set
        if has_configured
        else frozenset(_default_roots_for(manifest.manifest_dir))
    )
    for idx in range(1, len(parts)):
        prefix_dir = "/".join(parts[:idx])
        tail = ".".join(parts[idx:])
        if pkgs := manifest.dir_to_pkg.get(prefix_dir):
            names.extend(f"{pkg}.{tail}" for pkg in pkgs)
        if prefix_dir in root_set:
            names.append(tail)
    return list(dict.fromkeys(names))


@dataclass(frozen=True)
class PyLayout:
    index: dict[str, list[str]]
    file_set: set[str]
    manifests: dict[str, _PkgManifest]


def _read_manifest_files(
    root: Path, texts: dict[str, str] | None, repo_paths: list[str] | None
) -> tuple[set[str], list[tuple[str, str]]]:
    setup_dirs: set[str] = set()
    pyprojects: list[tuple[str, str]] = []
    if texts is not None:
        for name, content in texts.items():
            if name.startswith(UNOWNED):
                continue
            fname = PurePosixPath(name).name
            if fname in {"setup.py", "setup.cfg"}:
                setup_dirs.add(_manifest_dir_of(name))
            elif fname == "pyproject.toml":
                pyprojects.append((name, content))
        return setup_dirs, pyprojects
    candidates = repo_paths if repo_paths is not None else list(PY_MANIFEST_NAMES)
    for name in candidates:
        if name.startswith(UNOWNED):
            continue
        fname = PurePosixPath(name).name
        if fname not in PY_MANIFEST_NAMES or not (root / name).is_file():
            continue
        if fname == "pyproject.toml":
            pyprojects.append((name, (root / name).read_text(errors="replace")))
        else:
            setup_dirs.add(_manifest_dir_of(name))
    return setup_dirs, pyprojects


def _enclosing_manifest(rel: str, manifests: dict[str, _PkgManifest]) -> _PkgManifest:
    for anc in ancestor_dirs(rel):
        if found := manifests.get(anc):
            return found
    return manifests[""]


def build_py_layout(
    root: Path,
    files: list[str],
    texts: dict[str, str] | None = None,
    repo_paths: list[str] | None = None,
) -> PyLayout:
    """Index Python modules in O(N) time with manifest-backed O(depth) package lookup."""
    setup_dirs, pyprojects = _read_manifest_files(root, texts, repo_paths)
    manifests: dict[str, _PkgManifest] = {
        m_dir: _build_manifest(m_dir) for m_dir in setup_dirs
    }
    for manifest_rel, content in pyprojects:
        try:
            data = tomllib.loads(content)
        except tomllib.TOMLDecodeError:
            continue
        if not _is_packaging_pyproject(data):
            continue
        m_dir = _manifest_dir_of(manifest_rel)
        manifests[m_dir] = _build_manifest(m_dir, data)
    manifests.setdefault("", _build_manifest(""))
    index: dict[str, list[str]] = {}
    ordered = sorted(
        (rel for rel in files if rel.endswith(".py")),
        key=lambda rel: (len(PurePosixPath(rel).parts), rel),
    )
    for rel in ordered:
        owner = _enclosing_manifest(rel, manifests)
        for mod in _file_module_names(rel, owner):
            bucket = index.setdefault(mod, [])
            if rel not in bucket:
                bucket.append(rel)
    return PyLayout(index=index, file_set=set(ordered), manifests=manifests)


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


def _lookup_explicit_packages(
    manifest: _PkgManifest, mod_name: str, file_set: set[str]
) -> list[str]:
    if not manifest.explicit_packages:
        return []
    parts = mod_name.split(".")
    hits: list[str] = []
    for size in range(len(parts), 0, -1):
        prefix_key = ".".join(parts[:size])
        dirs = manifest.explicit_packages.get(prefix_key)
        if not dirs:
            continue
        tail = parts[size:]
        for base in dirs:
            stem = "/".join([base, *tail]) if base else "/".join(tail)
            if not stem:
                continue
            for candidate in (f"{stem}.py", f"{stem}/__init__.py"):
                if candidate in file_set and candidate not in hits:
                    hits.append(candidate)
        if hits:
            return hits
    return hits


def _resolve_in_manifest(
    manifest: _PkgManifest, mod_name: str, file_set: set[str]
) -> list[str]:
    if hits := _lookup_explicit_packages(manifest, mod_name, file_set):
        return hits
    if manifest.search_roots and (
        hits := _lookup_in_roots(manifest.search_roots, mod_name, file_set)
    ):
        return hits
    return []


def resolve_py_targets(
    caller_rel: str, mod_name: str, layout: PyLayout
) -> tuple[str, ...]:
    """Resolve a dotted Python module in O(depth) against the caller's package manifest."""
    manifest = _enclosing_manifest(caller_rel, layout.manifests)
    if hits := _resolve_in_manifest(manifest, mod_name, layout.file_set):
        return tuple(hits)
    if hits := _lookup_in_roots(
        _default_roots_for(manifest.manifest_dir), mod_name, layout.file_set
    ):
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
    manifest_rel: str, mod_name: str, manifest: _PkgManifest, layout: PyLayout
) -> str | None:
    if hits := _resolve_in_manifest(manifest, mod_name, layout.file_set):
        return hits[0]
    m_dir = manifest.manifest_dir
    if hits := _lookup_in_roots(
        (m_dir, _join_rel_dir(m_dir, "src")), mod_name, layout.file_set
    ):
        return hits[0]
    fallback = resolve_py_targets(manifest_rel, mod_name, layout)
    return fallback[0] if fallback else None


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
    m_dir = _manifest_dir_of(manifest_rel)
    manifest = layout.manifests.get(m_dir) or _build_manifest(m_dir, data)
    for spec in _manifest_entry_specs(data):
        clean = spec.split("[", 1)[0].strip()
        mod_name, has_colon, attr = clean.partition(":")
        mod_name = mod_name.strip()
        if not mod_name:
            continue
        target = _resolve_manifest_module(manifest_rel, mod_name, manifest, layout)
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

    def copy(self, current_def: str | None = None) -> "_ScopeEnv":
        return _ScopeEnv(
            mods={k: set(v) for k, v in self.mods.items()},
            syms={k: set(v) for k, v in self.syms.items()},
            current_def=self.current_def if current_def is None else current_def,
        )


def _store_binding[T](
    table: dict[str, set[T]], key: str, values: tuple[T, ...], merge: bool
) -> None:
    if merge:
        table.setdefault(key, set()).update(values)
    else:
        table[key] = set(values)


def _merge_into(target: _ScopeEnv, branches: list[_ScopeEnv]) -> None:
    mods: dict[str, set[str]] = {}
    syms: dict[str, set[tuple[str, str]]] = {}
    for env in branches:
        for key, vals in env.mods.items():
            mods.setdefault(key, set()).update(vals)
        for key, vals in env.syms.items():
            syms.setdefault(key, set()).update(vals)
    target.mods.clear()
    target.mods.update(mods)
    target.syms.clear()
    target.syms.update(syms)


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
        elif not merge:
            env.mods.pop(local, None)
        if base_targets:
            pairs = tuple((target, alias.name) for target in base_targets)
            _store_binding(env.syms, local, pairs, merge)
            fctx.bucket.update(pairs)
        elif not merge:
            env.syms.pop(local, None)


def _bind_import_node(
    node: ast.Import | ast.ImportFrom,
    fctx: _FileContext,
    env: _ScopeEnv,
    merge: bool,
) -> None:
    if isinstance(node, ast.Import):
        for alias in node.names:
            local = alias.asname or alias.name
            if targets := resolve_py_targets(fctx.caller_rel, alias.name, fctx.layout):
                _store_binding(env.mods, local, targets, merge)
                if not merge:
                    env.syms.pop(local, None)
            elif not merge:
                env.mods.pop(local, None)
                env.syms.pop(local, None)
        return
    _bind_import_from(fctx, node, env, merge)


def _collect_scope_imports(
    stmts: list[ast.stmt], fctx: _FileContext, current_def: str | None
) -> _ScopeEnv:
    local_env = _ScopeEnv(mods={}, syms={}, current_def=current_def)
    stack: list[ast.AST] = list(reversed(stmts))
    while stack:
        node = stack.pop()
        if isinstance(node, (*SCOPE_NODES, ast.Lambda)):
            continue
        if isinstance(node, ast.Import | ast.ImportFrom):
            _bind_import_node(node, fctx, local_env, merge=True)
            continue
        stack.extend(reversed(list(ast.iter_child_nodes(node))))
    return local_env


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


def _walk_stmts(
    stmts: list[ast.stmt],
    fctx: _FileContext,
    live_env: _ScopeEnv,
    closure_env: _ScopeEnv,
) -> None:
    for stmt in stmts:
        _walk_node(stmt, fctx, live_env, closure_env)


def _walk_scope_body(
    stmts: list[ast.stmt],
    fctx: _FileContext,
    outer_env: _ScopeEnv,
) -> None:
    live_env = outer_env.copy()
    closure_env = outer_env.copy()
    scoped = _collect_scope_imports(stmts, fctx, outer_env.current_def)
    for name, targets in scoped.mods.items():
        closure_env.mods[name] = targets
        if name not in scoped.syms:
            closure_env.syms.pop(name, None)
    for name, pairs in scoped.syms.items():
        closure_env.syms[name] = pairs
        if name not in scoped.mods:
            closure_env.mods.pop(name, None)
    _walk_stmts(stmts, fctx, live_env, closure_env)


def _walk_if(
    node: ast.If, fctx: _FileContext, live_env: _ScopeEnv, closure_env: _ScopeEnv
) -> None:
    _walk_node(node.test, fctx, live_env, closure_env)
    then_env = live_env.copy()
    else_env = live_env.copy()
    _walk_stmts(node.body, fctx, then_env, closure_env)
    _walk_stmts(node.orelse, fctx, else_env, closure_env)
    _merge_into(live_env, [then_env, else_env])


def _walk_try(
    node: ast.Try | ast.TryStar,
    fctx: _FileContext,
    live_env: _ScopeEnv,
    closure_env: _ScopeEnv,
) -> None:
    try_env = live_env.copy()
    _walk_stmts(node.body, fctx, try_env, closure_env)
    handler_base = live_env.copy()
    _merge_into(handler_base, [live_env, try_env])
    else_env = try_env.copy()
    _walk_stmts(node.orelse, fctx, else_env, closure_env)
    exits = [else_env]
    for handler in node.handlers:
        if handler.type is not None:
            _walk_node(handler.type, fctx, handler_base, closure_env)
        h_env = handler_base.copy()
        _walk_stmts(handler.body, fctx, h_env, closure_env)
        exits.append(h_env)
    _merge_into(live_env, exits)
    _walk_stmts(node.finalbody, fctx, live_env, closure_env)


def _walk_match(
    node: ast.Match, fctx: _FileContext, live_env: _ScopeEnv, closure_env: _ScopeEnv
) -> None:
    _walk_node(node.subject, fctx, live_env, closure_env)
    exits: list[_ScopeEnv] = []
    exhaustive = False
    for case in node.cases:
        c_env = live_env.copy()
        if case.guard is not None:
            _walk_node(case.guard, fctx, c_env, closure_env)
        elif isinstance(case.pattern, ast.MatchAs) and case.pattern.pattern is None:
            exhaustive = True
        _walk_stmts(case.body, fctx, c_env, closure_env)
        exits.append(c_env)
    if not exhaustive:
        exits.append(live_env.copy())
    _merge_into(live_env, exits)


def _walk_loop(
    node: ast.For | ast.AsyncFor | ast.While,
    fctx: _FileContext,
    live_env: _ScopeEnv,
    closure_env: _ScopeEnv,
) -> None:
    if isinstance(node, ast.While):
        _walk_node(node.test, fctx, live_env, closure_env)
    else:
        _walk_node(node.iter, fctx, live_env, closure_env)
        _walk_node(node.target, fctx, live_env, closure_env)
    body_env = live_env.copy()
    _walk_stmts(node.body, fctx, body_env, closure_env)
    else_env = live_env.copy()
    _merge_into(else_env, [live_env, body_env])
    _walk_stmts(node.orelse, fctx, else_env, closure_env)
    _merge_into(live_env, [live_env.copy(), body_env, else_env])


def _walk_non_body_fields(
    node: ast.AST, fctx: _FileContext, live_env: _ScopeEnv, closure_env: _ScopeEnv
) -> None:
    for field, value in ast.iter_fields(node):
        if field == "body":
            continue
        for item in value if isinstance(value, list) else [value]:
            if isinstance(item, ast.AST):
                _walk_node(item, fctx, live_env, closure_env)


def _walk_node(
    node: ast.AST,
    fctx: _FileContext,
    live_env: _ScopeEnv,
    closure_env: _ScopeEnv,
) -> None:
    if isinstance(node, ast.Import | ast.ImportFrom):
        _bind_import_node(node, fctx, live_env, merge=False)
        return
    if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef):
        _walk_non_body_fields(node, fctx, live_env, closure_env)
        nested_def = fctx.own_defs.get(id(node), live_env.current_def)
        _walk_scope_body(node.body, fctx, closure_env.copy(current_def=nested_def))
        return
    if isinstance(node, ast.Lambda):
        _walk_non_body_fields(node, fctx, live_env, closure_env)
        _walk_node(node.body, fctx, closure_env.copy(), closure_env)
        return
    if isinstance(node, ast.ClassDef):
        _walk_non_body_fields(node, fctx, live_env, closure_env)
        nested_def = fctx.own_defs.get(id(node), live_env.current_def)
        _walk_stmts(
            node.body,
            fctx,
            live_env.copy(current_def=nested_def),
            closure_env.copy(current_def=nested_def),
        )
        return
    if isinstance(node, ast.If):
        _walk_if(node, fctx, live_env, closure_env)
        return
    if isinstance(node, ast.Try | ast.TryStar):
        _walk_try(node, fctx, live_env, closure_env)
        return
    if isinstance(node, ast.Match):
        _walk_match(node, fctx, live_env, closure_env)
        return
    if isinstance(node, ast.For | ast.AsyncFor | ast.While):
        _walk_loop(node, fctx, live_env, closure_env)
        return
    _record_node_ref(node, fctx, live_env)
    for child in ast.iter_child_nodes(node):
        _walk_node(child, fctx, live_env, closure_env)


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
        _walk_scope_body(tree.body, fctx, _ScopeEnv(mods={}, syms={}))
    helper_hits = [
        f"{name}:{line} defines private {symbol} used only in tests; delete it or move it to tests"
        for name, line, symbol in candidates
        if (name, symbol) not in prod_called and (name, symbol) in test_called
    ]
    return [*helper_hits, *empty_hits]
