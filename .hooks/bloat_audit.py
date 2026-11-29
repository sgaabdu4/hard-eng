"""Read-only O(N) audit listing deterministic deletion and simplification candidates."""

import ast
import json
import os
import re
import subprocess
import tomllib
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import TypedDict

from generated_marks import generated_sources
from plans import _is_test as is_test_path
from project_files import GIT_LISTING
from scope_check import SOURCE_FOLDERS, installed_files

SOURCE_SUFFIXES = frozenset(
    {".py", ".ts", ".tsx", ".js", ".jsx", ".dart", ".rs", ".swift"}
)
JS_SUFFIXES = frozenset({".ts", ".tsx", ".js", ".jsx"})
JS_RESOLVE_EXTS = (
    ".ts",
    ".tsx",
    ".js",
    ".jsx",
    "/index.ts",
    "/index.tsx",
    "/index.js",
    "/index.jsx",
)
SKIP_TOP_FOLDERS = frozenset({".agents", ".claude"})
ENTRY_STEMS = frozenset(
    {
        "main",
        "cli",
        "index",
        "app",
        "server",
        "page",
        "layout",
        "route",
        "setup",
        "conftest",
        "manage",
        "wsgi",
        "asgi",
        "middleware",
        "instrumentation",
        "loading",
        "error",
        "not-found",
        "global-error",
        "template",
        "default",
        "next.config",
        "vite.config",
        "open-next.config",
    }
)
ENTRY_FOLDERS = frozenset({"bin", "scripts"})
PACKAGE_BARRELS = frozenset({"__init__.py", "mod.rs", "lib.rs"})
THIN_LINE_LIMIT = 40
TRIVIAL_BUILTINS = frozenset(
    {
        "bool",
        "bytes",
        "dict",
        "float",
        "frozenset",
        "int",
        "len",
        "list",
        "max",
        "min",
        "set",
        "sorted",
        "str",
        "sum",
        "tuple",
        "type",
        "any",
        "all",
        "isinstance",
    }
)
SKIP_DECORATORS = frozenset({"abstractmethod", "overload", "property"})
COMPLEX_ARG_NODES = (
    ast.IfExp,
    ast.ListComp,
    ast.SetComp,
    ast.DictComp,
    ast.GeneratorExp,
    ast.Lambda,
    ast.BoolOp,
    ast.Compare,
    ast.BinOp,
    ast.NamedExpr,
)

PY_IMPORT_RE = re.compile(
    r"^[ \t]*(?:import[ \t]+([A-Za-z_][\w., \t]*)|from[ \t]+(\.+[A-Za-z_.\w]*|[A-Za-z_][\w.]*)[ \t]+import[ \t]+(\([^)]*\)|[^\n#]+))",
    re.MULTILINE,
)
JS_IMPORT_RE = re.compile(
    r"""(?:import|export)\s+(?:[^'"]*?\s+from\s+)?['"]([^'"]+)['"]"""
    r"""|(?:require|import)\s*\(\s*['"]([^'"]+)['"]\s*\)"""
)
JS_REEXPORT_LINE = re.compile(
    r"""^(?:export\s+(?:\*|\{[^}]*\})\s+from\s+['"][^'"]+['"]|import\s+.*|export\s+\{[^}]*\})\s*;?$"""
)
JS_PASSTHROUGH_FN = re.compile(
    r"(?m)^(?:export\s+(?:default\s+)?)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\([^)]*\)(?:\s*:\s*[^{]+)?\{\s*return\s+(?:await\s+)?([A-Za-z_$][\w$.]*)\s*\(([^;{}]*)\)\s*;?\s*\}$"
)
JS_PASSTHROUGH_ARROW = re.compile(
    r"(?m)^(?:export\s+)?const\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?\([^)]*\)(?:\s*:\s*[^=]+)?=>\s*(?:await\s+)?([A-Za-z_$][\w$.]*)\s*\(([^;\n{}]*)\)\s*;?$"
)
DART_IMPORT_RE = re.compile(
    r"""^\s*(?:import|export|part)\s+['"]([^'"]+)['"]""", re.MULTILINE
)
RUST_MOD_RE = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_]\w*)\s*;", re.MULTILINE
)
RUST_USE_RE = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+(crate|super)::([A-Za-z_]\w*(?:::[A-Za-z_]\w*)*)",
    re.MULTILINE,
)
SWIFT_PASSTHROUGH = re.compile(
    r"(?m)^\s*(?:public\s+|internal\s+|private\s+|fileprivate\s+)?func\s+([A-Za-z_]\w*)\s*\([^)]*\)(?:\s*async)?(?:\s*throws)?(?:\s*->\s*[^{]+)?\{\s*(?:return\s+)?(?:try\s+)?(?:await\s+)?([A-Za-z_][\w.]*)\s*\(([^;{}]*)\)\s*\}$"
)


@dataclass(frozen=True)
class ModuleInfo:
    path: str
    is_test: bool
    is_entry: bool
    is_barrel: bool
    code_lines: int
    reexport_only: bool
    has_import_graph: bool


@dataclass(frozen=True)
class PassThrough:
    path: str
    line: int
    name: str
    callee: str


AuditCounts = TypedDict(
    "AuditCounts",
    {
        "test_only_modules": int,
        "thin_wrapper_modules": int,
        "pass_through_functions": int,
    },
)
TestOnlyEntry = TypedDict(
    "TestOnlyEntry",
    {"path": str, "code_lines": int, "test_importers": list[str]},
)
ThinWrapperEntry = TypedDict(
    "ThinWrapperEntry",
    {
        "path": str,
        "code_lines": int,
        "reexport_only": bool,
        "importers": list[str],
    },
)
PassThroughEntry = TypedDict(
    "PassThroughEntry",
    {
        "path": str,
        "line": int,
        "name": str,
        "callee": str,
        "review_candidate": bool,
    },
)
AuditReport = TypedDict(
    "AuditReport",
    {
        "files_scanned": int,
        "limit": int,
        "counts": AuditCounts,
        "test_only_modules": list[TestOnlyEntry],
        "thin_wrapper_modules": list[ThinWrapperEntry],
        "pass_through_functions": list[PassThroughEntry],
    },
)


def _tracked_sources(root: Path) -> list[str]:
    result = subprocess.run(
        [*GIT_LISTING, "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode == 0:
        raw = [
            name
            for name in result.stdout.split("\0")
            if name
            and PurePosixPath(name).suffix in SOURCE_SUFFIXES
            and (root / name).is_file()
            and not (root / name).is_symlink()
        ]
    else:
        raw = [
            path.relative_to(root).as_posix()
            for path in root.rglob("*")
            if path.is_file()
            and not path.is_symlink()
            and path.suffix in SOURCE_SUFFIXES
        ]
    own = installed_files(root)
    candidates = [
        name
        for name in sorted(set(raw))
        if name not in own
        and not (SOURCE_FOLDERS & set(PurePosixPath(name).parts))
        and PurePosixPath(name).parts[0] not in SKIP_TOP_FOLDERS
        and not name.endswith((".d.ts", ".d.mts", ".d.cts"))
    ]
    if not candidates:
        return []
    generated = generated_sources(root, candidates) if result.returncode == 0 else set()
    return [name for name in candidates if name not in generated]


def _pyproject_entry_modules(root: Path) -> set[str]:
    pyproject = root / "pyproject.toml"
    if not pyproject.is_file():
        return set()
    try:
        data = tomllib.loads(pyproject.read_text(errors="replace"))
    except (OSError, tomllib.TOMLDecodeError):
        return set()
    project = data.get("project")
    if not isinstance(project, dict):
        return set()
    return {
        target.split(":", 1)[0].strip()
        for table in ("scripts", "gui-scripts")
        if isinstance(scripts := project.get(table), dict)
        for target in scripts.values()
        if isinstance(target, str)
    }


def _package_json_entry_modules(root: Path) -> set[str]:
    package_json = root / "package.json"
    if not package_json.is_file():
        return set()
    try:
        pkg = json.loads(package_json.read_text(errors="replace"))
    except (OSError, ValueError):
        return set()
    if not isinstance(pkg, dict):
        return set()
    entries: set[str] = set()
    for key in ("main", "module", "bin"):
        val = pkg.get(key)
        values = (
            [val]
            if isinstance(val, str)
            else list(val.values())
            if isinstance(val, dict)
            else []
        )
        entries.update(
            PurePosixPath(item).as_posix().lstrip("./")
            for item in values
            if isinstance(item, str)
        )
    return entries


def _manifest_entry_modules(root: Path) -> set[str]:
    return _pyproject_entry_modules(root) | _package_json_entry_modules(root)


def _python_module_names(rel: str) -> list[str]:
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


def _build_python_index(files: list[str]) -> dict[str, str]:
    index: dict[str, str] = {}
    for rel in files:
        if not rel.endswith(".py"):
            continue
        for mod in _python_module_names(rel):
            index.setdefault(mod, rel)
    return index


def _build_path_set(files: list[str]) -> set[str]:
    return set(files)


def _code_line_count(text: str, suffix: str) -> int:
    comment = "#" if suffix == ".py" else "//"
    count = 0
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith(comment):
            continue
        count += 1
    return count


def _is_main_guard(stmt: ast.stmt) -> bool:
    if not isinstance(stmt, ast.If) or not isinstance(stmt.test, ast.Compare):
        return False
    left = stmt.test.left
    comparators = stmt.test.comparators
    return (
        isinstance(left, ast.Name)
        and left.id == "__name__"
        and len(comparators) == 1
        and isinstance(comparators[0], ast.Constant)
        and comparators[0].value == "__main__"
    )


def _is_reexport_python(tree: ast.Module) -> bool:
    body = tree.body
    if (
        body
        and isinstance(body[0], ast.Expr)
        and isinstance(body[0].value, ast.Constant)
        and isinstance(body[0].value.value, str)
    ):
        body = body[1:]
    if not body:
        return False
    has_import = False
    for stmt in body:
        if isinstance(stmt, ast.Import | ast.ImportFrom):
            has_import = True
            continue
        if (
            isinstance(stmt, ast.Assign)
            and len(stmt.targets) == 1
            and isinstance(stmt.targets[0], ast.Name)
            and stmt.targets[0].id == "__all__"
        ):
            continue
        return False
    return has_import


def _callee_name(node: ast.expr) -> str | None:
    if isinstance(node, ast.Name):
        return node.id
    if isinstance(node, ast.Attribute):
        prefix = _callee_name(node.value)
        return f"{prefix}.{node.attr}" if prefix else None
    return None


def _has_complex_arg(call: ast.Call) -> bool:
    for arg in [*call.args, *(kw.value for kw in call.keywords)]:
        for sub in ast.walk(arg):
            if isinstance(sub, COMPLEX_ARG_NODES):
                return True
    return False


def _decorator_names(node: ast.FunctionDef | ast.AsyncFunctionDef) -> set[str]:
    names: set[str] = set()
    for dec in node.decorator_list:
        target = dec.func if isinstance(dec, ast.Call) else dec
        if isinstance(target, ast.Name):
            names.add(target.id)
        elif isinstance(target, ast.Attribute):
            names.add(target.attr)
    return names


def _python_passthroughs(rel: str, tree: ast.Module) -> list[PassThrough]:
    found: list[PassThrough] = []
    for node in tree.body:
        if not isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef):
            continue
        if node.name.startswith("__") and node.name.endswith("__"):
            continue
        if SKIP_DECORATORS & _decorator_names(node):
            continue
        body = node.body
        if (
            body
            and isinstance(body[0], ast.Expr)
            and isinstance(body[0].value, ast.Constant)
            and isinstance(body[0].value.value, str)
        ):
            body = body[1:]
        if (
            len(body) != 1
            or not isinstance(body[0], ast.Return)
            or body[0].value is None
        ):
            continue
        expr = body[0].value
        call = expr.value if isinstance(expr, ast.Await) else expr
        if not isinstance(call, ast.Call):
            continue
        callee = _callee_name(call.func)
        if not callee or callee in TRIVIAL_BUILTINS or callee == node.name:
            continue
        if _has_complex_arg(call):
            continue
        found.append(PassThrough(rel, node.lineno, node.name, callee))
    return found


def _resolve_python_relative(
    rel: str, level: int, module: str | None, py_index: dict[str, str]
) -> str | None:
    parts = list(PurePosixPath(rel).parts[:-1])
    if parts and parts[0] in {"src", "lib", ".hooks"}:
        parts = parts[1:]
    up = level - 1
    if up > len(parts):
        return None
    base_parts = parts[: len(parts) - up] if up else parts
    target_parts = [*base_parts, *(module.split(".") if module else [])]
    candidate = ".".join(target_parts)
    return py_index.get(candidate)


def _add_from_targets(
    rel: str,
    level: int,
    module: str | None,
    names: list[str],
    py_index: dict[str, str],
    targets: set[str],
) -> None:
    if level > 0:
        if hit := _resolve_python_relative(rel, level, module, py_index):
            targets.add(hit)
        for name in names:
            sub = f"{module}.{name}" if module else name
            if hit := _resolve_python_relative(rel, level, sub, py_index):
                targets.add(hit)
    elif module:
        _add_py_target(module, py_index, targets)
        for name in names:
            _add_py_target(f"{module}.{name}", py_index, targets)


def _python_imports(rel: str, tree: ast.Module, py_index: dict[str, str]) -> set[str]:
    targets: set[str] = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                _add_py_target(alias.name, py_index, targets)
        elif isinstance(node, ast.ImportFrom):
            _add_from_targets(
                rel,
                node.level,
                node.module,
                [alias.name for alias in node.names],
                py_index,
                targets,
            )
    targets.discard(rel)
    return targets


def _add_py_target(module: str, py_index: dict[str, str], targets: set[str]) -> None:
    if module in py_index:
        targets.add(py_index[module])
        return
    head = module.rsplit(".", 1)[0]
    if head != module and head in py_index:
        targets.add(py_index[head])


def _resolve_js_spec(rel: str, spec: str, all_files: set[str]) -> str | None:
    if spec.startswith((".", "/")):
        parent = PurePosixPath(rel).parent
        joined = PurePosixPath(os.path.normpath((parent / spec).as_posix())).as_posix()
    elif spec.startswith(("@/", "~/")):
        bare = spec[2:]
        joined = f"src/{bare}" if f"src/{bare}" in all_files else bare
        for prefix in ("src/", ""):
            if hit := _match_js_candidate(f"{prefix}{bare}", all_files):
                return hit
        return None
    else:
        return None
    return _match_js_candidate(joined, all_files)


def _match_js_candidate(candidate: str, all_files: set[str]) -> str | None:
    if candidate in all_files:
        return candidate
    stem = candidate.removesuffix(".js").removesuffix(".jsx")
    for ext in JS_RESOLVE_EXTS:
        if (hit := stem + ext) in all_files:
            return hit
    return None


def _js_imports(rel: str, text: str, all_files: set[str]) -> set[str]:
    targets: set[str] = set()
    for match in JS_IMPORT_RE.finditer(text):
        spec = match[1] or match[2]
        if spec and (hit := _resolve_js_spec(rel, spec, all_files)):
            targets.add(hit)
    targets.discard(rel)
    return targets


def _is_reexport_js(text: str) -> bool:
    lines = [
        line.strip()
        for line in text.splitlines()
        if line.strip() and not line.strip().startswith(("//", "/*", "*"))
    ]
    return bool(lines) and all(JS_REEXPORT_LINE.match(line) for line in lines)


def _js_passthroughs(rel: str, text: str) -> list[PassThrough]:
    found: list[PassThrough] = []
    for pattern in (JS_PASSTHROUGH_FN, JS_PASSTHROUGH_ARROW):
        for match in pattern.finditer(text):
            name, callee, args = match[1], match[2], match[3]
            if callee == name or any(op in args for op in ("?", "=>", "&&", "||")):
                continue
            line = text.count("\n", 0, match.start()) + 1
            found.append(PassThrough(rel, line, name, callee))
    return found


def _dart_imports(rel: str, text: str, all_files: set[str]) -> set[str]:
    targets: set[str] = set()
    parent = PurePosixPath(rel).parent
    for match in DART_IMPORT_RE.finditer(text):
        spec = match[1]
        if spec.startswith("dart:"):
            continue
        if spec.startswith("package:"):
            rest = spec.split("/", 1)[1] if "/" in spec else ""
            candidate = f"lib/{rest}" if rest else ""
        else:
            candidate = PurePosixPath(
                os.path.normpath((parent / spec).as_posix())
            ).as_posix()
        if candidate in all_files:
            targets.add(candidate)
    targets.discard(rel)
    return targets


def _rust_imports(rel: str, text: str, all_files: set[str]) -> set[str]:
    targets: set[str] = set()
    parent = PurePosixPath(rel).parent
    for match in RUST_MOD_RE.finditer(text):
        mod = match[1]
        for candidate in (f"{parent}/{mod}.rs", f"{parent}/{mod}/mod.rs"):
            clean = candidate.removeprefix("./")
            if clean in all_files:
                targets.add(clean)
    for match in RUST_USE_RE.finditer(text):
        anchor, chain = match[1], match[2].split("::")
        base = PurePosixPath("src") if anchor == "crate" else parent.parent
        for size in range(len(chain), 0, -1):
            sub = "/".join(chain[:size])
            for candidate in (f"{base}/{sub}.rs", f"{base}/{sub}/mod.rs"):
                clean = candidate.removeprefix("./")
                if clean in all_files:
                    targets.add(clean)
                    break
    targets.discard(rel)
    return targets


def _swift_passthroughs(rel: str, text: str) -> list[PassThrough]:
    found: list[PassThrough] = []
    for match in SWIFT_PASSTHROUGH.finditer(text):
        name, callee = match[1], match[2]
        if callee != name:
            line = text.count("\n", 0, match.start()) + 1
            found.append(PassThrough(rel, line, name, callee))
    return found


def _is_entry_path(rel: str, manifest_entries: set[str], has_main: bool) -> bool:
    posix = PurePosixPath(rel)
    if has_main or posix.stem in ENTRY_STEMS or bool(ENTRY_FOLDERS & set(posix.parts)):
        return True
    if rel in manifest_entries:
        return True
    return posix.suffix == ".py" and any(
        name in manifest_entries for name in _python_module_names(rel)
    )


def _scope_filter(root: Path, paths: list[str] | None) -> tuple[str, ...]:
    if not paths:
        return ()
    base = root.resolve()
    prefixes: list[str] = []
    for raw in paths:
        target = (base / raw).resolve()
        if not target.is_relative_to(base):
            continue
        rel = target.relative_to(base).as_posix()
        prefixes.append("" if rel == "." else rel)
    return tuple(prefixes)


def _in_scope(rel: str, prefixes: tuple[str, ...]) -> bool:
    if not prefixes:
        return True
    return any(
        prefix == "" or rel == prefix or rel.startswith(prefix.rstrip("/") + "/")
        for prefix in prefixes
    )


def _python_test_imports(rel: str, text: str, py_index: dict[str, str]) -> set[str]:
    """Fast regex import extraction for test files (avoids full AST parse on large suites)."""
    targets: set[str] = set()
    for match in PY_IMPORT_RE.finditer(text):
        if direct := match[1]:
            for item in direct.split(","):
                if name := item.strip().split(" as ", 1)[0].strip():
                    _add_py_target(name, py_index, targets)
            continue
        raw_mod, raw_names = match[2] or "", match[3] or ""
        level = len(raw_mod) - len(raw_mod.lstrip("."))
        module = raw_mod.lstrip(".") or None
        names = [
            part.strip().split(" as ", 1)[0].strip()
            for part in raw_names.strip("() \t").replace("\n", ",").split(",")
            if part.strip()
        ]
        _add_from_targets(rel, level, module, names, py_index, targets)
    targets.discard(rel)
    return targets


def _analyze_file(
    root: Path,
    rel: str,
    py_index: dict[str, str],
    all_files: set[str],
    manifest_entries: set[str],
) -> tuple[ModuleInfo, set[str], list[PassThrough]]:
    text = (root / rel).read_text(errors="replace")
    posix = PurePosixPath(rel)
    suffix = posix.suffix
    is_test = is_test_path(posix)
    code_lines = _code_line_count(text, suffix)
    has_main = False
    reexport_only = False
    imports: set[str] = set()
    passthroughs: list[PassThrough] = []
    has_graph = suffix != ".swift"
    if suffix == ".py":
        if is_test:
            imports = _python_test_imports(rel, text, py_index)
        else:
            try:
                tree = ast.parse(text)
            except SyntaxError:
                tree = None
            if tree is not None:
                has_main = any(_is_main_guard(stmt) for stmt in tree.body)
                reexport_only = _is_reexport_python(tree)
                imports = _python_imports(rel, tree, py_index)
                passthroughs = _python_passthroughs(rel, tree)
    elif suffix in JS_SUFFIXES:
        imports = _js_imports(rel, text, all_files)
        reexport_only = _is_reexport_js(text)
        if not is_test:
            passthroughs = _js_passthroughs(rel, text)
    elif suffix == ".dart":
        imports = _dart_imports(rel, text, all_files)
    elif suffix == ".rs":
        imports = _rust_imports(rel, text, all_files)
    elif suffix == ".swift" and not is_test:
        passthroughs = _swift_passthroughs(rel, text)
    info = ModuleInfo(
        path=rel,
        is_test=is_test,
        is_entry=_is_entry_path(rel, manifest_entries, has_main),
        is_barrel=posix.name in PACKAGE_BARRELS or posix.stem == "index",
        code_lines=code_lines,
        reexport_only=reexport_only,
        has_import_graph=has_graph,
    )
    return info, imports, passthroughs


def audit_repository(
    root: Path, paths: list[str] | None = None, limit: int = 25
) -> AuditReport:
    """Scan tracked source files in O(N) time and rank deletion/simplification candidates."""
    files = _tracked_sources(root)
    py_index = _build_python_index(files)
    all_files = _build_path_set(files)
    manifest_entries = _manifest_entry_modules(root)
    prefixes = _scope_filter(root, paths)
    infos: dict[str, ModuleInfo] = {}
    prod_importers: dict[str, list[str]] = {}
    test_importers: dict[str, list[str]] = {}
    passthroughs: list[PassThrough] = []
    for rel in files:
        info, imports, found = _analyze_file(
            root, rel, py_index, all_files, manifest_entries
        )
        infos[rel] = info
        if _in_scope(rel, prefixes):
            passthroughs.extend(found)
        bucket = test_importers if info.is_test else prod_importers
        for target in imports:
            bucket.setdefault(target, []).append(rel)
    test_only = _rank_test_only(infos, prod_importers, test_importers, prefixes)
    thin = _rank_thin_wrappers(infos, prod_importers, test_importers, prefixes)
    passthroughs.sort(key=lambda item: (item.path, item.line, item.name))
    cap = limit if limit > 0 else len(files) + len(passthroughs)
    return {
        "files_scanned": sum(1 for rel in files if _in_scope(rel, prefixes)),
        "limit": limit,
        "counts": {
            "test_only_modules": len(test_only),
            "thin_wrapper_modules": len(thin),
            "pass_through_functions": len(passthroughs),
        },
        "test_only_modules": test_only[:cap],
        "thin_wrapper_modules": thin[:cap],
        "pass_through_functions": [
            {
                "path": item.path,
                "line": item.line,
                "name": item.name,
                "callee": item.callee,
                "review_candidate": True,
            }
            for item in passthroughs[:cap]
        ],
    }


def _rank_test_only(
    infos: dict[str, ModuleInfo],
    prod_importers: dict[str, list[str]],
    test_importers: dict[str, list[str]],
    prefixes: tuple[str, ...],
) -> list[TestOnlyEntry]:
    found: list[TestOnlyEntry] = []
    for rel, info in infos.items():
        if (
            not _in_scope(rel, prefixes)
            or info.is_test
            or info.is_entry
            or info.is_barrel
            or not info.has_import_graph
        ):
            continue
        tests = sorted(test_importers.get(rel, []))
        if tests and not prod_importers.get(rel):
            found.append(
                {
                    "path": rel,
                    "code_lines": info.code_lines,
                    "test_importers": tests,
                }
            )
    found.sort(
        key=lambda item: (
            -len(item["test_importers"]),
            -item["code_lines"],
            item["path"],
        )
    )
    return found


def _rank_thin_wrappers(
    infos: dict[str, ModuleInfo],
    prod_importers: dict[str, list[str]],
    test_importers: dict[str, list[str]],
    prefixes: tuple[str, ...],
) -> list[ThinWrapperEntry]:
    found: list[ThinWrapperEntry] = []
    for rel, info in infos.items():
        if (
            not _in_scope(rel, prefixes)
            or info.is_test
            or info.is_entry
            or info.is_barrel
            or not info.has_import_graph
        ):
            continue
        importers = sorted({*prod_importers.get(rel, []), *test_importers.get(rel, [])})
        thin_fan_in = len(importers) == 1 and info.code_lines <= THIN_LINE_LIMIT
        reexport = info.reexport_only and len(importers) <= 1
        if thin_fan_in or reexport:
            found.append(
                {
                    "path": rel,
                    "code_lines": info.code_lines,
                    "reexport_only": info.reexport_only,
                    "importers": importers,
                }
            )
    found.sort(
        key=lambda item: (
            0 if item["reexport_only"] else 1,
            item["code_lines"],
            item["path"],
        )
    )
    return found


def _format_report(report: AuditReport) -> str:
    counts = report["counts"]
    summary = (
        f"Bloat audit ({report['files_scanned']} files scanned: "
        f"{counts['test_only_modules']} test-only modules, "
        f"{counts['thin_wrapper_modules']} thin wrappers, "
        f"{counts['pass_through_functions']} pass-through review candidates)"
    )
    lines = [summary]
    test_only = report["test_only_modules"]
    if test_only:
        lines.append(f"\nTest-only production modules ({counts['test_only_modules']}):")
        for item in test_only:
            importers = item["test_importers"]
            shown = ", ".join(importers[:3])
            lines.append(
                f"  {item['path']} ({item['code_lines']} lines, imported only by {len(importers)} test file(s): {shown})"
            )
    thin = report["thin_wrapper_modules"]
    if thin:
        lines.append(
            f"\nSingle-importer / thin wrapper modules ({counts['thin_wrapper_modules']}):"
        )
        for item in thin:
            importers = item["importers"]
            tag = (
                "re-export only"
                if item["reexport_only"]
                else f"{item['code_lines']} lines"
            )
            who = ", ".join(importers) or "none"
            lines.append(f"  {item['path']} ({tag}, importers: {who})")
    passthroughs = report["pass_through_functions"]
    if passthroughs:
        lines.append(
            f"\nShallow pass-through functions — review candidates ({counts['pass_through_functions']}):"
        )
        for item in passthroughs:
            lines.append(
                f"  {item['path']}:{item['line']} {item['name']} -> {item['callee']}"
            )
    if not test_only and not thin and not passthroughs:
        lines.append("No deletion or simplification candidates found.")
    return "\n".join(lines)


def bloat_audit_command(
    root: Path,
    paths: list[str] | None = None,
    limit: int = 25,
    as_json: bool = False,
) -> int:
    """Run the read-only bloat audit and print text or JSON; always exits 0."""
    report = audit_repository(root, paths=paths, limit=limit)
    if as_json:
        print(json.dumps(report, indent=2))
    else:
        print(_format_report(report))
    return 0
