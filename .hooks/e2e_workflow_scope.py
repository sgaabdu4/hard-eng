"""Hosted E2E workflow command classification, target detection and config-dir scope."""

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
    manifest_scripts,
    strip_comments,
)

E2E_JOB_RE = re.compile(
    r"(?:^|[^a-z])(?:playwright|cypress|e2e|browser[-_\s]+tests?)(?:[^a-z]|$)",
    re.IGNORECASE,
)
E2E_WF_PREFILTER = re.compile(
    r"(?:^|[^a-z])(?:playwright|cypress|e2e|browser|acceptance)(?:[^a-z]|$)",
    re.IGNORECASE,
)
BROWSER_TEST_STEM = re.compile(
    r"(?:^|[-_.])(?:browser|ui|smoke)(?:[-_.]?(?:tests?|specs?))?(?:$|[-_.])|run[-_]smoke",
    re.IGNORECASE,
)
PY_RUNNER_RE = re.compile(r"\b(?:pytest|unittest)\b", re.IGNORECASE)
JS_PW_CMD_RE = re.compile(
    r"""(?:^|[\s/"'])playwright(?:@[^\s/"']+)?(?:\s|$)""", re.IGNORECASE
)
JS_CY_CMD_RE = re.compile(
    r"""(?:^|[\s/"'])cypress(?:@[^\s/"']+)?(?:\s|$)""", re.IGNORECASE
)
CONFIG_BASE_URL_VAL = re.compile(
    r"""['"]?(?:baseURL|baseUrl)['"]?\s*[:=]\s*([^;,}\n]+)""", re.IGNORECASE
)
DEFAULT_PW_CONFIG = re.compile(r"^playwright\.config\.[^/]+$", re.IGNORECASE)
DEFAULT_CY_CONFIG = re.compile(r"^cypress\.config\.[^/]+$", re.IGNORECASE)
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
CONFIG_FLAG = re.compile(
    r"(?:--config-file|--config|-c)(?:=|\s+)['\"]?([^\s'\"]+)['\"]?"
)
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
NON_TEST_TARGET = re.compile(
    r"report|archive|upload|clean|summary|publish|notify|artifact", re.IGNORECASE
)
UNIT_PYTEST_ARG = re.compile(r"(?:^|/)unit(?:/|$)", re.IGNORECASE)
E2E_PY_ARG = re.compile(
    r"(?:e2e|browser|playwright|cypress|acceptance|smoke|staging|integration|spec)",
    re.IGNORECASE,
)
PYTEST_VALUE_FLAGS = frozenset({"-c", "-k", "-m", "-o", "-n", "-p", "--rootdir"})
UNITTEST_DIR_FLAGS = frozenset(
    {"-s", "--start-directory", "-t", "--top-level-directory"}
)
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


def defaults_shell(mapping: dict[object, object]) -> str:
    defaults = mapping.get("defaults")
    run = defaults.get("run") if isinstance(defaults, dict) else None
    shell = run.get("shell") if isinstance(run, dict) else None
    return shell.strip().lower() if isinstance(shell, str) else ""


def step_working_dir(step: dict[object, object], default_wd: str) -> str:
    wd = step.get("working-directory")
    return wd.strip() if isinstance(wd, str) and wd.strip() else default_wd


def step_shell(step: dict[object, object], default_shell: str) -> str:
    shell = step.get("shell")
    return (
        shell.strip().lower()
        if isinstance(shell, str) and shell.strip()
        else default_shell
    )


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


def _is_repo_hard_eng_script(arg: str, wd: str) -> bool:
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
        and _is_repo_hard_eng_script(args[0], eff_wd)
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
        and _is_repo_hard_eng_script(args[idx], eff_wd)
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


def _pkg_mgr_call(
    head: str, rest: list[str], wd: str
) -> tuple[str, str | None, list[str] | None]:
    idx, eff_wd = scan_dir_flags(
        rest,
        0,
        wd,
        PKG_MGR_VALUE_FLAGS,
        PKG_DIR_FLAGS,
        ("--prefix=", "--dir=", "--cwd="),
    )
    if idx >= len(rest):
        return eff_wd, None, None
    sub = rest[idx]
    if sub == "exec":
        exec_args = rest[idx + 1 :]
        if exec_args and exec_args[0] == "--":
            exec_args = exec_args[1:]
        return eff_wd, None, exec_args
    if sub in {"test", "t"}:
        return eff_wd, "test", None
    if sub == "run":
        script_idx, eff_wd = scan_dir_flags(rest, idx + 1, eff_wd, PKG_MGR_VALUE_FLAGS)
        return eff_wd, (rest[script_idx] if script_idx < len(rest) else None), None
    if head in {"pnpm", "yarn", "bun"}:
        if sub in {"playwright", "cypress"}:
            return eff_wd, None, rest[idx:]
        return eff_wd, sub, None
    return eff_wd, None, None


def _pkg_mgr_runs_test(
    head: str,
    rest: list[str],
    wd: str,
    pkgs: PkgInfo,
    *,
    delegated_only: bool,
) -> bool:
    pkg_cmds, pkg_e2e = pkgs
    eff_wd, script, exec_args = _pkg_mgr_call(head, rest, wd)
    if exec_args is not None:
        return not delegated_only and segment_is_test_cmd(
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


def _is_e2e_script_stem(stem: str) -> bool:
    return bool(
        (E2E_SCRIPT_STEM.search(stem) or BROWSER_TEST_STEM.search(stem))
        and not NON_TEST_TARGET.search(stem)
    )


def _is_python_e2e_args(
    runner: str, args: list[str], wd: str = "", *, require_explicit: bool = False
) -> bool:
    targets: list[str] = []
    idx = 1
    while idx < len(args):
        tok = args[idx]
        if runner == "unittest" and tok in UNITTEST_DIR_FLAGS and idx + 1 < len(args):
            targets.append(args[idx + 1])
            idx += 2
            continue
        if runner == "pytest" and tok in PYTEST_VALUE_FLAGS:
            idx += 2
            continue
        if not tok.startswith("-") and not (runner == "unittest" and tok == "discover"):
            targets.append(tok)
        idx += 1
    if any(UNIT_PYTEST_ARG.search(tok) for tok in targets):
        return False
    if require_explicit:
        return any(E2E_PY_ARG.search(tok) for tok in targets)
    if targets:
        return any(E2E_PY_ARG.search(tok) for tok in targets)
    return not wd or bool(E2E_PY_ARG.search(wd))


def _runner_segment_is_test(
    head: str, args: list[str], wd: str = "", *, require_explicit: bool = False
) -> bool:
    if head == "playwright":
        sub = next((a for a in args[1:] if not a.startswith("-")), "")
        return sub in {"", "test"}
    if head == "cypress":
        sub = next((a for a in args[1:] if not a.startswith("-")), "")
        return sub in {"", "run", "open"}
    if head == "pytest":
        return _is_python_e2e_args(
            "pytest", args, wd, require_explicit=require_explicit
        )
    if head.startswith("python") and "-m" in args[1:]:
        pos = args.index("-m")
        return (
            pos + 1 < len(args)
            and args[pos + 1] in {"pytest", "unittest"}
            and _is_python_e2e_args(
                args[pos + 1], args[pos + 1 :], wd, require_explicit=require_explicit
            )
        )
    if _is_e2e_script_stem(PurePosixPath(args[0]).stem):
        return True
    if head in {"make", "just"}:
        return any(not a.startswith("-") and _is_e2e_script_stem(a) for a in args[1:])
    if head in {"sh", "bash", "zsh", "node", "tsx", "ts-node"} or head.startswith(
        "python"
    ):
        operand = next((a for a in args[1:] if not a.startswith("-")), "")
        return bool(operand and _is_e2e_script_stem(PurePosixPath(operand).stem))
    return False


def segment_is_test_cmd(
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
    return _runner_segment_is_test(head, args, eff_wd, require_explicit=delegated_only)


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
            if segment_is_test_cmd(seg.tokens, wd, pkgs, delegated_only=delegated_only):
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


def _expanded_pkg_script(
    tokens: list[str], wd: str, pkg_cmds: dict[str, dict[str, str]]
) -> tuple[str, str] | None:
    from workflow_shell import skip_launcher_prefix

    args, eff_wd = strip_uv_run_with_dir(skip_launcher_prefix(tokens), wd)
    if not args:
        return None
    head = PurePosixPath(args[0]).name.lower()
    if head not in {"npm", "pnpm", "yarn", "bun"}:
        return None
    pkg_dir, script, _ = _pkg_mgr_call(head, args[1:], eff_wd)
    if script and (cmd := pkg_cmds.get(norm_wd_key(pkg_dir), {}).get(script)):
        return cmd, pkg_dir
    return None


def direct_pkg_cmds(
    run: str, wd: str, pkg_cmds: dict[str, dict[str, str]]
) -> list[tuple[str, str]]:
    from workflow_shell import split_shell_segments

    found: list[tuple[str, str]] = [(run, wd)]
    for logical in shell_lines(run):
        for seg in split_shell_segments(logical):
            if expanded := _expanded_pkg_script(seg.tokens, wd, pkg_cmds):
                found.append(expanded)
    return found


def _segment_target_env(tokens: list[str]) -> tuple[bool, dict[str, str]]:
    from workflow_shell import ENV_ASSIGN, SHELL_KEYWORDS

    is_export = False
    found: dict[str, str] = {}
    for tok in tokens:
        if tok in SHELL_KEYWORDS or tok == "env":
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


def _referenced_script_text(cmds: list[tuple[str, str]], texts: dict[str, str]) -> str:
    from workflow_shell import split_shell_segments

    parts: list[str] = []
    for cmd, cmd_wd in cmds:
        for logical in shell_lines(cmd):
            for seg in split_shell_segments(logical):
                for tok in seg.tokens:
                    if not tok.startswith("-"):
                        rel = join_wd(cmd_wd, tok)
                        if rel in texts:
                            parts.append(texts[rel])
    return "\n".join(parts)


def _default_configs_for_cmds(
    cmds: list[tuple[str, str]], texts: dict[str, str]
) -> list[str]:
    joined = "\n".join(cmd for cmd, _ in cmds)
    want_pw = bool(JS_PW_CMD_RE.search(joined))
    want_cy = bool(JS_CY_CMD_RE.search(joined))
    if not (want_pw or want_cy):
        if PY_RUNNER_RE.search(joined):
            return []
        ref_text = _referenced_script_text(cmds, texts)
        if not ref_text:
            return []
        want_pw = bool(JS_PW_CMD_RE.search(ref_text))
        want_cy = bool(JS_CY_CMD_RE.search(ref_text))
        if not (want_pw or want_cy):
            return []
    dirs: list[str] = []
    for _, cmd_wd in cmds[1:] if len(cmds) > 1 else cmds:
        key = norm_wd_key(cmd_wd)
        if key not in dirs:
            dirs.append(key)
    found: list[str] = []
    for name in texts:
        path = PurePosixPath(name)
        parent = "" if path.parent.as_posix() == "." else path.parent.as_posix()
        if parent not in dirs:
            continue
        if (want_pw and DEFAULT_PW_CONFIG.match(path.name)) or (
            want_cy and DEFAULT_CY_CONFIG.match(path.name)
        ):
            found.append(name)
    return found


def _step_configs(cmds: list[tuple[str, str]], texts: dict[str, str]) -> list[str]:
    explicit: list[str] = []
    for cmd, cmd_wd in cmds:
        for raw in CONFIG_FLAG.findall(cmd):
            resolved = join_wd(cmd_wd, raw)
            if resolved in texts and resolved not in explicit:
                explicit.append(resolved)
    return explicit or _default_configs_for_cmds(cmds, texts)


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


def _segment_target_verdict(
    seg_tokens: list[str],
    seg_text: str,
    step_env: dict[str, str],
    exported: dict[str, str],
    deploy_env: str,
) -> tuple[bool | None, bool, set[str]]:
    is_exp, seg_env = _segment_target_env(seg_tokens)
    if is_exp:
        exported.update(seg_env)
    cli_targets = [
        *TARGET_FLAG.findall(seg_text),
        *CYPRESS_CONFIG_URL.findall(seg_text),
    ]
    cli_verdict = _target_values_hosted(cli_targets)
    if cli_verdict is not None:
        return cli_verdict, not cli_verdict, set()
    eff_env = {**step_env, **exported, **seg_env}
    env_pairs = [(key, val) for key, val in eff_env.items() if TARGET_KEY.search(key)]
    targets = [val for _, val in env_pairs]
    if deploy_env:
        targets.append(deploy_env)
    verdict = _target_values_hosted(targets)
    local_keys = (
        {key for key, val in env_pairs if LOCAL_URL_RE.search(val)}
        if verdict is False
        else set()
    )
    return verdict, False, local_keys


def _eval_target_segment(
    seg_tokens: list[str],
    seg_text: str,
    wd: str,
    step_env: dict[str, str],
    exported: dict[str, str],
    deploy_env: str,
    pkgs: PkgInfo,
    *,
    expand_pkg: bool,
) -> tuple[bool | None, bool, set[str]]:
    if expand_pkg and (pkg := _expanded_pkg_script(seg_tokens, wd, pkgs[0])):
        cli_verdict = _target_values_hosted(
            [*TARGET_FLAG.findall(seg_text), *CYPRESS_CONFIG_URL.findall(seg_text)]
        )
        if cli_verdict is not None:
            return cli_verdict, not cli_verdict, set()
        _, seg_env = _segment_target_env(seg_tokens)
        return _cmd_targets_verdict(
            pkg[0],
            pkg[1],
            {**step_env, **exported, **seg_env},
            deploy_env,
            pkgs,
            expand_pkg=False,
        )
    return _segment_target_verdict(seg_tokens, seg_text, step_env, exported, deploy_env)


def _cmd_targets_verdict(
    cmd: str,
    wd: str,
    step_env: dict[str, str],
    deploy_env: str,
    pkgs: PkgInfo,
    *,
    expand_pkg: bool = True,
) -> tuple[bool | None, bool, set[str]]:
    from workflow_shell import split_shell_segments

    all_segs = [
        seg for logical in shell_lines(cmd) for seg in split_shell_segments(logical)
    ]
    non_local_test_segs = [
        seg
        for seg in all_segs
        if not LOCAL_STACK_E2E.search(" ".join(seg.tokens))
        and segment_is_test_cmd(seg.tokens, wd, pkgs)
    ]
    has_test = bool(non_local_test_segs)
    saw_local_stack = any(
        LOCAL_STACK_E2E.search(" ".join(seg.tokens)) for seg in all_segs
    )
    if saw_local_stack and not has_test:
        return False, True, set()
    exported: dict[str, str] = {}
    saw_local = False
    all_cli_local = has_test
    local_env_keys: set[str] = set()
    for seg in all_segs:
        seg_text = " ".join(seg.tokens)
        if LOCAL_STACK_E2E.search(seg_text):
            continue
        if has_test and seg not in non_local_test_segs:
            is_exp, seg_env = _segment_target_env(seg.tokens)
            if is_exp:
                exported.update(seg_env)
            continue
        verdict, from_cli, env_keys = _eval_target_segment(
            seg.tokens,
            seg_text,
            wd,
            step_env,
            exported,
            deploy_env,
            pkgs,
            expand_pkg=expand_pkg,
        )
        if verdict is True:
            return True, False, set()
        if not from_cli:
            all_cli_local = False
        if verdict is False:
            saw_local = True
            local_env_keys |= env_keys
    return (False if saw_local else None), (saw_local and all_cli_local), local_env_keys


def _local_overrides_config(cfg_code: str, local_env_keys: set[str]) -> bool:
    if not local_env_keys:
        return False
    base_vals = CONFIG_BASE_URL_VAL.findall(cfg_code)
    return any(key in val for val in base_vals for key in local_env_keys)


def _step_is_hosted(
    step: dict[object, object],
    base_env: dict[str, str],
    job_wd: str,
    deploy_env: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
) -> bool:
    run = step.get("run")
    if not isinstance(run, str):
        return False
    step_wd = step_working_dir(step, job_wd)
    step_env = {**base_env, **str_env(step.get("env"))}
    verdict, from_cli, local_env_keys = _cmd_targets_verdict(
        run, step_wd, step_env, deploy_env, pkgs
    )
    if verdict is True:
        return True
    saw_local = verdict is False
    if saw_local and from_cli:
        return False
    cmds = direct_pkg_cmds(run, step_wd, pkgs[0])
    for cfg_name in _step_configs(cmds, texts):
        cfg_code = strip_comments(cfg_name, texts[cfg_name])
        if config_is_hosted(cfg_code) and (
            not saw_local or not _local_overrides_config(cfg_code, local_env_keys)
        ):
            return True
    return False


def job_is_hosted_e2e(
    job_name: str,
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    workflow_shell: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
    step_runs_cleanup_fn: object,
    is_downstream_cleanup_fn: object,
) -> bool:
    assert callable(step_runs_cleanup_fn) and callable(is_downstream_cleanup_fn)
    job_wd = defaults_working_dir(job) or workflow_wd
    job_shell = defaults_shell(job) or workflow_shell
    steps = job_steps(job)
    if is_downstream_cleanup_fn(job, steps, job_wd, job_shell, pkgs):
        return False
    serialized = json.dumps(job, default=str)
    is_e2e = bool(E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)) or any(
        step_runs_tests(s, job_wd, pkgs, delegated_only=True) for s in steps
    )
    if not is_e2e:
        return False
    test_steps: list[dict[object, object]] = []
    other_run_steps: list[dict[object, object]] = []
    for s in steps:
        if step_runs_tests(s, job_wd, pkgs):
            test_steps.append(s)
        elif isinstance(s.get("run"), str) and not step_runs_cleanup_fn(
            s, job_wd, job_shell, pkgs
        ):
            other_run_steps.append(s)
    base_env = {**str_env(workflow_env), **str_env(job.get("env"))}
    deploy_env = _job_environment_name(job)
    check_steps = test_steps or other_run_steps
    if check_steps:
        return any(
            _step_is_hosted(s, base_env, job_wd, deploy_env, texts, pkgs)
            for s in check_steps
        )
    targets = [val for key, val in base_env.items() if TARGET_KEY.search(key)]
    if deploy_env:
        targets.append(deploy_env)
    return _target_values_hosted(targets) is True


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
            and _step_is_hosted(step, base_env, job_wd, deploy_env, texts, pkgs)
        ):
            runs.append((run, step_working_dir(step, job_wd)))
    if not runs:
        return True, set()
    dirs: set[str] = set()
    for run, wd in runs:
        cmds = direct_pkg_cmds(run, wd, pkg_cmds)
        step_dirs: set[str] = set()
        for cfg_name in _step_configs(cmds, texts):
            step_dirs |= config_test_dirs(cfg_name, texts[cfg_name])
        norm_wd = norm_wd_key(wd)
        if not step_dirs and norm_wd:
            step_dirs.add(norm_wd)
        if not step_dirs:
            return True, set()
        dirs |= step_dirs
    return False, dirs
