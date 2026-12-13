"""GitHub Actions hosted E2E workflow cleanup, ordering, run-ID and spec-scope checks."""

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
CONFIG_FLAG = re.compile(r"(?:--config|-c)(?:=|\s+)['\"]?([^\s'\"]+)['\"]?")
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
ALWAYS_EXPR = re.compile(
    r"^\s*(?:\$\{\{\s*)?always\s*\(\s*\)\s*(?:\}\})?\s*$", re.IGNORECASE
)
PY_SKIP_FLAGS = frozenset({"-u", "-B", "-E", "-s", "-S", "-O", "-OO", "-I"})
UV_DIR_FLAGS = frozenset({"-C", "--directory", "--project"})
UV_RUN_VALUE_FLAGS = (
    UV_DIR_FLAGS
    | frozenset({"-f", "-p", "--cache-dir", "--config-file", "--default-index"})
    | frozenset({"--env-file", "--exclude-newer", "--extra", "--extra-index-url"})
    | frozenset({"--find-links", "--group", "--index", "--index-url", "--link-mode"})
    | frozenset({"--package", "--prerelease", "--python", "--resolution", "--with"})
    | frozenset({"--with-editable", "--with-requirements"})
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
PW_NON_TEST_SUBS = frozenset(
    {"install", "install-deps", "verify", "show-report", "merge-reports"}
)
WORKSPACE_HARD_ENG = re.compile(
    r"^(?:\$GITHUB_WORKSPACE|\$\{GITHUB_WORKSPACE\}|\$\{\{\s*github\.workspace\s*\}\})/\.hooks/hard-eng\.py$"
)
PkgInfo = tuple[dict[str, dict[str, str]], dict[str, set[str]]]


def _has_always(mapping: dict[object, object]) -> bool:
    cond = mapping.get("if")
    return isinstance(cond, str) and bool(ALWAYS_EXPR.match(cond))


def _str_env(mapping: object) -> dict[str, str]:
    if not isinstance(mapping, dict):
        return {}
    return {str(k): str(v) for k, v in mapping.items() if v is not None}


def _defaults_working_dir(mapping: dict[object, object]) -> str:
    defaults = mapping.get("defaults")
    run = defaults.get("run") if isinstance(defaults, dict) else None
    wd = run.get("working-directory") if isinstance(run, dict) else None
    return wd.strip() if isinstance(wd, str) else ""


def _step_working_dir(step: dict[object, object], default_wd: str) -> str:
    wd = step.get("working-directory")
    return wd.strip() if isinstance(wd, str) and wd.strip() else default_wd


def _join_wd(wd: str, raw: str) -> str:
    joined = posixpath.join(wd, raw) if wd else raw
    return posixpath.normpath(joined).strip("/")


def _norm_wd_key(wd: str) -> str:
    normed = posixpath.normpath(wd).strip("/") if wd else ""
    return "" if normed == "." else normed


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


def _shell_lines(run: str) -> list[str]:
    from workflow_shell import logical_shell_lines

    stripped = "\n".join(line for _, line, _ in logical_shell_lines(run))
    return _flatten_shell_quotes(stripped).splitlines()


def _scan_dir_flags(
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
            eff_wd = _join_wd(eff_wd, args[pos + 1])
            pos += 2
        elif dir_eq and flag.startswith(dir_eq):
            eff_wd = _join_wd(eff_wd, flag.split("=", 1)[1])
            pos += 1
        else:
            pos += 2 if flag in value_flags else 1
    return pos, eff_wd


def _strip_uv_run_with_dir(args: list[str], wd: str) -> tuple[list[str], str]:
    if not (
        len(args) >= 3
        and PurePosixPath(args[0]).name.lower() == "uv"
        and args[1] == "run"
    ):
        return args, wd
    pos, eff_wd = _scan_dir_flags(
        args, 2, wd, UV_RUN_VALUE_FLAGS, UV_DIR_FLAGS, ("--directory=", "--project=")
    )
    return args[pos:], eff_wd


def _is_repo_hard_eng_script(arg: str, wd: str) -> bool:
    if WORKSPACE_HARD_ENG.match(arg):
        return True
    if arg.startswith("/"):
        return False
    return _join_wd(wd, arg) == ".hooks/hard-eng.py"


def _segment_cleanup_args(tokens: list[str], wd: str = "") -> list[str] | None:
    from workflow_shell import skip_launcher_prefix

    args, eff_wd = _strip_uv_run_with_dir(skip_launcher_prefix(tokens), wd)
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
    idx = next(
        (i for i in range(1, len(args)) if args[i] not in PY_SKIP_FLAGS), len(args)
    )
    if (
        idx + 1 < len(args)
        and _is_repo_hard_eng_script(args[idx], eff_wd)
        and args[idx + 1] == "e2e-cleanup"
    ):
        return args[idx + 2 :]
    return None


def _update_if_depth(tokens: list[str], if_depth: int) -> int:
    for tok in tokens:
        if tok == "if":
            if_depth += 1
        elif tok == "fi" and if_depth > 0:
            if_depth -= 1
    return if_depth


def _cd_target(tokens: list[str]) -> str | None:
    from workflow_shell import skip_launcher_prefix

    args = skip_launcher_prefix(tokens)
    if len(args) >= 2 and args[0] == "cd" and not args[1].startswith("-"):
        return args[1]
    return None


def _script_cleanup_calls(run: str, wd: str = "") -> list[tuple[list[str], list[str]]]:
    if "e2e-cleanup" not in run:
        return []
    from workflow_shell import split_shell_segments

    calls: list[tuple[list[str], list[str]]] = []
    if_depth = 0
    cur_wd = wd
    for logical in _shell_lines(run):
        segs = split_shell_segments(logical)
        for idx, seg in enumerate(segs):
            if_depth = _update_if_depth(seg.tokens, if_depth)
            if if_depth > 0 or seg.op in {"&&", "||"}:
                continue
            if (target := _cd_target(seg.tokens)) is not None:
                cur_wd = _join_wd(cur_wd, target)
                continue
            if idx + 1 < len(segs) and segs[idx + 1].op == "||":
                continue
            if (extra := _segment_cleanup_args(seg.tokens, cur_wd)) is not None:
                calls.append((seg.tokens, extra))
    return calls


def _calls_any_script(
    cmds: dict[str, str],
    key: str,
    targets: set[str],
    seen: frozenset[str] = frozenset(),
) -> bool:
    if key in seen or key not in cmds:
        return False
    return any(
        ref in targets or _calls_any_script(cmds, ref, targets, seen | {key})
        for ref in DELEGATED_SCRIPT.findall(cmds[key])
    )


def _pkg_e2e_keys(cmds: dict[str, str]) -> set[str]:
    direct: set[str] = set()
    for k, cmd in cmds.items():
        if E2E_SCRIPT_KEY.search(k) or _run_has_tests(cmd, "", {}):
            direct.add(k)
    if not direct:
        return set()
    matched: set[str] = set()
    for k in cmds:
        if k in direct or _calls_any_script(cmds, k, direct):
            matched.add(k)
    return matched


def _package_scripts_and_e2e(
    texts: dict[str, str],
) -> tuple[dict[str, dict[str, str]], dict[str, set[str]]]:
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
    idx, eff_wd = _scan_dir_flags(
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
        return eff_wd, None, rest[idx + 1 :]
    if sub in {"test", "t"}:
        return eff_wd, "test", None
    if sub == "run":
        script_idx, eff_wd = _scan_dir_flags(rest, idx + 1, eff_wd, PKG_MGR_VALUE_FLAGS)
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
    pkg_e2e: dict[str, set[str]],
    *,
    delegated_only: bool,
) -> bool:
    eff_wd, script, exec_args = _pkg_mgr_call(head, rest, wd)
    if exec_args is not None:
        return not delegated_only and _segment_is_test_cmd(
            exec_args, eff_wd, pkg_e2e, delegated_only=False
        )
    if not script:
        return False
    e2e_keys = pkg_e2e.get(_norm_wd_key(eff_wd), set())
    if script in e2e_keys:
        return True
    return not delegated_only and (
        script == "test" or bool(E2E_SCRIPT_KEY.search(script))
    )


def _runner_segment_is_test(head: str, args: list[str]) -> bool:
    if head in {"playwright", "cypress"}:
        sub = next((a for a in args[1:] if not a.startswith("-")), "")
        return sub not in PW_NON_TEST_SUBS
    if head in {"pytest", "vitest", "jest"}:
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
    pkg_e2e: dict[str, set[str]],
    *,
    delegated_only: bool = False,
) -> bool:
    from workflow_shell import skip_launcher_prefix

    if _segment_cleanup_args(tokens, wd) is not None:
        return False
    args, eff_wd = _strip_uv_run_with_dir(skip_launcher_prefix(tokens), wd)
    if not args:
        return False
    head = PurePosixPath(args[0]).name.lower()
    if head in {"npm", "pnpm", "yarn", "bun"}:
        return _pkg_mgr_runs_test(
            head, args[1:], eff_wd, pkg_e2e, delegated_only=delegated_only
        )
    return not delegated_only and _runner_segment_is_test(head, args)


def _run_has_tests(
    run: str,
    wd: str,
    pkg_e2e: dict[str, set[str]],
    *,
    delegated_only: bool = False,
) -> bool:
    from workflow_shell import split_shell_segments

    return any(
        _segment_is_test_cmd(seg.tokens, wd, pkg_e2e, delegated_only=delegated_only)
        for logical in _shell_lines(run)
        for seg in split_shell_segments(logical)
    )


def _step_runs_cleanup(
    step: dict[object, object], job_wd: str, pkg_e2e: dict[str, set[str]]
) -> bool:
    run = step.get("run")
    if not isinstance(run, str):
        return False
    wd = _step_working_dir(step, job_wd)
    return bool(_script_cleanup_calls(run, wd)) and not _run_has_tests(run, wd, pkg_e2e)


def _step_runs_tests(
    step: dict[object, object],
    job_wd: str,
    pkg_e2e: dict[str, set[str]],
    *,
    delegated_only: bool = False,
) -> bool:
    run = step.get("run")
    if not isinstance(run, str):
        return False
    wd = _step_working_dir(step, job_wd)
    return _run_has_tests(run, wd, pkg_e2e, delegated_only=delegated_only)


def _run_id_value_in_tokens(tokens: list[str]) -> str | None:
    for tok in tokens:
        if tok.startswith("HARD_ENG_E2E_RUN_ID=") and len(tok) > len(
            "HARD_ENG_E2E_RUN_ID="
        ):
            return tok.split("=", 1)[1].strip()
    return None


def _run_id_flag_value(extra: list[str]) -> str | None:
    for idx, tok in enumerate(extra):
        if tok == "--run-id" and idx + 1 < len(extra) and extra[idx + 1].strip():
            return extra[idx + 1].strip()
        if tok.startswith("--run-id=") and len(tok) > len("--run-id="):
            return tok.split("=", 1)[1].strip()
    return None


def _script_exported_run_id(run: str) -> str | None:
    if "HARD_ENG_E2E_RUN_ID" not in run:
        return None
    from workflow_shell import SHELL_KEYWORDS, split_shell_segments

    assigned: str | None = None
    exported: str | None = None
    for logical in _shell_lines(run):
        for seg in split_shell_segments(logical):
            idx = next(
                (i for i, tok in enumerate(seg.tokens) if tok not in SHELL_KEYWORDS),
                len(seg.tokens),
            )
            rest = seg.tokens[idx:]
            if not rest:
                continue
            if rest[0] == "export":
                if val := _run_id_value_in_tokens(rest[1:]):
                    exported = val
                elif assigned and "HARD_ENG_E2E_RUN_ID" in rest[1:]:
                    exported = assigned
            elif val := _run_id_value_in_tokens(rest):
                assigned = val
    return exported


def _step_cleanup_run_ids(
    step: dict[object, object], job_wd: str, job_env: dict[str, str]
) -> list[str | None]:
    run = step.get("run")
    if not isinstance(run, str):
        return []
    wd = _step_working_dir(step, job_wd)
    calls = _script_cleanup_calls(run, wd)
    if not calls:
        return []
    step_env = _str_env(step.get("env"))
    fallback = (
        _script_exported_run_id(run)
        or step_env.get("HARD_ENG_E2E_RUN_ID", "").strip()
        or job_env.get("HARD_ENG_E2E_RUN_ID", "").strip()
        or None
    )
    resolved: list[str | None] = []
    for tokens, extra in calls:
        explicit = _run_id_flag_value(extra) or _run_id_value_in_tokens(tokens)
        resolved.append(explicit if explicit is not None else fallback)
    return resolved


def _job_steps(job: dict[object, object]) -> list[dict[object, object]]:
    listed = job.get("steps")
    if not isinstance(listed, list):
        return []
    steps: list[dict[object, object]] = []
    for item in listed:
        if isinstance(item, dict):
            steps.append(item)
    return steps


def _step_assigned_run_ids(step: dict[object, object]) -> list[str]:
    found: list[str] = []
    if val := _str_env(step.get("env")).get("HARD_ENG_E2E_RUN_ID", "").strip():
        found.append(val)
    run = step.get("run")
    if isinstance(run, str) and "HARD_ENG_E2E_RUN_ID=" in run:
        from workflow_shell import split_shell_segments

        for logical in _shell_lines(run):
            for seg in split_shell_segments(logical):
                if val := _run_id_value_in_tokens(seg.tokens):
                    found.append(val)
    return found


def _job_run_id_requirement(
    job: dict[object, object], workflow_wd: str, pkg_e2e: dict[str, set[str]]
) -> tuple[bool, str | None]:
    strategy = job.get("strategy")
    if isinstance(strategy, dict) and "matrix" in strategy:
        return True, None
    job_wd = _defaults_working_dir(job) or workflow_wd
    values: list[str] = []
    if val := _str_env(job.get("env")).get("HARD_ENG_E2E_RUN_ID", "").strip():
        values.append(val)
    for step in _job_steps(job):
        if not _step_runs_cleanup(step, job_wd, pkg_e2e):
            values.extend(_step_assigned_run_ids(step))
    unique = set(values)
    if len(unique) == 1:
        return True, next(iter(unique))
    return bool(unique), None


def _cleanup_matches_run_id(
    ids: list[str | None], *, require_run_id: bool, expected_run_id: str | None
) -> bool:
    if expected_run_id is not None:
        return any(val == expected_run_id for val in ids)
    if require_run_id:
        return any(bool(val) for val in ids)
    return True


def _last_test_step_index(
    steps: list[dict[object, object]], job_wd: str, pkg_e2e: dict[str, set[str]]
) -> int:
    return max(
        (
            idx
            for idx, step in enumerate(steps)
            if _step_runs_tests(step, job_wd, pkg_e2e)
        ),
        default=-1,
    )


def _job_has_cleanup(
    job: dict[object, object],
    workflow_wd: str,
    pkg_e2e: dict[str, set[str]],
    *,
    require_step_always: bool = True,
    require_run_id: bool = False,
    expected_run_id: str | None = None,
) -> bool:
    job_wd = _defaults_working_dir(job) or workflow_wd
    steps = _job_steps(job)
    last_test = (
        _last_test_step_index(steps, job_wd, pkg_e2e) if require_step_always else -1
    )
    job_env = _str_env(job.get("env"))
    for idx, step in enumerate(steps):
        if idx <= last_test or not _step_runs_cleanup(step, job_wd, pkg_e2e):
            continue
        cond_ok = (
            _has_always(step)
            if require_step_always
            else ("if" not in step or _has_always(step))
        )
        if not cond_ok:
            continue
        ids = _step_cleanup_run_ids(step, job_wd, job_env)
        if _cleanup_matches_run_id(
            ids, require_run_id=require_run_id, expected_run_id=expected_run_id
        ):
            return True
    return False


def _downstream_cleanup(
    jobs: dict[object, object],
    job_name: object,
    workflow_wd: str,
    pkg_e2e: dict[str, set[str]],
    *,
    require_run_id: bool,
    expected_run_id: str | None,
) -> bool:
    for other in jobs.values():
        if not isinstance(other, dict):
            continue
        needs = other.get("needs")
        depends = needs == job_name or (isinstance(needs, list) and job_name in needs)
        if (
            depends
            and _has_always(other)
            and _job_has_cleanup(
                other,
                workflow_wd,
                pkg_e2e,
                require_step_always=False,
                require_run_id=require_run_id,
                expected_run_id=expected_run_id,
            )
        ):
            return True
    return False


def _expand_run_commands(
    run: str, wd: str, pkg_cmds: dict[str, dict[str, str]]
) -> list[tuple[str, str]]:
    from workflow_shell import skip_launcher_prefix, split_shell_segments

    expanded: list[tuple[str, str]] = [(run, wd)]
    for logical in _shell_lines(run):
        for seg in split_shell_segments(logical):
            args, eff_wd = _strip_uv_run_with_dir(skip_launcher_prefix(seg.tokens), wd)
            if not args:
                continue
            head = PurePosixPath(args[0]).name.lower()
            if head not in {"npm", "pnpm", "yarn", "bun"}:
                continue
            pkg_dir, script, _ = _pkg_mgr_call(head, args[1:], eff_wd)
            if script and (cmd := pkg_cmds.get(_norm_wd_key(pkg_dir), {}).get(script)):
                expanded.append((cmd, pkg_dir))
    return expanded


def _inline_target_env(run: str) -> dict[str, str]:
    from workflow_shell import ENV_ASSIGN, SHELL_KEYWORDS, split_shell_segments

    found: dict[str, str] = {}
    for logical in _shell_lines(run):
        for seg in split_shell_segments(logical):
            for tok in seg.tokens:
                if tok in SHELL_KEYWORDS or tok == "export":
                    continue
                if ENV_ASSIGN.match(tok):
                    key, val = tok.split("=", 1)
                    if TARGET_KEY.search(key):
                        found[key] = val
                else:
                    break
    return found


def _default_configs_in_dir(wd: str, texts: dict[str, str]) -> list[str]:
    norm_wd = _norm_wd_key(wd)
    found: list[str] = []
    for name in texts:
        path = PurePosixPath(name)
        parent = "" if path.parent.as_posix() == "." else path.parent.as_posix()
        if parent == norm_wd and is_e2e_config(path):
            found.append(name)
    return found


def _step_config_is_hosted(
    run: str, wd: str, texts: dict[str, str], pkg_cmds: dict[str, dict[str, str]]
) -> bool:
    explicit: list[str] = []
    expanded = _expand_run_commands(run, wd, pkg_cmds)
    for cmd, cmd_wd in expanded:
        for raw in CONFIG_FLAG.findall(cmd):
            resolved = _join_wd(cmd_wd, raw)
            if resolved in texts:
                explicit.append(resolved)
    candidates = explicit or _default_configs_in_dir(wd, texts)
    return any(
        config_is_hosted(cfg_name, strip_comments(cfg_name, texts[cfg_name]))
        for cfg_name in candidates
    )


def _job_environment_name(job: dict[object, object]) -> str:
    env_val = job.get("environment")
    if isinstance(env_val, dict):
        env_val = env_val.get("name")
    return str(env_val) if env_val else ""


def _target_values_hosted(targets: list[str]) -> bool | None:
    if any(
        not LOCAL_URL_RE.search(t)
        and bool(HOSTED_URL_RE.search(t) or HOSTED_TARGET_WORD.search(t))
        for t in targets
    ):
        return True
    if any(LOCAL_URL_RE.search(t) for t in targets):
        return False
    return None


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
    step_wd = _step_working_dir(step, job_wd)
    eff_env = {**base_env, **_str_env(step.get("env")), **_inline_target_env(run_str)}
    targets = [val for key, val in eff_env.items() if TARGET_KEY.search(key)]
    targets.extend(TARGET_FLAG.findall(run_str))
    if deploy_env:
        targets.append(deploy_env)
    verdict = _target_values_hosted(targets)
    if verdict is not None:
        return verdict
    return bool(run_str) and _step_config_is_hosted(run_str, step_wd, texts, pkg_cmds)


def _job_is_hosted_e2e(
    job_name: str,
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
) -> bool:
    pkg_cmds, pkg_e2e = pkgs
    serialized = json.dumps(job, default=str)
    if LOCAL_STACK_E2E.search(serialized):
        return False
    job_wd = _defaults_working_dir(job) or workflow_wd
    steps = _job_steps(job)
    test_steps = [s for s in steps if _step_runs_tests(s, job_wd, pkg_e2e)]
    if any(_step_runs_cleanup(s, job_wd, pkg_e2e) for s in steps) and not test_steps:
        return False
    is_e2e = bool(E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)) or any(
        _step_runs_tests(s, job_wd, pkg_e2e, delegated_only=True) for s in steps
    )
    if not is_e2e:
        return False
    base_env = {**_str_env(workflow_env), **_str_env(job.get("env"))}
    deploy_env = _job_environment_name(job)
    check_steps = test_steps or [
        s
        for s in steps
        if not _step_runs_cleanup(s, job_wd, pkg_e2e) and isinstance(s.get("run"), str)
    ]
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

    args, _ = _strip_uv_run_with_dir(skip_launcher_prefix(tokens), "")
    if not args:
        return []
    head = PurePosixPath(args[0]).name.lower()
    if head not in {"playwright", "cypress", "pytest", "vitest", "jest"}:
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
) -> str | None:
    cleaned = raw.strip("'\"")
    if not cleaned or is_e2e_config(PurePosixPath(cleaned)):
        return None
    bases = [*sorted(cfg_dirs), wd] if cfg_dirs else [wd]
    for base in bases:
        cand = _join_wd(base, cleaned)
        exists = cand in texts or any(name.startswith(f"{cand}/") for name in texts)
        if not exists:
            continue
        if cfg_dirs and not any(
            cand == d or cand.startswith(f"{d}/") for d in cfg_dirs
        ):
            continue
        return cand
    return None


def _run_cli_dirs(
    run: str, wd: str, cfg_dirs: set[str], texts: dict[str, str]
) -> set[str]:
    from workflow_shell import split_shell_segments

    found: set[str] = set()
    for logical in _shell_lines(run):
        for seg in split_shell_segments(logical):
            for tok in _runner_positional_args(seg.tokens):
                if (
                    resolved := _resolve_cli_filter(tok, wd, cfg_dirs, texts)
                ) is not None:
                    found.add(resolved)
    return found


def _step_hosted_scope(
    run: str, wd: str, texts: dict[str, str], pkg_cmds: dict[str, dict[str, str]]
) -> set[str]:
    cfg_dirs: set[str] = set()
    expanded = _expand_run_commands(run, wd, pkg_cmds)
    for cmd, cmd_wd in expanded:
        for raw in CONFIG_FLAG.findall(cmd):
            resolved = _join_wd(cmd_wd, raw)
            if (cfg := texts.get(resolved)) is not None:
                cfg_dirs |= config_test_dirs(resolved, cfg)
    cli_dirs: set[str] = set()
    for cmd, cmd_wd in expanded:
        cli_dirs |= _run_cli_dirs(cmd, cmd_wd, cfg_dirs, texts)
    norm_wd = _norm_wd_key(wd)
    wd_dirs = {norm_wd} if norm_wd else set()
    return cli_dirs or cfg_dirs or wd_dirs


def _job_hosted_scope(
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
) -> tuple[bool, set[str]]:
    pkg_cmds, pkg_e2e = pkgs
    job_wd = _defaults_working_dir(job) or workflow_wd
    base_env = {**_str_env(workflow_env), **_str_env(job.get("env"))}
    deploy_env = _job_environment_name(job)
    runs: list[tuple[str, str]] = []
    for step in _job_steps(job):
        if (
            _step_runs_tests(step, job_wd, pkg_e2e)
            and isinstance(run := step.get("run"), str)
            and _step_is_hosted(step, base_env, job_wd, deploy_env, texts, pkg_cmds)
        ):
            runs.append((run, _step_working_dir(step, job_wd)))
    if not runs:
        return True, set()
    dirs: set[str] = set()
    for run, wd in runs:
        step_dirs = _step_hosted_scope(run, wd, texts, pkg_cmds)
        if not step_dirs:
            return True, set()
        dirs |= step_dirs
    return False, dirs


def _workflow_job_hits(
    name: str,
    jobs: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    texts: dict[str, str],
    pkgs: PkgInfo,
) -> tuple[list[str], bool, bool, set[str]]:
    _, pkg_e2e = pkgs
    hosted = [
        (job_name, job)
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        and _job_is_hosted_e2e(
            str(job_name), job, workflow_env, workflow_wd, texts, pkgs
        )
    ]
    if not hosted:
        return [], False, False, set()
    found: list[str] = []
    hosted_all = False
    hosted_dirs: set[str] = set()
    for job_name, job in hosted:
        need_id, expected_id = _job_run_id_requirement(job, workflow_wd, pkg_e2e)
        ok = _job_has_cleanup(
            job,
            workflow_wd,
            pkg_e2e,
            require_step_always=True,
            expected_run_id=expected_id,
        ) or _downstream_cleanup(
            jobs,
            job_name,
            workflow_wd,
            pkg_e2e,
            require_run_id=need_id,
            expected_run_id=expected_id,
        )
        if not ok:
            found.append(
                f"{name} job {job_name}: hosted E2E job must run `python3 .hooks/hard-eng.py e2e-cleanup` with `if: always()` after the tests"
            )
        all_flag, job_dirs = _job_hosted_scope(
            job, workflow_env, workflow_wd, texts, pkgs
        )
        hosted_all = hosted_all or all_flag
        hosted_dirs |= job_dirs
    return found, True, hosted_all, hosted_dirs


def _workflow_jobs_entry(
    name: str, text: str, all_pkg_keys: set[str]
) -> tuple[str, dict[object, object], object, str] | None:
    if not (
        name.startswith(".github/workflows/")
        and name.endswith((".yml", ".yaml"))
        and (E2E_JOB_RE.search(text) or any(key in text for key in all_pkg_keys))
    ):
        return None
    import yaml

    try:
        wf = yaml.safe_load(text)
    except yaml.YAMLError:
        return None
    jobs = wf.get("jobs") if isinstance(wf, dict) else None
    if not isinstance(jobs, dict):
        return None
    return name, jobs, wf.get("env"), _defaults_working_dir(wf)


def workflow_cleanup_hits(
    texts: dict[str, str],
) -> tuple[list[str], bool, bool, set[str]]:
    """Inspect GitHub Actions workflows for hosted E2E cleanup and scope."""
    pkgs = _package_scripts_and_e2e(texts)
    all_pkg_keys: set[str] = set()
    for keys in pkgs[1].values():
        all_pkg_keys |= keys
    found: list[str] = []
    has_hosted, hosted_all = False, False
    hosted_dirs: set[str] = set()
    for name, text in sorted(texts.items()):
        if (entry := _workflow_jobs_entry(name, text, all_pkg_keys)) is None:
            continue
        hits, has_h, all_h, dirs = _workflow_job_hits(
            entry[0], entry[1], entry[2], entry[3], texts, pkgs
        )
        found.extend(hits)
        has_hosted, hosted_all = has_hosted or has_h, hosted_all or all_h
        hosted_dirs |= dirs
    return found, has_hosted, hosted_all, hosted_dirs
