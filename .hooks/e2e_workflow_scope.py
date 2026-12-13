"""Hosted E2E workflow command parsing, package-script expansion, target detection and spec scoping."""

import json
import posixpath
import re
from pathlib import PurePosixPath

from e2e_accounts import (
    HOSTED_TARGET_WORD,
    HOSTED_URL_RE,
    config_is_hosted,
    config_test_dirs,
)
from e2e_ports import (
    DELEGATED_SCRIPT,
    E2E_SCRIPT_KEY,
    E2E_SCRIPT_STEM,
    is_e2e_config,
    manifest_scripts,
    strip_comments,
)

E2E_JOB_RE = re.compile(r"\b(?:playwright|cypress|e2e)\b", re.IGNORECASE)
DEFAULT_E2E_CONFIG = re.compile(
    r"^(?:playwright|cypress)\.config\.[^/]+$", re.IGNORECASE
)
LOCAL_URL_RE = re.compile(
    r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?::|/|\s|['\"`]|$)",
    re.IGNORECASE,
)
TARGET_KEY = re.compile(
    r"(?:^|_)(?:BASE_?URL|APP_URL|SITE_URL|TARGET_URL|STAGING_URL|PREVIEW_URL|PROD_URL|DEPLOYED_URL|HOSTED_URL)$"
    r"|^(?:E2E|PLAYWRIGHT|CYPRESS)_(?:BASE_?|APP_|SITE_|TARGET_|STAGING_|PREVIEW_|PROD_|DEPLOYED_|HOSTED_)?URL$",
    re.IGNORECASE,
)
TARGET_FLAG = re.compile(r"--(?:base-?url|baseURL)[= ]+(\S+)", re.IGNORECASE)
CYPRESS_CONFIG_URL = re.compile(
    r"""--config(?:=|\s+)['"]?[^'"\n]*\bbaseUrl\s*=\s*([^\s,'"]+)""",
    re.IGNORECASE,
)
CONFIG_FLAG = re.compile(r"(?:--config|-c)(?:=|\s+)['\"]?([^\s'\"]+)['\"]?")
PROJECT_FLAG = re.compile(r"--project(?:=|\s+)['\"]?([^\s'\"]+)['\"]?")
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
PY_SKIP_FLAGS = frozenset({"-u", "-B", "-E", "-s", "-S", "-O", "-OO", "-I"})
UV_DIR_FLAGS = frozenset({"-C", "--directory"})
UV_RUN_VALUE_FLAGS = (
    UV_DIR_FLAGS
    | frozenset({"-f", "-p", "--cache-dir", "--config-file", "--default-index"})
    | frozenset({"--env-file", "--exclude-newer", "--extra", "--extra-index-url"})
    | frozenset({"--find-links", "--group", "--index", "--index-url", "--link-mode"})
    | frozenset({"--package", "--prerelease", "--project", "--python", "--resolution"})
    | frozenset({"--with", "--with-editable", "--with-requirements"})
)
RUNNER_VALUE_FLAGS = (
    frozenset({"-b", "-c", "-C", "-e", "-g", "-j", "-k", "-m", "-n", "-o", "-p"})
    | frozenset({"--base-url", "--browser", "--confcutdir", "--config"})
    | frozenset({"--config-file", "--env", "--global-timeout", "--grep"})
    | frozenset({"--grep-invert", "--junitxml", "--max-failures", "--output"})
    | frozenset({"--port", "--project", "--repeat-each", "--reporter"})
    | frozenset({"--reporter-options", "--retries", "--rootdir", "--shard"})
    | frozenset({"--timeout", "--trace", "--tsconfig", "--workers"})
)
PKG_DIR_FLAGS = frozenset({"-C", "--cwd", "--dir", "--prefix"})
PKG_MGR_VALUE_FLAGS = PKG_DIR_FLAGS | frozenset({"-w", "--workspace"})
WORKSPACE_HARD_ENG = re.compile(
    r"^(?:\$GITHUB_WORKSPACE|\$\{GITHUB_WORKSPACE\}|\$\{\{\s*github\.workspace\s*\}\})/\.hooks/hard-eng\.py$"
)
PkgInfo = tuple[dict[str, dict[str, str]], dict[str, set[str]]]


def str_env(mapping: object) -> dict[str, str]:
    if not isinstance(mapping, dict):
        return {}
    out: dict[str, str] = {}
    for k, v in mapping.items():
        if v is not None:
            out[str(k)] = str(v)
    return out


def defaults_working_dir(mapping: dict[object, object]) -> str:
    defaults = mapping.get("defaults")
    run = defaults.get("run") if isinstance(defaults, dict) else None
    wd = run.get("working-directory") if isinstance(run, dict) else None
    return wd.strip() if isinstance(wd, str) else ""


def step_working_dir(step: dict[object, object], default_wd: str) -> str:
    wd = step.get("working-directory")
    return wd.strip() if isinstance(wd, str) and wd.strip() else default_wd


def join_wd(wd: str, raw: str) -> str:
    joined = posixpath.join(wd, raw) if wd else raw
    return posixpath.normpath(joined).strip("/")


def norm_wd_key(wd: str) -> str:
    normed = posixpath.normpath(wd).strip("/") if wd else ""
    return "" if normed == "." else normed


def job_steps(job: dict[object, object]) -> list[dict[object, object]]:
    listed = job.get("steps")
    if not isinstance(listed, list):
        return []
    steps: list[dict[object, object]] = []
    for item in listed:
        if isinstance(item, dict):
            steps.append(item)
    return steps


def _step_quote_char(
    ch: str, state: tuple[str, bool, bool, str]
) -> tuple[str, tuple[str, bool, bool, str]]:
    quote, escaped, in_comment, prev = state
    if in_comment:
        return ch, ("", False, ch != "\n", ch)
    if escaped:
        return ch, (quote, False, False, ch)
    if not quote and ch == "#" and (not prev or prev.isspace() or prev in ";|&("):
        return ch, ("", False, True, ch)
    if ch == "\\" and quote != "'":
        return ch, (quote, True, False, ch)
    if not quote and ch in ("'", '"'):
        return ch, (ch, False, False, ch)
    if quote and ch == quote:
        return ch, ("", False, False, ch)
    return (" " if quote and ch == "\n" else ch), (quote, False, False, ch)


def _flatten_shell_quotes(run: str) -> str:
    if "\n" not in run or ("'" not in run and '"' not in run):
        return run
    state: tuple[str, bool, bool, str] = ("", False, False, "")
    out: list[str] = []
    for ch in run:
        emitted, state = _step_quote_char(ch, state)
        out.append(emitted)
    return "".join(out)


def shell_lines(run: str) -> list[str]:
    from workflow_shell import logical_shell_lines

    lines: list[str] = []
    for _, line, _ in logical_shell_lines(run):
        lines.append(line)
    return _flatten_shell_quotes("\n".join(lines)).splitlines()


def scan_dir_flags(
    args: list[str],
    start: int,
    wd: str,
    value_flags: frozenset[str],
    dir_flags: frozenset[str] = frozenset(),
    dir_eq: tuple[str, ...] = (),
) -> tuple[int, str]:
    pos, eff_wd = start, wd
    while pos < len(args) and args[pos].startswith("-"):
        flag = args[pos]
        if flag == "--":
            return pos + 1, eff_wd
        if flag in dir_flags and pos + 1 < len(args):
            eff_wd = join_wd(eff_wd, args[pos + 1])
            pos += 2
        elif dir_eq and flag.startswith(dir_eq):
            eff_wd = join_wd(eff_wd, flag.split("=", 1)[1])
            pos += 1
        else:
            pos += 2 if flag in value_flags else 1
    return pos, eff_wd


def strip_uv_run_with_dir(args: list[str], wd: str) -> tuple[list[str], str]:
    if not (
        len(args) >= 3
        and PurePosixPath(args[0]).name.lower() == "uv"
        and args[1] == "run"
    ):
        return args, wd
    pos, eff_wd = scan_dir_flags(
        args, 2, wd, UV_RUN_VALUE_FLAGS, UV_DIR_FLAGS, ("--directory=",)
    )
    return args[pos:], eff_wd


def is_repo_hard_eng_script(arg: str, wd: str) -> bool:
    if WORKSPACE_HARD_ENG.match(arg):
        return True
    if arg.startswith("/"):
        return False
    return join_wd(wd, arg) == ".hooks/hard-eng.py"


def segment_cleanup_args(tokens: list[str], wd: str = "") -> list[str] | None:
    from workflow_shell import skip_launcher_prefix

    args, eff_wd = strip_uv_run_with_dir(skip_launcher_prefix(tokens), wd)
    if not args:
        return None
    head = PurePosixPath(args[0]).name.lower()
    if (
        head == "hard-eng.py"
        and is_repo_hard_eng_script(args[0], eff_wd)
        and len(args) >= 2
        and args[1] == "e2e-cleanup"
    ):
        return args[2:]
    if not head.startswith("python"):
        return None
    idx = len(args)
    for pos in range(1, len(args)):
        if args[pos] not in PY_SKIP_FLAGS:
            idx = pos
            break
    if (
        idx + 1 < len(args)
        and is_repo_hard_eng_script(args[idx], eff_wd)
        and args[idx + 1] == "e2e-cleanup"
    ):
        return args[idx + 2 :]
    return None


def _calls_any_script(
    cmds: dict[str, str],
    key: str,
    targets: set[str],
    seen: frozenset[str] = frozenset(),
) -> bool:
    if key in seen or key not in cmds:
        return False
    for ref in DELEGATED_SCRIPT.findall(cmds[key]):
        if ref in targets or _calls_any_script(cmds, ref, targets, seen | {key}):
            return True
    return False


def _pkg_e2e_keys(cmds: dict[str, str]) -> set[str]:
    direct: set[str] = set()
    for k, cmd in cmds.items():
        if run_has_tests(cmd, "", ({}, {})):
            direct.add(k)
    if not direct:
        return set()
    matched: set[str] = set()
    for k in cmds:
        if k in direct or _calls_any_script(cmds, k, direct):
            matched.add(k)
    return matched


def package_scripts_and_e2e(texts: dict[str, str]) -> PkgInfo:
    pkg_cmds: dict[str, dict[str, str]] = {}
    pkg_e2e: dict[str, set[str]] = {}
    for name, text in texts.items():
        path = PurePosixPath(name)
        if path.name != "package.json":
            continue
        cmds = manifest_scripts(text)
        if not cmds:
            continue
        parent = path.parent.as_posix()
        key = "" if parent == "." else parent
        pkg_cmds[key] = cmds
        if e2e_keys := _pkg_e2e_keys(cmds):
            pkg_e2e[key] = e2e_keys
    return pkg_cmds, pkg_e2e


def _forwarded_tail(rest: list[str], start: int) -> list[str]:
    tail = rest[start:]
    if tail and tail[0] == "--":
        return tail[1:]
    return tail


def _pkg_mgr_call(
    head: str, rest: list[str], wd: str
) -> tuple[str, str | None, list[str] | None, list[str]]:
    idx, eff_wd = scan_dir_flags(
        rest,
        0,
        wd,
        PKG_MGR_VALUE_FLAGS,
        PKG_DIR_FLAGS,
        ("--prefix=", "--dir=", "--cwd="),
    )
    if idx >= len(rest):
        return eff_wd, None, None, []
    sub = rest[idx]
    if sub == "exec":
        return eff_wd, None, rest[idx + 1 :], []
    if sub in {"test", "t"}:
        return eff_wd, "test", None, _forwarded_tail(rest, idx + 1)
    if sub == "run":
        script_idx, eff_wd = scan_dir_flags(rest, idx + 1, eff_wd, PKG_MGR_VALUE_FLAGS)
        if script_idx < len(rest):
            return eff_wd, rest[script_idx], None, _forwarded_tail(rest, script_idx + 1)
        return eff_wd, None, None, []
    if head in {"pnpm", "yarn", "bun"}:
        if sub in {"playwright", "cypress"}:
            return eff_wd, None, rest[idx:], []
        return eff_wd, sub, None, _forwarded_tail(rest, idx + 1)
    return eff_wd, None, None, []


def _pkg_mgr_runs_test(
    head: str,
    rest: list[str],
    wd: str,
    pkgs: PkgInfo,
    *,
    delegated_only: bool,
) -> bool:
    pkg_cmds, pkg_e2e = pkgs
    eff_wd, script, exec_args, _ = _pkg_mgr_call(head, rest, wd)
    if exec_args is not None:
        return not delegated_only and _segment_is_test_cmd(
            exec_args, eff_wd, pkgs, delegated_only=False
        )
    if not script:
        return False
    wd_key = norm_wd_key(eff_wd)
    if script in pkg_e2e.get(wd_key, set()):
        return True
    if script in pkg_cmds.get(wd_key, {}):
        return False
    return not delegated_only and (
        script == "test" or bool(E2E_SCRIPT_KEY.search(script))
    )


def _runner_segment_is_test(head: str, args: list[str]) -> bool:
    if head == "playwright":
        sub = next((a for a in args[1:] if not a.startswith("-")), "")
        return sub in {"", "test"}
    if head == "cypress":
        sub = next((a for a in args[1:] if not a.startswith("-")), "")
        return sub in {"", "run", "open"}
    if head == "pytest":
        return True
    if head.startswith("python") and "-m" in args[1:]:
        pos = args.index("-m")
        return pos + 1 < len(args) and args[pos + 1] in {"pytest", "unittest"}
    if E2E_SCRIPT_STEM.search(PurePosixPath(args[0]).stem):
        return True
    if head in {"make", "just"}:
        return any(
            not a.startswith("-") and E2E_SCRIPT_STEM.search(a) for a in args[1:]
        )
    if head in {"sh", "bash", "zsh", "node", "tsx", "ts-node"} or head.startswith(
        "python"
    ):
        operand = next((a for a in args[1:] if not a.startswith("-")), "")
        return bool(operand and E2E_SCRIPT_STEM.search(PurePosixPath(operand).stem))
    return False


def _segment_is_test_cmd(
    tokens: list[str],
    wd: str,
    pkgs: PkgInfo,
    *,
    delegated_only: bool = False,
) -> bool:
    from workflow_shell import skip_launcher_prefix

    if segment_cleanup_args(tokens, wd) is not None:
        return False
    args, eff_wd = strip_uv_run_with_dir(skip_launcher_prefix(tokens), wd)
    if not args:
        return False
    head = PurePosixPath(args[0]).name.lower()
    if head in {"npm", "pnpm", "yarn", "bun"}:
        return _pkg_mgr_runs_test(
            head, args[1:], eff_wd, pkgs, delegated_only=delegated_only
        )
    return not delegated_only and _runner_segment_is_test(head, args)


def run_has_tests(
    run: str,
    wd: str,
    pkgs: PkgInfo,
    *,
    delegated_only: bool = False,
) -> bool:
    from workflow_shell import split_shell_segments

    for logical in shell_lines(run):
        for seg in split_shell_segments(logical):
            if _segment_is_test_cmd(
                seg.tokens, wd, pkgs, delegated_only=delegated_only
            ):
                return True
    return False


def step_runs_tests(
    step: dict[object, object],
    job_wd: str,
    pkgs: PkgInfo,
    *,
    delegated_only: bool = False,
) -> bool:
    run = step.get("run")
    if not isinstance(run, str):
        return False
    return run_has_tests(
        run, step_working_dir(step, job_wd), pkgs, delegated_only=delegated_only
    )


def _expand_run_commands(
    run: str,
    wd: str,
    pkg_cmds: dict[str, dict[str, str]],
    seen: frozenset[tuple[str, str]] = frozenset(),
) -> list[tuple[str, str]]:
    from workflow_shell import skip_launcher_prefix, split_shell_segments

    expanded: list[tuple[str, str]] = [(run, wd)]
    for logical in shell_lines(run):
        for seg in split_shell_segments(logical):
            args, eff_wd = strip_uv_run_with_dir(skip_launcher_prefix(seg.tokens), wd)
            if not args:
                continue
            head = PurePosixPath(args[0]).name.lower()
            if head not in {"npm", "pnpm", "yarn", "bun"}:
                continue
            pkg_dir, script, _, fwd = _pkg_mgr_call(head, args[1:], eff_wd)
            dir_key = norm_wd_key(pkg_dir)
            if not script or (dir_key, script) in seen:
                continue
            if cmd := pkg_cmds.get(dir_key, {}).get(script):
                combined = f"{cmd} {' '.join(fwd)}" if fwd else cmd
                expanded.extend(
                    _expand_run_commands(
                        combined, pkg_dir, pkg_cmds, seen | {(dir_key, script)}
                    )
                )
    return expanded


def _segment_target_env(tokens: list[str]) -> tuple[bool, dict[str, str]]:
    from workflow_shell import ENV_ASSIGN, SHELL_KEYWORDS

    is_export = False
    found: dict[str, str] = {}
    for tok in tokens:
        if tok in SHELL_KEYWORDS:
            continue
        if tok == "export":
            is_export = True
            continue
        if ENV_ASSIGN.match(tok):
            key, val = tok.split("=", 1)
            if TARGET_KEY.search(key):
                found[key] = val
        else:
            break
    return is_export, found


def _default_configs_in_dirs(dirs: list[str], texts: dict[str, str]) -> list[str]:
    norm_dirs: set[str] = set()
    for d in dirs:
        norm_dirs.add(norm_wd_key(d))
    found: list[str] = []
    for name in texts:
        path = PurePosixPath(name)
        parent = "" if path.parent.as_posix() == "." else path.parent.as_posix()
        if parent in norm_dirs and DEFAULT_E2E_CONFIG.match(path.name):
            found.append(name)
    return found


def _step_configs_and_projects(
    expanded: list[tuple[str, str]], texts: dict[str, str]
) -> tuple[list[str], set[str]]:
    explicit: list[str] = []
    projects: set[str] = set()
    cmd_dirs: list[str] = []
    for cmd, cmd_wd in expanded:
        if cmd_wd not in cmd_dirs:
            cmd_dirs.append(cmd_wd)
        for raw in CONFIG_FLAG.findall(cmd):
            resolved = join_wd(cmd_wd, raw)
            if resolved in texts and resolved not in explicit:
                explicit.append(resolved)
        for proj in PROJECT_FLAG.findall(cmd):
            projects.add(proj)
    search_dirs = cmd_dirs[1:] if len(cmd_dirs) > 1 else cmd_dirs
    return (explicit or _default_configs_in_dirs(search_dirs, texts)), projects


def _job_environment_name(job: dict[object, object]) -> str:
    env_val = job.get("environment")
    if isinstance(env_val, dict):
        env_val = env_val.get("name")
    return str(env_val) if env_val else ""


def _target_values_hosted(targets: list[str]) -> bool | None:
    for t in targets:
        if not LOCAL_URL_RE.search(t) and (
            HOSTED_URL_RE.search(t) or HOSTED_TARGET_WORD.search(t)
        ):
            return True
    for t in targets:
        if LOCAL_URL_RE.search(t):
            return False
    return None


def _cmd_targets_verdict(
    cmd: str, step_env: dict[str, str], deploy_env: str
) -> bool | None:
    from workflow_shell import split_shell_segments

    exported: dict[str, str] = {}
    saw_local = False
    for logical in shell_lines(cmd):
        for seg in split_shell_segments(logical):
            is_exp, seg_env = _segment_target_env(seg.tokens)
            if is_exp:
                exported.update(seg_env)
            eff_env = {**step_env, **exported, **seg_env}
            targets: list[str] = []
            for key, val in eff_env.items():
                if TARGET_KEY.search(key):
                    targets.append(val)
            seg_text = " ".join(seg.tokens)
            targets.extend(TARGET_FLAG.findall(seg_text))
            targets.extend(CYPRESS_CONFIG_URL.findall(seg_text))
            if deploy_env:
                targets.append(deploy_env)
            verdict = _target_values_hosted(targets)
            if verdict is True:
                return True
            if verdict is False:
                saw_local = True
    return False if saw_local else None


def _step_is_hosted(
    step: dict[object, object],
    base_env: dict[str, str],
    job_wd: str,
    deploy_env: str,
    texts: dict[str, str],
    pkg_cmds: dict[str, dict[str, str]],
) -> bool:
    run = step.get("run")
    run_str = run if isinstance(run, str) else ""
    step_wd = step_working_dir(step, job_wd)
    step_env = {**base_env, **str_env(step.get("env"))}
    expanded = _expand_run_commands(run_str, step_wd, pkg_cmds) if run_str else []
    saw_local = False
    for cmd, _ in expanded:
        verdict = _cmd_targets_verdict(cmd, step_env, deploy_env)
        if verdict is True:
            return True
        if verdict is False:
            saw_local = True
    if saw_local:
        return False
    if not expanded:
        targets = [val for key, val in step_env.items() if TARGET_KEY.search(key)]
        if deploy_env:
            targets.append(deploy_env)
        return _target_values_hosted(targets) is True
    configs, projects = _step_configs_and_projects(expanded, texts)
    for cfg_name in configs:
        if config_is_hosted(
            cfg_name, strip_comments(cfg_name, texts[cfg_name]), projects
        ):
            return True
    return False


def job_is_hosted_e2e(
    job_name: str,
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
    step_runs_cleanup_fn: object,
) -> bool:
    assert callable(step_runs_cleanup_fn)
    pkg_cmds, _ = pkgs
    serialized = json.dumps(job, default=str)
    if LOCAL_STACK_E2E.search(serialized):
        return False
    job_wd = defaults_working_dir(job) or workflow_wd
    steps = job_steps(job)
    test_steps: list[dict[object, object]] = []
    other_run_steps: list[dict[object, object]] = []
    has_cleanup = False
    for s in steps:
        if step_runs_tests(s, job_wd, pkgs):
            test_steps.append(s)
        elif step_runs_cleanup_fn(s, job_wd, pkgs):
            has_cleanup = True
        elif isinstance(s.get("run"), str):
            other_run_steps.append(s)
    if (
        has_cleanup
        and not test_steps
        and not other_run_steps
        and bool(job.get("needs"))
    ):
        return False
    is_e2e = bool(E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)) or any(
        step_runs_tests(s, job_wd, pkgs, delegated_only=True) for s in steps
    )
    if not is_e2e:
        return False
    base_env = {**str_env(workflow_env), **str_env(job.get("env"))}
    deploy_env = _job_environment_name(job)
    check_steps = test_steps or other_run_steps
    if check_steps:
        return any(
            _step_is_hosted(s, base_env, job_wd, deploy_env, texts, pkg_cmds)
            for s in check_steps
        )
    targets = [val for key, val in base_env.items() if TARGET_KEY.search(key)]
    if deploy_env:
        targets.append(deploy_env)
    return _target_values_hosted(targets) is True


def _step_runner_arg(
    head: str, args: list[str], idx: int, after_dd: bool
) -> tuple[int, bool, list[str]]:
    tok = args[idx]
    if not after_dd and tok == "--":
        return idx + 1, True, []
    if not after_dd and tok.startswith("-"):
        if head == "cypress" and tok in {"--spec", "-s"} and idx + 1 < len(args):
            return idx + 2, False, args[idx + 1].split(",")
        if head == "cypress" and tok.startswith("--spec="):
            return idx + 1, False, tok.split("=", 1)[1].split(",")
        return idx + (2 if tok in RUNNER_VALUE_FLAGS else 1), False, []
    return idx + 1, after_dd, [tok]


def _runner_positional_args(tokens: list[str]) -> list[str]:
    from workflow_shell import skip_launcher_prefix

    args, _ = strip_uv_run_with_dir(skip_launcher_prefix(tokens), "")
    if not args:
        return []
    head = PurePosixPath(args[0]).name.lower()
    if head not in {"playwright", "cypress", "pytest"}:
        return []
    idx = (
        2
        if head in {"playwright", "cypress"}
        and len(args) > 1
        and args[1] in {"test", "run", "open"}
        else 1
    )
    out: list[str] = []
    after_dd = False
    while idx < len(args):
        idx, after_dd, added = _step_runner_arg(head, args, idx, after_dd)
        out.extend(added)
    return out


def _resolve_cli_filter(
    raw: str, wd: str, cfg_dirs: set[str], texts: dict[str, str]
) -> set[str]:
    cleaned = raw.strip("'\"")
    if not cleaned or is_e2e_config(PurePosixPath(cleaned)):
        return set()
    bases = [*sorted(cfg_dirs), wd] if cfg_dirs else [wd]
    matched: set[str] = set()
    for base in bases:
        cand = join_wd(base, cleaned)
        exists = cand in texts or any(name.startswith(f"{cand}/") for name in texts)
        if not exists:
            continue
        if cfg_dirs and not any(
            cand == d or cand.startswith(f"{d}/") for d in cfg_dirs
        ):
            continue
        matched.add(cand)
    return matched


def _run_cli_dirs(
    run: str, wd: str, cfg_dirs: set[str], texts: dict[str, str]
) -> set[str]:
    from workflow_shell import split_shell_segments

    found: set[str] = set()
    for logical in shell_lines(run):
        for seg in split_shell_segments(logical):
            for tok in _runner_positional_args(seg.tokens):
                found |= _resolve_cli_filter(tok, wd, cfg_dirs, texts)
    return found


def _step_hosted_scope(
    run: str, wd: str, texts: dict[str, str], pkg_cmds: dict[str, dict[str, str]]
) -> set[str]:
    expanded = _expand_run_commands(run, wd, pkg_cmds)
    configs, projects = _step_configs_and_projects(expanded, texts)
    cfg_dirs: set[str] = set()
    for cfg_name in configs:
        cfg_dirs |= config_test_dirs(cfg_name, texts[cfg_name], projects or None)
    cli_dirs: set[str] = set()
    for cmd, cmd_wd in expanded:
        cli_dirs |= _run_cli_dirs(cmd, cmd_wd, cfg_dirs, texts)
    norm_wd = norm_wd_key(wd)
    wd_dirs = {norm_wd} if norm_wd else set()
    return cli_dirs or cfg_dirs or wd_dirs


def job_hosted_scope(
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
) -> tuple[bool, set[str]]:
    pkg_cmds, _ = pkgs
    job_wd = defaults_working_dir(job) or workflow_wd
    base_env = {**str_env(workflow_env), **str_env(job.get("env"))}
    deploy_env = _job_environment_name(job)
    runs: list[tuple[str, str]] = []
    for step in job_steps(job):
        if (
            step_runs_tests(step, job_wd, pkgs)
            and isinstance(run := step.get("run"), str)
            and _step_is_hosted(step, base_env, job_wd, deploy_env, texts, pkg_cmds)
        ):
            runs.append((run, step_working_dir(step, job_wd)))
    if not runs:
        return True, set()
    dirs: set[str] = set()
    for run, wd in runs:
        step_dirs = _step_hosted_scope(run, wd, texts, pkg_cmds)
        if not step_dirs:
            return True, set()
        dirs |= step_dirs
    return False, dirs
