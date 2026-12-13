"""Build single-test commands and prepare stack dependencies for pre-fix Regression red checks (#1106)."""

import json
import os
import re
import shlex
import shutil
import subprocess
import tomllib
from collections.abc import Mapping
from pathlib import Path, PurePosixPath
from urllib.parse import unquote, urlparse

from gate_config import Gate, Group
from gitleaks_scan import ROLE_ENVIRONMENT
from process_group import GIT_ENV_STRIP
from project_setup import package_script_invocation
from regression_swift import (
    XCODE_RESULT_BUNDLE,
    swift_command,
    sync_xcode_test_sources,
)
from shard_discovery import _addopts_from_table, _pytest_table, pytest_addopts
from test_boundaries import DART_GROUPS, JS_GROUPS, match_test_title
from tool_setup import command_uv_env, managed_command

SHELL_SPLIT = re.compile(r"\s*(?:&&|;)\s*")
SHELL_TOKEN_SPLIT = re.compile(r"(\s*(?:&&|;)\s*)")
ENV_ASSIGN = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*)=(.*)$")
SHELL_ENV_LEAD = re.compile(
    r"^(\s*(?:env\s+)?(?:[A-Za-z_][A-Za-z0-9_]*=(?:'[^']*'|\"(?:\\.|[^\"\\])*\"|\S+)\s+)*)"
)
SHELL_VAR_REF = re.compile(
    r"\$(?:\{([A-Za-z_][A-Za-z0-9_]*)\}|([A-Za-z_][A-Za-z0-9_]*))"
)
QUIET_FLAG = re.compile(r"^-q+$")
SHELL_NAMES = frozenset({"sh", "bash", "zsh"})
SHELL_DYNAMIC = ("$", "`")
PY_JUNIT_FILE = "_he_junit.xml"
PY_ISOLATE_CODE = (
    "import os, sys\n"
    "from pathlib import Path\n"
    "_r = Path(os.environ['_HARD_ENG_LIVE_ROOT']).resolve() if os.environ.get('_HARD_ENG_LIVE_ROOT') else None\n"
    "_v = Path(os.environ['_HARD_ENG_LIVE_VENV']).resolve() if os.environ.get('_HARD_ENG_LIVE_VENV') else (Path(sys.prefix).resolve() if sys.prefix != sys.base_prefix else None)\n"
    "_h = Path(__file__).resolve().parent\n"
    "def _live(p):\n"
    "    if not p or _r is None:\n"
    "        return False\n"
    "    try:\n"
    "        q = Path(p).resolve()\n"
    "    except OSError:\n"
    "        return False\n"
    "    return q != _h and q.is_relative_to(_r) and (_v is None or not q.is_relative_to(_v))\n"
    "if _r is not None:\n"
    "    sys.path[:] = [p for p in sys.path if not _live(p)]\n"
    "    sys.meta_path[:] = [f for f in sys.meta_path if not getattr(f, '__module__', '').startswith('__editable__')]\n"
)
UV_GLOBAL_VALUE = frozenset(
    {"--directory", "--project", "--config-file", "--cache-dir", "--color"}
    | {"--python-preference", "--default-index", "--index", "--index-url"}
    | {"--extra-index-url", "--find-links", "--allow-insecure-host"}
)
SHELL_ASSIGN_TOK = re.compile(
    r"([A-Za-z_][A-Za-z0-9_]*)=(?:'[^']*'|\"(?:\\.|[^\"\\])*\"|\S+)"
)
__all__ = ["XCODE_RESULT_BUNDLE", "sync_xcode_test_sources"]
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
    if i < len(tokens) and Path(tokens[i]).name == "env":
        j = i + 1
        env_vars: dict[str, str] = {}
        while j < len(tokens) and (match := ENV_ASSIGN.match(tokens[j])):
            env_vars[match.group(1)] = match.group(2)
            j += 1
        if env_vars and j < len(tokens):
            assigned.update(env_vars)
            return assigned, tokens[j:]
    return assigned, tokens[i:]


def _expand_shell_value(raw: str, base_cwd: Path, env: Mapping[str, str]) -> str:
    if "$" not in raw:
        return raw
    lookup = {**env, "PWD": str(base_cwd.resolve())}
    return SHELL_VAR_REF.sub(
        lambda m: lookup.get(m.group(1) or m.group(2) or "", m.group(0)), raw
    )


def _expand_shell_env(
    raw_env: Mapping[str, str], base_cwd: Path, base_env: Mapping[str, str]
) -> dict[str, str]:
    merged = dict(base_env)
    expanded: dict[str, str] = {}
    for key, val in raw_env.items():
        val_exp = _expand_shell_value(val, base_cwd, merged)
        expanded[key] = val_exp
        merged[key] = val_exp
    return expanded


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


def bun_parts(cmd: list[str], root_pkg: Path) -> tuple[dict[str, str], list[str], Path]:
    args, resolved = bun_invocation(cmd, root_pkg)
    bun_env, clean = _split_env_prefix(args)
    return bun_env, clean, resolved


def supported_runner(root_pkg: Path, group: Group, gate: Gate) -> bool:
    lang = group.get("language")
    cmd = gate["command"]
    if lang == "python":
        return pytest_tokens(cmd) is not None
    if lang == "javascript":
        _, args, _ = bun_parts(cmd, root_pkg)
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


def _bunfig_overlays(
    base_dir: Path, root_pkg: Path, args: list[str]
) -> list[tuple[Path, str]]:
    found: list[tuple[Path, str]] = []
    cfgs = [base_dir / p for p in _flag_values(args, frozenset({"--config", "-c"}))]
    cfgs.extend(
        folder / "bunfig.toml" for folder in dict.fromkeys((base_dir, root_pkg))
    )
    for cfg in cfgs:
        if not cfg.is_file():
            continue
        found.append((cfg.parent, cfg.name))
        try:
            data = tomllib.loads(cfg.read_text(errors="replace"))
        except (OSError, tomllib.TOMLDecodeError):
            continue
        tbl = data.get("test")
        preload = tbl.get("preload") if isinstance(tbl, dict) else None
        if isinstance(preload, str) and preload:
            found.append((cfg.parent, preload))
        elif isinstance(preload, list):
            found.extend((cfg.parent, p) for p in preload if isinstance(p, str) and p)
    return found


def setup_overlay_paths(root: Path, group: Group, gate: Gate) -> set[str]:
    lang = group.get("language")
    root_pkg = root / group["path"]
    entries: list[tuple[Path, str]] = []
    if lang == "javascript":
        bun_env, args, base_dir = bun_parts(gate["command"], root_pkg)
        exp_env = _expand_shell_env(bun_env, base_dir, os.environ)
        entries.extend(
            (base_dir, _expand_shell_value(p, base_dir, exp_env))
            for p in _flag_values(args, BUN_FILE_FLAGS)
        )
        entries.extend(_bunfig_overlays(base_dir, root_pkg, args))
    elif lang == "python":
        for shell_env, exec_cwd, tokens, idx, _ in _python_shell_contexts(
            gate["command"], root_pkg
        ):
            exp_env = _expand_shell_env(shell_env, exec_cwd, os.environ)
            entries.extend(
                (exec_cwd, _expand_shell_value(p, exec_cwd, exp_env))
                for p in _flag_values(tokens[idx + 1 :], PYTEST_CONFIG_FLAGS)
            )
    elif lang == "dart":
        for seg in shell_segments(gate["command"]):
            entries.extend((root_pkg, p) for p in _flag_values(seg, DART_FILE_FLAGS))
    paths: set[str] = set()
    root_resolved = root.resolve()
    for base_dir, raw in entries:
        candidate = (Path(raw) if Path(raw).is_absolute() else base_dir / raw).resolve()
        if candidate.is_relative_to(root_resolved):
            paths.add(candidate.relative_to(root_resolved).as_posix())
    return paths


def _keep_flags(
    args: list[str],
    value_flags: frozenset[str],
    bare_flags: frozenset[str] = frozenset(),
) -> list[str]:
    kept: list[str] = []
    take = False
    for tok in args:
        if take:
            kept.append(tok)
            take = False
        elif tok in value_flags:
            kept.append(tok)
            take = True
        elif tok.split("=", 1)[0] in value_flags or tok in bare_flags:
            kept.append(tok)
    return kept


def pytest_split_args(args: list[str]) -> tuple[list[str], list[str]]:
    """Split pytest arguments into `(kept_setup_flags, positional_paths)`."""
    kept: list[str] = []
    paths: list[str] = []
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
        elif (
            tok.startswith("-")
            and tok not in PYTEST_DROP_BARE
            and not QUIET_FLAG.match(tok)
        ):
            head = tok.split("=", 1)[0]
            if not head.startswith("--cov") and head not in PYTEST_DROP_VALUE:
                kept.append(tok)
            i += 1
        elif not tok.startswith("-"):
            paths.append(tok.split("::", 1)[0])
            i += 1
        else:
            i += 1
    return kept, paths


def _resolve_grouped_title(
    file: Path, test_name: str, group_calls: tuple[str, ...]
) -> str:
    if file.is_file():
        matched = match_test_title(
            file.read_text(errors="replace"),
            test_name,
            is_dart=group_calls == DART_GROUPS,
            require_caps=False,
        )
        if matched is not None:
            return matched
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


def _workspace_pythonpaths(root: Path, tree: Path, venv: Path | None) -> list[str]:
    if venv is None or not venv.is_dir():
        return []
    root_resolved, tree_resolved = root.resolve(), tree.resolve()
    paths: list[str] = []
    for site in sorted(venv.glob("lib/python*/site-packages")):
        if site.is_dir():
            paths.extend(_pth_roots(site, root_resolved, tree_resolved))
            paths.extend(_direct_url_roots(site, root_resolved, tree_resolved))
    return list(dict.fromkeys(paths))


def _python_shell_contexts(
    cmd: list[str], work_pkg: Path
) -> list[tuple[dict[str, str], Path, list[str], int, int]]:
    shell_env: dict[str, str] = {}
    exec_cwd = work_pkg
    work_resolved = work_pkg.resolve()
    found: list[tuple[dict[str, str], Path, list[str], int, int]] = []
    for seg_idx, seg in enumerate(shell_segments(cmd)):
        prefix_env, tokens = _split_env_prefix(seg)
        indices = [
            i for i, tok in enumerate(tokens) if Path(tok).name in {"pytest", "py.test"}
        ]
        if indices:
            found.append(
                ({**shell_env, **prefix_env}, exec_cwd, tokens, indices[-1], seg_idx)
            )
            continue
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
    return found


def _python_shell_context(
    cmd: list[str], work_pkg: Path, rel: str | None = None
) -> tuple[dict[str, str], Path, list[str], int, int] | None:
    contexts = _python_shell_contexts(cmd, work_pkg)
    if not contexts:
        return None
    if len(contexts) == 1 or rel is None:
        return contexts[0]
    rel_path = PurePosixPath(rel)
    best: tuple[int, tuple[dict[str, str], Path, list[str], int, int]] | None = None
    for ctx in contexts:
        _, exec_cwd, tokens, idx, _ = ctx
        sub = PurePosixPath(exec_cwd.relative_to(work_pkg).as_posix())
        pos = pytest_split_args(tokens[idx + 1 :])[1]
        score = 1 if not pos else 0
        for raw in pos:
            target = PurePosixPath(raw) if sub == PurePosixPath(".") else sub / raw
            if rel_path == target or rel_path.is_relative_to(target):
                score = max(score, 2 + len(target.parts))
        if best is None or score > best[0]:
            best = (score, ctx)
    return best[1] if best is not None else contexts[0]


def _venv_from_executable(launcher: list[str], env: Mapping[str, str]) -> Path | None:
    if not launcher:
        return None
    exe = launcher[0]
    found = exe if Path(exe).is_file() else shutil.which(exe, path=env.get("PATH"))
    if not found:
        return None
    cand = Path(found).parent.parent
    return cand if (cand / "pyvenv.cfg").is_file() else None


def _uv_venv(
    root: Path,
    root_pkg: Path,
    live_cwd: Path,
    env: dict[str, str],
    raw_uv_env: str | None,
) -> Path | None:
    if custom := raw_uv_env or env.get("UV_PROJECT_ENVIRONMENT"):
        exp = _expand_shell_value(custom, live_cwd, env)
        roots = (
            (Path(exp),)
            if Path(exp).is_absolute()
            else (live_cwd / exp, root_pkg / exp, root / exp)
        )
        for cand in (p.resolve() for p in roots):
            if cand.is_dir():
                env["UV_PROJECT_ENVIRONMENT"] = str(cand)
                return cand
    for base in (root_pkg, root):
        if (cand := base / ".venv").is_dir():
            env.setdefault("UV_PROJECT_ENVIRONMENT", str(cand))
            return cand
    return None


def _resolve_python_venv(
    root: Path,
    root_pkg: Path,
    live_cwd: Path,
    launcher: list[str],
    env: dict[str, str],
    raw_uv_env: str | None,
) -> Path | None:
    if launcher and Path(launcher[0]).name == "poetry":
        venv = poetry_venv(root_pkg)
        if venv is not None:
            env["VIRTUAL_ENV"] = str(venv)
            env["PATH"] = f"{venv / 'bin'}{os.pathsep}{env.get('PATH', '')}"
        return venv
    if any(Path(t).name == "uv" for t in launcher) and (
        venv := _uv_venv(root, root_pkg, live_cwd, env, raw_uv_env)
    ):
        return venv
    if active := env.get("VIRTUAL_ENV"):
        cand = Path(active)
        if cand.is_dir():
            return cand
    return _venv_from_executable(launcher, env)


def _filtered_addopts(
    work_cwd: Path,
    setup_args: list[str],
    env: dict[str, str],
    shell_lookup: Mapping[str, str],
) -> list[str]:
    cfg_paths = _flag_values(setup_args, PYTEST_CONFIG_FLAGS)
    raw_cfg: list[str] | None = None
    if cfg_paths:
        exp = _expand_shell_value(cfg_paths[-1], work_cwd, shell_lookup)
        cfg_file = Path(exp)
        cfg_file = cfg_file if cfg_file.is_absolute() else work_cwd / cfg_file
        if cfg_file.is_file():
            try:
                table = _pytest_table(cfg_file)
            except (OSError, ValueError):
                table = None
            raw_cfg = _addopts_from_table(table) if table is not None else []
    cfg_opts = pytest_split_args(
        pytest_addopts(work_cwd)[1] if raw_cfg is None else raw_cfg
    )[0]
    if raw_env := env.get("PYTEST_ADDOPTS"):
        env_opts: list[str]
        try:
            env_opts = pytest_split_args(shlex.split(raw_env))[0]
        except ValueError:
            env_opts = []
        if env_opts:
            env["PYTEST_ADDOPTS"] = shlex.join(env_opts)
        else:
            env.pop("PYTEST_ADDOPTS", None)
    return cfg_opts


def _remap_inherited_pythonpath(
    raw: str, root_resolved: Path, tree_resolved: Path, venv: Path | None
) -> list[str]:
    venv_res = venv.resolve() if venv is not None else None
    out: list[str] = []
    for entry in raw.split(os.pathsep):
        if not entry:
            continue
        try:
            resolved = Path(entry).resolve()
        except OSError:
            continue
        if resolved.is_relative_to(root_resolved) and (
            venv_res is None or not resolved.is_relative_to(venv_res)
        ):
            mapped = tree_resolved / resolved.relative_to(root_resolved)
            if mapped.is_dir():
                out.append(str(mapped))
        else:
            out.append(entry)
    return out


def _shell_quote_arg(tok: str) -> str:
    if any(ch in tok for ch in SHELL_DYNAMIC):
        return '"' + tok.replace("\\", "\\\\").replace('"', '\\"') + '"'
    return shlex.quote(tok)


def _rewrite_shell_assigns(
    text: str, guard_prefix: str, resolved_venv: Path | None
) -> str:
    def repl(match: re.Match[str]) -> str:
        full, key = match.group(0), match.group(1)
        if key == "UV_PROJECT_ENVIRONMENT":
            if resolved_venv is None:
                return full
            return f"UV_PROJECT_ENVIRONMENT={shlex.quote(str(resolved_venv))}"
        if key == "PYTHONPATH":
            val = full.partition("=")[2]
            return f'PYTHONPATH="{guard_prefix}":' + val + ':"${PYTHONPATH}"'
        if key == "PYTEST_ADDOPTS":
            val = full.partition("=")[2]
            parsed: list[str]
            try:
                raw_tokens = shlex.split(val)
                parsed = (
                    shlex.split(raw_tokens[0]) if len(raw_tokens) == 1 else raw_tokens
                )
            except ValueError:
                parsed = []
            kept = pytest_split_args(parsed)[0]
            return f"PYTEST_ADDOPTS={_shell_quote_arg(' '.join(kept))}"
        return full

    return SHELL_ASSIGN_TOK.sub(repl, text)


def _rewrite_shell_pytest(
    script: str,
    shell_args: list[str],
    literal_args: list[str],
    guard_dir: Path,
    resolved_venv: Path | None,
    target_seg: int,
) -> str:
    pieces = SHELL_TOKEN_SPLIT.split(script)
    rendered = " ".join(
        [
            *(_shell_quote_arg(t) for t in shell_args),
            *(shlex.quote(t) for t in literal_args),
        ]
    )
    guard_str = str(guard_dir)
    kept: list[str] = []
    seg_no = 0
    for i in range(0, len(pieces), 2):
        seg = pieces[i]
        sep = pieces[i - 1] if i > 0 else ""
        tokens: list[str]
        try:
            tokens = shlex.split(seg)
        except ValueError:
            tokens = []
        if not tokens:
            continue
        _, clean = _split_env_prefix(tokens)
        is_pytest = any(Path(tok).name in {"pytest", "py.test"} for tok in clean)
        if seg_no == target_seg:
            lead = SHELL_ENV_LEAD.match(seg)
            raw_lead = lead.group(1) if lead else ""
            cleaned = _rewrite_shell_assigns(raw_lead, guard_str, resolved_venv).strip()
            body = f"{cleaned} {rendered}" if cleaned else rendered
            if kept and sep:
                kept.append(sep)
            kept.append(body)
            break
        if not is_pytest:
            if kept and sep:
                kept.append(sep)
            kept.append(_rewrite_shell_assigns(seg, guard_str, resolved_venv))
        seg_no += 1
    return "".join(kept)


def _setup_py_isolation(
    root: Path,
    tree: Path,
    work_pkg: Path,
    exec_cwd: Path,
    venv: Path | None,
    env: dict[str, str],
) -> tuple[str, Path]:
    root_res, tree_res = root.resolve(), tree.resolve()
    guard_dir = tree_res.parent / "_he_py"
    guard_dir.mkdir(parents=True, exist_ok=True)
    (guard_dir / "sitecustomize.py").write_text(PY_ISOLATE_CODE)
    env["_HARD_ENG_LIVE_ROOT"] = str(root_res)
    env["_HARD_ENG_LIVE_VENV"] = str(venv.resolve()) if venv is not None else ""
    paths = [str(work_pkg / "src")] if (work_pkg / "src").is_dir() else []
    paths.append(str(work_pkg))
    if exec_cwd != work_pkg:
        paths.append(str(exec_cwd))
    paths.extend(_workspace_pythonpaths(root, tree, venv))
    paths.append(str(guard_dir))
    if old := env.get("PYTHONPATH"):
        paths.extend(_remap_inherited_pythonpath(old, root_res, tree_res, venv))
    env["PYTHONPATH"] = os.pathsep.join(dict.fromkeys(paths))
    return str(tree_res.parent / PY_JUNIT_FILE), guard_dir


def _python_command(
    root: Path,
    tree: Path,
    root_pkg: Path,
    work_pkg: Path,
    gate: Gate,
    rel: str,
    node_target: str,
) -> tuple[list[str], dict[str, str], Path] | None:
    ctx = _python_shell_context(gate["command"], work_pkg, rel)
    if ctx is None:
        return None
    shell_env, exec_cwd, tokens, idx, seg_idx = ctx
    keep_shell = _is_shell_wrapper(gate["command"]) and any(
        ch in gate["command"][2] for ch in SHELL_DYNAMIC
    )
    env = test_env()
    live_cwd = (
        root_pkg / exec_cwd.relative_to(work_pkg) if exec_cwd != work_pkg else root_pkg
    )
    exp_live_env = _expand_shell_env(shell_env, live_cwd, env)
    exp_work_env = _expand_shell_env(shell_env, exec_cwd, env)
    if not keep_shell:
        env.update(exp_work_env)
    prefix = _ensure_uv_no_sync(managed_command(tokens[: idx + 1], root_pkg))
    setup = pytest_split_args(tokens[idx + 1 :])[0]
    env.update(command_uv_env(prefix) or {})
    venv = _resolve_python_venv(
        root,
        root_pkg,
        live_cwd,
        tokens[: idx + 1],
        env,
        exp_live_env.get("UV_PROJECT_ENVIRONMENT"),
    )
    cfg_opts = _filtered_addopts(exec_cwd, setup, env, {**env, **exp_work_env})
    target_rel = rel
    if exec_cwd != work_pkg:
        sub = PurePosixPath(exec_cwd.relative_to(work_pkg).as_posix())
        if PurePosixPath(rel).is_relative_to(sub):
            target_rel = PurePosixPath(rel).relative_to(sub).as_posix()
    junit_xml, guard_dir = _setup_py_isolation(
        root, tree, work_pkg, exec_cwd, venv, env
    )
    shell_args = [*prefix, *setup]
    literal_args = [
        f"--junitxml={junit_xml}",
        "-o",
        f"addopts={shlex.join(cfg_opts)}",
        "-q",
        f"{target_rel}::{node_target}",
    ]
    if keep_shell:
        rebuilt = _rewrite_shell_pytest(
            gate["command"][2], shell_args, literal_args, guard_dir, venv, seg_idx
        )
        return (
            [gate["command"][0], gate["command"][1], rebuilt, *gate["command"][3:]],
            env,
            work_pkg,
        )
    return [*shell_args, *literal_args], env, exec_cwd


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
    return [tok for seg in shell_segments(cmd) for tok in _keep_flags(seg, flags)]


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


def _rel_to(path: str, base: str) -> str:
    return (
        path
        if base == "."
        else PurePosixPath(path).relative_to(PurePosixPath(base)).as_posix()
    )


def _bun_command(
    root: Path,
    tree: Path,
    root_pkg: Path,
    gate: Gate,
    test_path: str,
    test_name: str,
) -> tuple[list[str], dict[str, str], Path] | None:
    bun_env, args, resolved_dir = bun_parts(gate["command"], root_pkg)
    if not args or Path(args[0]).name != "bun" or "test" not in args[1:]:
        return None
    sub_rel = resolved_dir.resolve().relative_to(root.resolve())
    exec_cwd = tree / sub_rel
    js_rel = _rel_to(test_path, sub_rel.as_posix())
    test_idx = args.index("test", 1)
    exact = _resolve_grouped_title(exec_cwd / js_rel, test_name, JS_GROUPS)
    cmd = [
        *managed_command(["bun"], resolved_dir),
        *_keep_flags(args[1:test_idx], BUN_VALUE_FLAGS, BUN_BARE_FLAGS),
        "test",
        *_keep_flags(args[test_idx + 1 :], BUN_VALUE_FLAGS, BUN_BARE_FLAGS),
        js_rel,
        "-t",
        f"^{re.escape(exact)}$",
    ]
    env = test_env()
    exp_env = _expand_shell_env(bun_env, exec_cwd, env)
    if any("`" in val or "$(" in val for val in exp_env.values()):
        assigns = " ".join(f"{k}={_shell_quote_arg(v)}" for k, v in bun_env.items())
        return ["sh", "-c", f"{assigns} {shlex.join(cmd)}"], env, exec_cwd
    env.update(exp_env)
    return cmd, env, exec_cwd


def pytest_selects_test(
    root: Path, group: Group, gate: Gate, test_path: str, node: str
) -> bool | None:
    """True if this pytest gate's `-m`/`-k` filters select `test_path::node` at HEAD, False if deselected, None if unfiltered/inconclusive."""
    root_pkg = root / group["path"]
    rel = _rel_to(test_path, group["path"])
    ctx = _python_shell_context(gate["command"], root_pkg, rel)
    if ctx is None:
        return None
    shell_env, exec_cwd, tokens, idx, _ = ctx
    mk = _keep_flags(tokens[idx + 1 :], frozenset({"-m", "-k"}))
    if not mk:
        return None
    env = test_env()
    exp_env = _expand_shell_env(shell_env, exec_cwd, env)
    env.update(exp_env)
    prefix = _ensure_uv_no_sync(managed_command(tokens[: idx + 1], root_pkg))
    setup = pytest_split_args(tokens[idx + 1 :])[0]
    env.update(command_uv_env(prefix) or {})
    _resolve_python_venv(
        root,
        root_pkg,
        exec_cwd,
        tokens[: idx + 1],
        env,
        exp_env.get("UV_PROJECT_ENVIRONMENT"),
    )
    cfg_opts = _filtered_addopts(exec_cwd, setup, env, env)
    target_rel = rel
    if exec_cwd != root_pkg:
        sub = PurePosixPath(exec_cwd.relative_to(root_pkg).as_posix())
        if PurePosixPath(rel).is_relative_to(sub):
            target_rel = PurePosixPath(rel).relative_to(sub).as_posix()
    cmd = [
        *prefix,
        *setup,
        *mk,
        "-o",
        f"addopts={shlex.join(cfg_opts)}",
        "--collect-only",
        "-q",
        f"{target_rel}::{node}",
    ]
    try:
        done = subprocess.run(
            cmd,
            cwd=exec_cwd,
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    return True if done.returncode == 0 else (False if done.returncode == 5 else None)


def build_run(
    root: Path,
    tree: Path,
    group: Group,
    gate: Gate,
    test_path: str,
    test_name: str,
    node_target: str,
) -> tuple[list[str], dict[str, str], Path] | None:
    """Build `(command, env, cwd)` for a single pre-fix test across Python, Bun, Dart/Flutter, or Swift."""
    pkg = group["path"]
    root_pkg, work_pkg = root / pkg, tree / pkg
    rel = _rel_to(test_path, pkg)
    lang = group.get("language")
    if lang == "python":
        return _python_command(root, tree, root_pkg, work_pkg, gate, rel, node_target)
    if lang == "javascript":
        return _bun_command(root, tree, root_pkg, gate, test_path, test_name)
    if lang == "dart":
        return (
            _dart_command(root_pkg, work_pkg, gate, rel, test_name),
            test_env(),
            work_pkg,
        )
    if lang == "swift":
        built = swift_command(
            root_pkg,
            work_pkg,
            gate,
            rel,
            test_name,
            is_shell=_is_shell_wrapper,
            segments=shell_segments,
        )
        return None if built is None else (built, test_env(), work_pkg)
    return None
