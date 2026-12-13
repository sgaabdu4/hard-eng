"""Build single-test commands and prepare stack dependencies for pre-fix Regression red checks (#1106)."""

import json
import os
import re
import shlex
import shutil
import subprocess
from collections.abc import Callable
from pathlib import Path, PurePosixPath
from urllib.parse import unquote, urlparse

from gate_config import Gate, Group
from gitleaks_scan import ROLE_ENVIRONMENT
from process_group import GIT_ENV_STRIP, run_in_group
from project_setup import package_script_invocation
from shard_discovery import pytest_addopts
from test_boundaries import DART_GROUPS, JS_GROUPS, extract_test_titles
from tool_setup import command_uv_env, managed_command

SHELL_SPLIT = re.compile(r"\s*(?:&&|;)\s*")
ENV_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=(.*)$")
SHELL_NAMES = frozenset({"sh", "bash", "zsh"})
UV_GLOBAL_VALUE = frozenset(
    {"--directory", "--project", "--config-file", "--cache-dir", "--color"}
    | {"--python-preference", "--default-index", "--index", "--index-url"}
    | {"--extra-index-url", "--find-links", "--allow-insecure-host"}
)
XCODEBUILD_TEST = re.compile(r"\bxcodebuild\b([^;\n]*?)\btest\b")
XCODE_RESULT_FLAG = re.compile(r"\s+-resultBundlePath\s+(?:'[^']*'|\"[^\"]*\"|\S+)")
XCODE_COV_FLAG = re.compile(r"\s+-enableCodeCoverage\s+\S+")
XCODE_RESULT_BUNDLE = ".hard-eng-red.xcresult"
PBX_FILE_REF = re.compile(
    r"([0-9A-Za-z_]{4,})\s*(?:/\*[^*]*\*/\s*)?=\s*\{[^{}]*isa\s*=\s*PBXFileReference;[^{}]*\}"
)
PBX_BUILD_FILE = re.compile(
    r"([0-9A-Za-z_]{4,})\s*(?:/\*[^*]*\*/\s*)?=\s*\{[^{}]*isa\s*=\s*PBXBuildFile;[^{}]*\}"
)
PBX_SOURCES = re.compile(
    r"([0-9A-Za-z_]{4,})\s*(?:/\*[^*]*\*/\s*)?=\s*\{[^{}]*isa\s*=\s*PBXSourcesBuildPhase;[^{}]*\}"
)
PBX_TARGET = re.compile(r"\{[^{}]*isa\s*=\s*PBXNativeTarget;[^{}]*\}")
PBX_PATH = re.compile(r'\bpath\s*=\s*(?:"([^"]+)"|([^;}\s]+))')
PBX_FILE_REF_ID = re.compile(r"\bfileRef\s*=\s*([0-9A-Za-z_]{4,})")
PBX_FILES_LIST = re.compile(r"\bfiles\s*=\s*\(([^)]*)\)")
PBX_PHASES_LIST = re.compile(r"\bbuildPhases\s*=\s*\(([^)]*)\)")
PBX_NAME = re.compile(r'\bname\s*=\s*(?:"([^"]+)"|([^;}\s]+))')
PBX_IDS = re.compile(r"\b([0-9A-Za-z_]{4,})\b")
BUN_FILE_FLAGS = frozenset(
    {"--preload", "-r", "--env-file", "--tsconfig-override", "--config", "-c"}
)
BUN_VALUE_FLAGS = BUN_FILE_FLAGS | {
    "--conditions",
    "--define",
    "-d",
    "--loader",
    "--timeout",
    "--cwd",
}
BUN_BARE_FLAGS = frozenset(
    {"--smol", "--no-env-file", "--prefer-offline", "--prefer-latest"}
)
DART_FILE_FLAGS = frozenset({"--dart-define-from-file"})
DART_SETUP_VALUE = DART_FILE_FLAGS | {
    "--dart-define",
    "--flavor",
    "--enable-experiment",
    "-D",
}
PYTEST_CONFIG_FLAGS = frozenset({"-c", "--config-file"})
PYTEST_DROP_VALUE = frozenset(
    {"--cov-report", "--cov-fail-under", "--cov-config", "-n", "--numprocesses"}
    | {"--dist", "--junitxml", "--junit-xml", "-k", "-m", "--ignore", "--ignore-glob"}
    | {"--deselect", "--maxfail", "--tb"}
)
PYTEST_DROP_BARE = frozenset(
    {"--cov-branch", "--cov-append", "--no-cov", "--no-cov-on-fail", "-q", "--quiet"}
    | {"-v", "--verbose", "--lf", "--last-failed", "--ff", "--failed-first"}
    | {"--sw", "--stepwise"}
)
PYTEST_KEEP_VALUE = frozenset(
    {"-c", "--config-file", "--rootdir", "-p", "--import-mode", "--confcutdir"}
    | {"--asyncio-mode", "-o", "--override-ini", "--basetemp", "--timeout"}
    | {"--timeout-method", "--pythonpath"}
)


def git_env() -> dict[str, str]:
    return {k: v for k, v in os.environ.items() if k not in GIT_ENV_STRIP}


def test_env() -> dict[str, str]:
    return {**git_env(), **ROLE_ENVIRONMENT.get("tests", {})}


def _is_shell_wrapper(cmd: list[str]) -> bool:
    return (
        len(cmd) >= 3 and Path(cmd[0]).name in SHELL_NAMES and cmd[1] in {"-c", "-lc"}
    )


def shell_segments(cmd: list[str]) -> list[list[str]]:
    if _is_shell_wrapper(cmd):
        found: list[list[str]] = []
        for part in SHELL_SPLIT.split(cmd[2]):
            try:
                tokens = shlex.split(part)
            except ValueError:
                continue
            if tokens:
                found.append(tokens)
        return found or [cmd]
    return [cmd]


def _split_env_prefix(tokens: list[str]) -> tuple[dict[str, str], list[str]]:
    assigned: dict[str, str] = {}
    i = 0
    while i < len(tokens) and (match := ENV_ASSIGN.match(tokens[i])):
        assigned[match.group(1)] = match.group(2)
        i += 1
    return assigned, tokens[i:]


def pytest_tokens(cmd: list[str]) -> tuple[list[str], int] | None:
    for raw in shell_segments(cmd):
        _, tokens = _split_env_prefix(raw)
        indices = [
            i for i, tok in enumerate(tokens) if Path(tok).name in {"pytest", "py.test"}
        ]
        if indices:
            return tokens, indices[-1]
    return None


def bun_invocation(cmd: list[str], root_pkg: Path) -> tuple[list[str], Path]:
    return package_script_invocation(cmd, root_pkg, bun_only=True)


def supported_runner(root_pkg: Path, group: Group, gate: Gate) -> bool:
    lang = group.get("language")
    cmd = gate["command"]
    if lang == "python":
        return pytest_tokens(cmd) is not None
    if lang == "javascript":
        args, _ = bun_invocation(cmd, root_pkg)
        return bool(args and Path(args[0]).name == "bun" and "test" in args[1:])
    if lang == "dart":
        return True
    if lang == "swift":
        joined = " ".join(cmd)
        if "xcodebuild" in joined and "test" in joined.split():
            return True
        return any(Path(seg[0]).name == "swift" for seg in shell_segments(cmd))
    return False


def _flag_values(args: list[str], flags: frozenset[str]) -> list[str]:
    values: list[str] = []
    take = False
    for tok in args:
        if take:
            values.append(tok)
            take = False
        elif tok in flags:
            take = True
        elif "=" in tok:
            flag, _, value = tok.partition("=")
            if flag in flags and value:
                values.append(value)
    return values


def setup_overlay_paths(root: Path, group: Group, gate: Gate) -> set[str]:
    lang = group.get("language")
    root_pkg = root / group["path"]
    base_dir = root_pkg
    raw_paths: list[str] = []
    if lang == "javascript":
        args, base_dir = bun_invocation(gate["command"], root_pkg)
        raw_paths = _flag_values(args, BUN_FILE_FLAGS)
    elif lang == "python":
        if found := pytest_tokens(gate["command"]):
            tokens, idx = found
            raw_paths = _flag_values(tokens[idx + 1 :], PYTEST_CONFIG_FLAGS)
    elif lang == "dart":
        for seg in shell_segments(gate["command"]):
            raw_paths += _flag_values(seg, DART_FILE_FLAGS)
    paths: set[str] = set()
    root_resolved = root.resolve()
    for raw in raw_paths:
        if raw.startswith("/"):
            continue
        candidate = (base_dir / raw).resolve()
        if candidate.is_relative_to(root_resolved):
            paths.add(candidate.relative_to(root_resolved).as_posix())
    return paths


def safe_dest(tree_resolved: Path, dst: Path) -> bool:
    current = dst.parent
    while current != tree_resolved and current != current.parent:
        if current.is_symlink():
            return False
        current = current.parent
    try:
        return dst.parent.resolve().is_relative_to(tree_resolved)
    except OSError:
        return False


def overlay_entry(
    root: Path, root_resolved: Path, tree_resolved: Path, rel: str
) -> None:
    """Copy a regular file or remap an in-tree symlink onto `tree_resolved` without escaping it."""
    src = root / rel
    dst = tree_resolved / rel
    if not safe_dest(tree_resolved, dst):
        return
    if src.is_symlink():
        try:
            resolved = src.resolve()
        except OSError:
            return
        if not resolved.is_relative_to(root_resolved):
            return
        mapped = tree_resolved / resolved.relative_to(root_resolved)
        dst.parent.mkdir(parents=True, exist_ok=True)
        if dst.is_symlink() or dst.is_file():
            dst.unlink()
        dst.symlink_to(mapped)
        return
    if not src.is_file():
        return
    try:
        if not src.resolve().is_relative_to(root_resolved):
            return
    except OSError:
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.is_symlink():
        dst.unlink()
    shutil.copy2(src, dst)


def _link_dir(src: Path, dst: Path) -> None:
    if src.is_dir() and not dst.exists() and not dst.is_symlink():
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.symlink_to(src)


def _link_node_modules(
    src_dir: Path, dst_dir: Path, root_resolved: Path, tree_resolved: Path
) -> None:
    if not src_dir.is_dir() or dst_dir.exists() or dst_dir.is_symlink():
        return
    dst_dir.mkdir(parents=True, exist_ok=True)
    for entry in src_dir.iterdir():
        target = dst_dir / entry.name
        if entry.is_symlink():
            try:
                resolved = entry.resolve()
            except OSError:
                continue
            if resolved.is_relative_to(root_resolved):
                target.symlink_to(tree_resolved / resolved.relative_to(root_resolved))
            else:
                target.symlink_to(entry)
        elif entry.name.startswith("@") and entry.is_dir():
            _link_node_modules(entry, target, root_resolved, tree_resolved)
        else:
            target.symlink_to(entry)


def _copy_dart_package_config(root: Path, tree: Path, root_pkg: Path) -> None:
    root_resolved, tree_resolved = root.resolve(), tree.resolve()
    current = root_pkg.resolve()
    while True:
        cfg = current / ".dart_tool/package_config.json"
        if cfg.is_file():
            rel = cfg.relative_to(root_resolved).as_posix()
            overlay_entry(root, root_resolved, tree_resolved, rel)
            return
        if current == root_resolved or current == current.parent:
            return
        current = current.parent


def _prepare_flutter_ios(
    root: Path, tree: Path, root_pkg: Path, work_pkg: Path, timeout: float
) -> None:
    if work_pkg.name != "ios":
        return
    if not (
        (root_pkg.parent / "pubspec.yaml").is_file() and (root_pkg / "Flutter").is_dir()
    ):
        return
    _copy_dart_package_config(root, tree, root_pkg.parent)
    cmd = [
        *managed_command(["flutter"], root_pkg.parent),
        "build",
        "ios",
        "--config-only",
        "--no-pub",
        "--simulator",
    ]
    run_in_group(
        cmd,
        cwd=work_pkg.parent,
        env=test_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        timeout=timeout,
        errors="replace",
    )


def prepare_deps(
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate | None = None,
    timeout: float = 600.0,
) -> None:
    lang = group.get("language")
    pkg = group["path"]
    root_pkg, work_pkg = root / pkg, tree / pkg
    if lang == "javascript":
        root_resolved, tree_resolved = root.resolve(), tree.resolve()
        dirs = [root_pkg, root]
        if gate is not None:
            _, resolved_dir = bun_invocation(gate["command"], root_pkg)
            dirs.insert(0, resolved_dir)
        for folder in dirs:
            resolved_folder = folder.resolve()
            if not resolved_folder.is_relative_to(root_resolved):
                continue
            rel = resolved_folder.relative_to(root_resolved)
            _link_node_modules(
                resolved_folder / "node_modules",
                tree_resolved / rel / "node_modules",
                root_resolved,
                tree_resolved,
            )
    elif lang == "dart":
        _copy_dart_package_config(root, tree, root_pkg)
    elif lang == "swift":
        _link_dir(root_pkg / "Pods", work_pkg / "Pods")
        _prepare_flutter_ios(root, tree, root_pkg, work_pkg, timeout)


def _bun_setup_flags(args: list[str]) -> list[str]:
    kept: list[str] = []
    take = False
    for tok in args:
        if take:
            kept.append(tok)
            take = False
        elif tok in BUN_VALUE_FLAGS:
            kept.append(tok)
            take = True
        elif tok.split("=", 1)[0] in BUN_VALUE_FLAGS or tok in BUN_BARE_FLAGS:
            kept.append(tok)
    return kept


def _pytest_setup_args(args: list[str]) -> list[str]:
    kept: list[str] = []
    i = 0
    while i < len(args):
        tok = args[i]
        if tok == "--cov":
            i += 2 if i + 1 < len(args) and not args[i + 1].startswith("-") else 1
        elif tok in PYTEST_DROP_VALUE:
            i += 2
        elif tok in PYTEST_KEEP_VALUE:
            kept.extend(args[i : i + 2])
            i += 2
        elif tok.startswith("-") and tok not in PYTEST_DROP_BARE:
            head = tok.split("=", 1)[0]
            if not head.startswith("--cov") and head not in PYTEST_DROP_VALUE:
                kept.append(tok)
            i += 1
        else:
            i += 1
    return kept


def _resolve_grouped_title(
    file: Path, test_name: str, group_calls: tuple[str, ...]
) -> str:
    if file.is_file():
        titles = extract_test_titles(file.read_text(errors="replace"), group_calls)
        for groups, title in titles:
            if title == test_name:
                return " ".join([*groups, title])
        if " > " in test_name or " › " in test_name:
            parts = tuple(
                p.strip() for p in test_name.replace(" › ", " > ").split(" > ")
            )
            for groups, title in titles:
                if (*groups, title)[-len(parts) :] == parts:
                    return " ".join([*groups, title])
    return test_name.replace(" › ", " ").replace(" > ", " ")


def _ensure_uv_no_sync(prefix: list[str]) -> list[str]:
    for idx, tok in enumerate(prefix):
        if Path(tok).name != "uv":
            continue
        j = idx + 1
        while j < len(prefix) and prefix[j].startswith("-"):
            j += 2 if prefix[j] in UV_GLOBAL_VALUE else 1
        if j < len(prefix) and prefix[j] == "run":
            tail = prefix[j + 1 :]
            if "--no-sync" not in tail:
                return [*prefix[: j + 1], "--no-sync", *tail]
            break
    return prefix


def poetry_venv(root_pkg: Path) -> Path | None:
    cmd = managed_command(["poetry", "env", "info", "--path"], root_pkg)
    done = subprocess.run(
        cmd, cwd=root_pkg, env=git_env(), capture_output=True, text=True, check=False
    )
    if done.returncode != 0:
        return None
    found = Path(done.stdout.strip())
    return found if found.is_dir() else None


def _pth_roots(site: Path, root_resolved: Path, tree_resolved: Path) -> list[str]:
    mapped: list[str] = []
    for pth in sorted(site.glob("*.pth")):
        for line in pth.read_text(errors="replace").splitlines():
            raw = line.strip()
            if not raw or raw.startswith(("#", "import ")):
                continue
            cand = Path(raw).resolve()
            if cand.is_relative_to(root_resolved):
                dst = tree_resolved / cand.relative_to(root_resolved)
                if dst.is_dir():
                    mapped.append(str(dst))
    return mapped


def _direct_url_roots(
    site: Path, root_resolved: Path, tree_resolved: Path
) -> list[str]:
    mapped: list[str] = []
    for info in sorted(site.glob("*.dist-info/direct_url.json")):
        try:
            data = json.loads(info.read_text())
        except (OSError, ValueError):
            continue
        if not (isinstance(data, dict) and data.get("dir_info", {}).get("editable")):
            continue
        url = str(data.get("url") or "")
        if not url.startswith("file://"):
            continue
        cand = Path(unquote(urlparse(url).path)).resolve()
        if cand.is_relative_to(root_resolved):
            dst = tree_resolved / cand.relative_to(root_resolved)
            mapped.extend(str(sub) for sub in (dst / "src", dst) if sub.is_dir())
    return mapped


def _editable_roots_from_site(
    site: Path, root_resolved: Path, tree_resolved: Path
) -> list[str]:
    return _pth_roots(site, root_resolved, tree_resolved) + _direct_url_roots(
        site, root_resolved, tree_resolved
    )


def _workspace_pythonpaths(root: Path, tree: Path, venv: Path | None) -> list[str]:
    if venv is None or not venv.is_dir():
        return []
    root_resolved, tree_resolved = root.resolve(), tree.resolve()
    paths: list[str] = []
    for site in sorted(venv.glob("lib/python*/site-packages")):
        if site.is_dir():
            paths.extend(_editable_roots_from_site(site, root_resolved, tree_resolved))
    return list(dict.fromkeys(paths))


def _python_shell_context(
    cmd: list[str], work_pkg: Path
) -> tuple[dict[str, str], Path, list[str], int] | None:
    shell_env: dict[str, str] = {}
    exec_cwd = work_pkg
    work_resolved = work_pkg.resolve()
    for seg in shell_segments(cmd):
        prefix_env, tokens = _split_env_prefix(seg)
        indices = [
            i for i, tok in enumerate(tokens) if Path(tok).name in {"pytest", "py.test"}
        ]
        if indices:
            shell_env.update(prefix_env)
            return shell_env, exec_cwd, tokens, indices[-1]
        if not tokens:
            shell_env.update(prefix_env)
        elif tokens[0] == "export":
            for tok in tokens[1:]:
                if match := ENV_ASSIGN.match(tok):
                    shell_env[match.group(1)] = match.group(2)
        elif tokens[0] == "cd" and len(tokens) == 2:
            cand = (exec_cwd / tokens[1]).resolve()
            if cand.is_relative_to(work_resolved):
                exec_cwd = work_pkg / cand.relative_to(work_resolved)
    return None


def _resolve_python_venv(
    root: Path,
    root_pkg: Path,
    launcher: list[str],
    env: dict[str, str],
    poetry_venv_fn: Callable[[Path], Path | None],
) -> Path | None:
    if launcher and Path(launcher[0]).name == "poetry":
        venv = poetry_venv_fn(root_pkg)
        if venv is not None:
            env["VIRTUAL_ENV"] = str(venv)
            env["PATH"] = f"{venv / 'bin'}{os.pathsep}{env.get('PATH', '')}"
        return venv
    if any(Path(t).name == "uv" for t in launcher):
        if custom := env.get("UV_PROJECT_ENVIRONMENT"):
            cand = Path(custom) if Path(custom).is_absolute() else root_pkg / custom
            if cand.is_dir():
                return cand
        for base in (root_pkg, root):
            if (cand := base / ".venv").is_dir():
                env.setdefault("UV_PROJECT_ENVIRONMENT", str(cand))
                return cand
    if active := env.get("VIRTUAL_ENV"):
        cand = Path(active)
        if cand.is_dir():
            return cand
    return None


def _filtered_addopts(work_cwd: Path, env: dict[str, str]) -> list[str]:
    cfg_opts = _pytest_setup_args(pytest_addopts(work_cwd)[1])
    if raw_env := env.get("PYTEST_ADDOPTS"):
        env_opts: list[str]
        try:
            env_opts = _pytest_setup_args(shlex.split(raw_env))
        except ValueError:
            env_opts = []
        if env_opts:
            env["PYTEST_ADDOPTS"] = shlex.join(env_opts)
        else:
            env.pop("PYTEST_ADDOPTS", None)
    return cfg_opts


def _python_command(
    root: Path,
    tree: Path,
    root_pkg: Path,
    work_pkg: Path,
    gate: Gate,
    rel: str,
    node_target: str,
    poetry_venv_fn: Callable[[Path], Path | None],
) -> tuple[list[str], dict[str, str], Path] | None:
    ctx = _python_shell_context(gate["command"], work_pkg)
    if ctx is None:
        return None
    shell_env, exec_cwd, tokens, idx = ctx
    env = test_env()
    env.update(shell_env)
    prefix = _ensure_uv_no_sync(managed_command(tokens[: idx + 1], root_pkg))
    setup = _pytest_setup_args(tokens[idx + 1 :])
    env.update(command_uv_env(prefix) or {})
    venv = _resolve_python_venv(root, root_pkg, tokens[: idx + 1], env, poetry_venv_fn)
    cfg_opts = _filtered_addopts(exec_cwd, env)
    target_rel = rel
    if exec_cwd != work_pkg:
        sub = exec_cwd.relative_to(work_pkg).as_posix()
        rel_path = PurePosixPath(rel)
        if rel_path.is_relative_to(PurePosixPath(sub)):
            target_rel = rel_path.relative_to(PurePosixPath(sub)).as_posix()
    paths = [str(work_pkg / "src")] if (work_pkg / "src").is_dir() else []
    paths.append(str(work_pkg))
    if exec_cwd != work_pkg:
        paths.append(str(exec_cwd))
    paths.extend(_workspace_pythonpaths(root, tree, venv))
    if old := env.get("PYTHONPATH"):
        paths.append(old)
    env["PYTHONPATH"] = os.pathsep.join(dict.fromkeys(paths))
    addopts_arg = f"addopts={shlex.join(cfg_opts)}"
    return (
        [*prefix, *setup, "-o", addopts_arg, "-q", f"{target_rel}::{node_target}"],
        env,
        exec_cwd,
    )


def _dart_is_browser(file: Path) -> bool:
    if not file.is_file():
        return False
    for line in file.read_text(errors="replace").splitlines():
        stripped = line.strip()
        if stripped.startswith("@TestOn(") and (
            "browser" in stripped or "chrome" in stripped
        ):
            return True
    return False


def _dart_setup_flags(cmd: list[str], *, include_platform: bool) -> list[str]:
    flags = DART_SETUP_VALUE | ({"--platform", "-p"} if include_platform else set())
    kept: list[str] = []
    for seg in shell_segments(cmd):
        take = False
        for tok in seg:
            if take:
                kept.append(tok)
                take = False
            elif tok in flags:
                kept.append(tok)
                take = True
            elif tok.split("=", 1)[0] in flags:
                kept.append(tok)
    return kept


def _dart_command(
    root_pkg: Path, work_pkg: Path, gate: Gate, rel: str, test_name: str
) -> list[str]:
    exact = _resolve_grouped_title(work_pkg / rel, test_name, DART_GROUPS)
    pattern = f"^{re.escape(exact)}$"
    segs = shell_segments(gate["command"])
    joined = " ".join(gate["command"])
    has_flutter = "flutter" in joined
    has_chrome = "--platform=chrome" in joined or "-p chrome" in joined
    mixed = has_chrome and len(segs) > 1
    if mixed and _dart_is_browser(work_pkg / rel):
        setup = _dart_setup_flags(gate["command"], include_platform=False)
        return [
            *managed_command(["dart"], root_pkg),
            "test",
            "--platform=chrome",
            *setup,
            "--reporter=json",
            rel,
            "--name",
            pattern,
        ]
    setup = _dart_setup_flags(gate["command"], include_platform=not mixed)
    runner = (
        [*managed_command(["flutter"], root_pkg), "test", "--no-pub"]
        if has_flutter
        else [*managed_command(["dart"], root_pkg), "test"]
    )
    return [*runner, *setup, "--reporter=json", rel, "--name", pattern]


def _swift_declaring_class(file: Path, test_name: str, fallback: str) -> str:
    if not file.is_file():
        return fallback
    current = fallback
    for line in file.read_text(errors="replace").splitlines():
        stripped = line.strip()
        for kw in ("class ", "struct "):
            if kw in stripped:
                after = stripped.partition(kw)[2].strip()
                ident = after.split(":", 1)[0].split("{", 1)[0].split("(", 1)[0].strip()
                if ident.isidentifier():
                    current = ident
        if f"func {test_name}(" in stripped or f"func {test_name} (" in stripped:
            return current
    return fallback


def _strip_xcode_coverage(tokens: list[str]) -> list[str]:
    out: list[str] = []
    skip = False
    for tok in tokens:
        if skip:
            skip = False
        elif tok in {"-enableCodeCoverage", "-resultBundlePath"}:
            skip = True
        else:
            out.append(tok)
    return out


def _pbxproj_target(text: str, rel_test: str) -> str | None:
    wanted = PurePosixPath(rel_test)
    exact_refs: set[str] = set()
    base_refs: set[str] = set()
    for match in PBX_FILE_REF.finditer(text):
        path_m = PBX_PATH.search(match.group(0))
        if not path_m:
            continue
        raw = path_m.group(1) or path_m.group(2) or ""
        if raw == rel_test or rel_test.endswith(f"/{raw}"):
            exact_refs.add(match.group(1))
        elif PurePosixPath(raw).name == wanted.name:
            base_refs.add(match.group(1))
    refs = exact_refs or base_refs
    if not refs:
        return None
    build_ids = {
        m.group(1)
        for m in PBX_BUILD_FILE.finditer(text)
        if (fr := PBX_FILE_REF_ID.search(m.group(0))) and fr.group(1) in refs
    }
    phase_ids = {
        m.group(1)
        for m in PBX_SOURCES.finditer(text)
        if (fl := PBX_FILES_LIST.search(m.group(0)))
        and bool(set(PBX_IDS.findall(fl.group(1))) & build_ids)
    }
    fallback: str | None = None
    for match in PBX_TARGET.finditer(text):
        block = match.group(0)
        ph = PBX_PHASES_LIST.search(block)
        nm = PBX_NAME.search(block)
        if not ph or not nm or not (set(PBX_IDS.findall(ph.group(1))) & phase_ids):
            continue
        name = nm.group(1) or nm.group(2)
        if "unit-test" in block or "ui-testing" in block:
            return name
        fallback = fallback or name
    return fallback


def _xcode_target_for(root_pkg: Path, work_pkg: Path, rel_test: str) -> str:
    for folder in (work_pkg, root_pkg):
        if not folder.is_dir():
            continue
        for proj in sorted(folder.glob("*.xcodeproj")):
            pbx = proj / "project.pbxproj"
            if pbx.is_file():
                found = _pbxproj_target(pbx.read_text(errors="replace"), rel_test)
                if found:
                    return found
    return PurePosixPath(rel_test).parts[0]


def _xcode_command(cmd: list[str], selector: str) -> list[str] | None:
    bundle_args = ["-resultBundlePath", XCODE_RESULT_BUNDLE]
    if _is_shell_wrapper(cmd):
        script = cmd[2]
        for cut in ("; xcrun xcresulttool", "; xcrun xccov"):
            script = script.split(cut, 1)[0]
        script = XCODE_COV_FLAG.sub("", script)
        script = XCODE_RESULT_FLAG.sub("", script)
        added = f"-resultBundlePath {XCODE_RESULT_BUNDLE} {shlex.quote(selector)}"
        script = XCODEBUILD_TEST.sub(
            lambda m: f"xcodebuild{m.group(1)}test {added}", script, count=1
        )
        return [cmd[0], cmd[1], script, *cmd[3:]]
    cleaned = _strip_xcode_coverage(cmd)
    if "test" in cleaned:
        at = cleaned.index("test") + 1
        return [*cleaned[:at], *bundle_args, selector, *cleaned[at:]]
    return None


def _swift_command(
    root_pkg: Path, work_pkg: Path, gate: Gate, rel_test: str, test_name: str
) -> list[str] | None:
    cmd = gate["command"]
    joined = " ".join(cmd)
    src = (
        work_pkg / rel_test if (work_pkg / rel_test).is_file() else root_pkg / rel_test
    )
    cls = _swift_declaring_class(src, test_name, PurePosixPath(rel_test).stem)
    if "xcodebuild" in joined:
        target = _xcode_target_for(root_pkg, work_pkg, rel_test)
        return _xcode_command(cmd, f"-only-testing:{target}/{cls}/{test_name}")
    if any(Path(seg[0]).name == "swift" for seg in shell_segments(cmd)):
        return [
            *managed_command(["swift"], root_pkg),
            "test",
            "--filter",
            rf"(^|\.){re.escape(cls)}/{re.escape(test_name)}(\(\))?$",
        ]
    return None


def build_run(
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate,
    test_path: str,
    test_name: str,
    node_target: str,
    *,
    poetry_venv_fn: Callable[[Path], Path | None] = poetry_venv,
) -> tuple[list[str], dict[str, str], Path] | None:
    """Build `(command, env, cwd)` for a single pre-fix test across Python, Bun, Dart/Flutter, or Swift."""
    pkg = group["path"]
    root_pkg, work_pkg = root / pkg, tree / pkg
    rel = (
        test_path
        if pkg == "."
        else PurePosixPath(test_path).relative_to(PurePosixPath(pkg)).as_posix()
    )
    lang = group.get("language")
    if lang == "python":
        return _python_command(
            root,
            tree,
            root_pkg,
            work_pkg,
            gate,
            rel,
            node_target,
            poetry_venv_fn,
        )
    if lang == "javascript":
        args, resolved_dir = bun_invocation(gate["command"], root_pkg)
        if not args or Path(args[0]).name != "bun" or "test" not in args[1:]:
            return None
        root_resolved = root.resolve()
        sub_rel = resolved_dir.resolve().relative_to(root_resolved)
        exec_cwd = tree / sub_rel
        sub_posix = sub_rel.as_posix()
        js_rel = (
            test_path
            if sub_posix == "."
            else PurePosixPath(test_path)
            .relative_to(PurePosixPath(sub_posix))
            .as_posix()
        )
        test_idx = args.index("test", 1)
        pre_setup = _bun_setup_flags(args[1:test_idx])
        post_setup = _bun_setup_flags(args[test_idx + 1 :])
        exact = _resolve_grouped_title(exec_cwd / js_rel, test_name, JS_GROUPS)
        cmd = [
            *managed_command(["bun"], resolved_dir),
            *pre_setup,
            "test",
            *post_setup,
            js_rel,
            "-t",
            f"^{re.escape(exact)}$",
        ]
        return cmd, test_env(), exec_cwd
    if lang == "dart":
        return (
            _dart_command(root_pkg, work_pkg, gate, rel, test_name),
            test_env(),
            work_pkg,
        )
    if lang == "swift":
        built = _swift_command(root_pkg, work_pkg, gate, rel, test_name)
        return None if built is None else (built, test_env(), work_pkg)
    return None
