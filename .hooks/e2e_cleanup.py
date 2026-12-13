"""E2E cleanup: run-id tagging helper, leftovers command check, and hosted E2E CI job gate."""

import json
import os
import posixpath
import re
import secrets
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path, PurePosixPath

from e2e_accounts import (
    HOSTED_TARGET_WORD,
    HOSTED_URL_RE,
    config_test_dirs,
    hosted_spec_hits,
)

__all__ = [
    "E2E_CLEANUP_HEADER",
    "check_leftovers",
    "e2e_cleanup_hits",
    "is_older_tag",
    "run_cli",
    "run_tag",
]

E2E_CLEANUP_HEADER = "E2E-CLEANUP: Hosted E2E runs must tag created rows, restore mutated accounts in always-run blocks, and verify no leftovers remain:"
DEFAULT_PREFIX = "he-e2e"
E2E_JOB_RE = re.compile(r"\b(?:playwright|cypress|e2e)\b", re.IGNORECASE)
E2E_INSTALL_RE = re.compile(
    r"\b(?:playwright|cypress)\s+(?:install|install-deps|verify)\b", re.IGNORECASE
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
CONFIG_FLAG = re.compile(r"(?:--config|-c)(?:=|\s+)['\"]?([^\s'\"]+)['\"]?")
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
ALWAYS_EXPR = re.compile(
    r"^\s*(?:\$\{\{\s*)?always\s*\(\s*\)\s*(?:\}\})?\s*$", re.IGNORECASE
)
TABLE_COUNT_LINE = re.compile(r"^\s*([A-Za-z_][\w.-]*)\s*[:=]\s*(\d+)\s*$")
PY_SKIP_FLAGS = frozenset({"-u", "-B", "-E", "-s", "-S", "-O", "-OO", "-I"})
UV_RUN_VALUE_FLAGS = (
    frozenset({"-C", "-f", "-p", "--cache-dir", "--config-file", "--default-index"})
    | frozenset({"--directory", "--env-file", "--exclude-newer", "--extra"})
    | frozenset({"--extra-index-url", "--find-links", "--group", "--index"})
    | frozenset({"--index-url", "--link-mode", "--package", "--prerelease"})
    | frozenset({"--project", "--python", "--resolution", "--with"})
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
PKG_MGR_VALUE_FLAGS = frozenset(
    {"-C", "--cwd", "--dir", "--prefix", "-w", "--workspace"}
)
PW_NON_TEST_SUBS = frozenset(
    {"install", "install-deps", "verify", "show-report", "merge-reports"}
)
WORKSPACE_HARD_ENG = re.compile(
    r"^(?:\$GITHUB_WORKSPACE|\$\{GITHUB_WORKSPACE\}|\$\{\{\s*github\.workspace\s*\}\})/\.hooks/hard-eng\.py$"
)


def run_tag(run_id: str | None = None, *, prefix: str = DEFAULT_PREFIX) -> str:
    """Return a run-scoped tag for E2E-created rows."""
    resolved = (
        run_id
        or os.environ.get("HARD_ENG_E2E_RUN_ID")
        or os.environ.get("GITHUB_RUN_ID")
        or os.environ.get("CI_PIPELINE_ID")
        or f"{datetime.now(UTC).strftime('%Y%m%dT%H%M%SZ')}-{secrets.token_hex(4)}"
    )
    return f"{prefix}-{resolved}"


def is_older_tag(
    tag: str, current_run_id: str, *, prefix: str = DEFAULT_PREFIX
) -> bool:
    """True when `tag` is a run tag created by an earlier E2E run."""
    lead = f"{prefix}-"
    if not tag.startswith(lead):
        return False
    other = tag[len(lead) :]
    if not other or other == current_run_id:
        return False
    if other.isdigit() and current_run_id.isdigit():
        return int(other) < int(current_run_id)
    return other != current_run_id


def _leftovers_command(root: Path) -> list[str] | None:
    path = root / "hard-eng.gates.json"
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError):
        return None
    e2e = data.get("e2e") if isinstance(data, dict) else None
    cmd = e2e.get("leftovers") if isinstance(e2e, dict) else None
    if (
        isinstance(cmd, list)
        and cmd
        and all(isinstance(part, str) and part for part in cmd)
    ):
        return list(cmd)
    return None


def _is_int(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _parse_json_leftovers(parsed: object) -> list[tuple[str, int]] | int | None:
    if _is_int(parsed):
        return int(parsed)  # type: ignore[arg-type]
    if isinstance(parsed, dict) and all(_is_int(v) for v in parsed.values()):
        return [(str(k), int(v)) for k, v in parsed.items()]
    if isinstance(parsed, list) and all(
        isinstance(e, dict)
        and isinstance(e.get("table"), str)
        and _is_int(e.get("count"))
        for e in parsed
    ):
        return [(e["table"], int(e["count"])) for e in parsed]
    return None


def _parse_leftovers_output(text: str) -> list[tuple[str, int]] | int | None:
    stripped = text.strip()
    if not stripped:
        return None
    if stripped.isdigit():
        return int(stripped)
    try:
        return _parse_json_leftovers(json.loads(stripped))
    except json.JSONDecodeError:
        pass
    lines = [line for line in stripped.splitlines() if line.strip()]
    matches = [TABLE_COUNT_LINE.match(line) for line in lines]
    if not matches or any(m is None for m in matches):
        return None
    return [(m[1], int(m[2])) for m in matches if m is not None]


def check_leftovers(root: Path, run_id: str | None = None) -> list[str]:
    """Run the project's `e2e.leftovers` command and fail if any tagged rows or changed accounts remain."""
    command = _leftovers_command(root)
    if not command:
        return [
            "hard-eng.gates.json: e2e.leftovers is missing; declare the command that prints 0 when no tagged E2E rows or changed accounts remain"
        ]
    env = dict(os.environ)
    if run_id:
        env["HARD_ENG_E2E_RUN_ID"] = run_id
    done = subprocess.run(
        command,
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        detail = (done.stderr or done.stdout).strip() or f"exit {done.returncode}"
        return [f"e2e.leftovers command failed: {detail}"]
    parsed = _parse_leftovers_output(done.stdout)
    if parsed is None:
        return [
            f"e2e.leftovers must print 0 or table counts, got: {done.stdout.strip()!r}"
        ]
    if isinstance(parsed, int):
        if parsed == 0:
            return []
        return [f"e2e leftovers remain: {parsed} tagged rows or changed accounts"]
    nonzero = [(table, count) for table, count in parsed if count > 0]
    if not nonzero:
        return []
    detail = ", ".join(f"{table}: {count}" for table, count in nonzero)
    return [f"e2e leftovers remain: {detail}"]


def _has_always(mapping: dict[object, object]) -> bool:
    cond = mapping.get("if")
    return isinstance(cond, str) and bool(ALWAYS_EXPR.match(cond))


def _str_env(mapping: object) -> dict[str, str]:
    if not isinstance(mapping, dict):
        return {}
    return {str(k): str(v) for k, v in mapping.items() if v is not None}


def _skip_option_tokens(
    args: list[str], index: int, value_flags: frozenset[str]
) -> int:
    pos = index
    while pos < len(args) and args[pos].startswith("-"):
        if args[pos] == "--":
            return pos + 1
        pos += 2 if args[pos] in value_flags else 1
    return pos


def _strip_uv_run(args: list[str]) -> list[str]:
    if (
        len(args) >= 3
        and PurePosixPath(args[0]).name.lower() == "uv"
        and args[1] == "run"
    ):
        return args[_skip_option_tokens(args, 2, UV_RUN_VALUE_FLAGS) :]
    return args


def _is_repo_hard_eng_script(arg: str, wd: str) -> bool:
    if WORKSPACE_HARD_ENG.match(arg):
        return True
    if arg.startswith("/"):
        return False
    return _join_wd(wd, arg) == ".hooks/hard-eng.py"


def _segment_cleanup_args(tokens: list[str], wd: str = "") -> list[str] | None:
    from workflow_shell import skip_launcher_prefix

    args = _strip_uv_run(skip_launcher_prefix(tokens))
    if not args:
        return None
    head = PurePosixPath(args[0]).name.lower()
    if head in {"sh", "bash", "zsh"} and "-c" in args[1:]:
        pos = args.index("-c")
        if pos + 1 >= len(args):
            return None
        calls = _script_cleanup_calls(args[pos + 1], wd)
        return calls[0][1] if calls else None
    if (
        head == "hard-eng.py"
        and _is_repo_hard_eng_script(args[0], wd)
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
        and _is_repo_hard_eng_script(args[idx], wd)
        and args[idx + 1] == "e2e-cleanup"
    ):
        return args[idx + 2 :]
    return None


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


def _script_cleanup_calls(run: str, wd: str = "") -> list[tuple[list[str], list[str]]]:
    if "e2e-cleanup" not in run:
        return []
    from workflow_shell import logical_shell_lines, split_shell_segments

    calls: list[tuple[list[str], list[str]]] = []
    for _, logical, _ in logical_shell_lines(_flatten_shell_quotes(run)):
        for seg in split_shell_segments(logical):
            if seg.op not in {"&&", "||"}:
                extra = _segment_cleanup_args(seg.tokens, wd)
                if extra is not None:
                    calls.append((seg.tokens, extra))
    return calls


def _calls_any_script(
    cmds: dict[str, str],
    key: str,
    targets: set[str],
    seen: frozenset[str] = frozenset(),
) -> bool:
    from e2e_ports import DELEGATED_SCRIPT

    if key in seen or key not in cmds:
        return False
    return any(
        ref in targets or _calls_any_script(cmds, ref, targets, seen | {key})
        for ref in DELEGATED_SCRIPT.findall(cmds[key])
    )


def _pkg_e2e_keys(text: str) -> set[str]:
    from e2e_ports import E2E_SCRIPT_KEY

    try:
        manifest = json.loads(text)
    except ValueError:
        return set()
    scripts = manifest.get("scripts") if isinstance(manifest, dict) else None
    if not isinstance(scripts, dict):
        return set()
    cmds: dict[str, str] = {}
    for k, v in scripts.items():
        if isinstance(k, str) and isinstance(v, str):
            cmds[k] = v
    direct: set[str] = set()
    for k, cmd in cmds.items():
        if E2E_SCRIPT_KEY.search(k) or (
            E2E_JOB_RE.search(cmd) and not E2E_INSTALL_RE.search(cmd)
        ):
            direct.add(k)
    if not direct:
        return set()
    matched: set[str] = set()
    for k in cmds:
        if k in direct or _calls_any_script(cmds, k, direct):
            matched.add(k)
    return matched


def _e2e_package_scripts(texts: dict[str, str]) -> dict[str, set[str]]:
    found: dict[str, set[str]] = {}
    for name, text in texts.items():
        path = PurePosixPath(name)
        if path.name == "package.json" and (keys := _pkg_e2e_keys(text)):
            parent = path.parent.as_posix()
            found["" if parent == "." else parent] = keys
    return found


def _norm_wd_key(wd: str) -> str:
    normed = posixpath.normpath(wd).strip("/") if wd else ""
    return "" if normed == "." else normed


def _pkg_mgr_runs_test(
    head: str, rest: list[str], e2e_keys: set[str], *, delegated_only: bool
) -> bool:
    from e2e_ports import E2E_SCRIPT_KEY

    idx = _skip_option_tokens(rest, 0, PKG_MGR_VALUE_FLAGS)
    if idx >= len(rest):
        return False
    sub = rest[idx]
    if sub == "exec":
        return not delegated_only and _segment_is_test_cmd(
            rest[idx + 1 :], e2e_keys, "", delegated_only=False
        )
    if sub in {"test", "t"}:
        return not delegated_only or "test" in e2e_keys
    if sub == "run":
        script_idx = _skip_option_tokens(rest, idx + 1, PKG_MGR_VALUE_FLAGS)
        if script_idx >= len(rest):
            return False
        script = rest[script_idx]
        if script in e2e_keys:
            return True
        return not delegated_only and (
            script == "test" or bool(E2E_SCRIPT_KEY.search(script))
        )
    if head in {"pnpm", "yarn", "bun"}:
        if sub in e2e_keys:
            return True
        if not delegated_only and sub in {"playwright", "cypress"}:
            return _segment_is_test_cmd(rest[idx:], e2e_keys, "", delegated_only=False)
        return not delegated_only and bool(E2E_SCRIPT_KEY.search(sub))
    return False


def _runner_segment_is_test(head: str, args: list[str]) -> bool:
    from e2e_ports import E2E_SCRIPT_STEM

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
    tokens: list[str], e2e_keys: set[str], wd: str, *, delegated_only: bool = False
) -> bool:
    from workflow_shell import skip_launcher_prefix

    if _segment_cleanup_args(tokens, wd) is not None:
        return False
    args = _strip_uv_run(skip_launcher_prefix(tokens))
    if not args:
        return False
    head = PurePosixPath(args[0]).name.lower()
    if head in {"npm", "pnpm", "yarn", "bun"}:
        return _pkg_mgr_runs_test(
            head, args[1:], e2e_keys, delegated_only=delegated_only
        )
    return not delegated_only and _runner_segment_is_test(head, args)


def _run_has_tests(
    run: str,
    wd: str,
    pkg_e2e: dict[str, set[str]],
    *,
    delegated_only: bool = False,
) -> bool:
    from workflow_shell import logical_shell_lines, split_shell_segments

    e2e_keys = pkg_e2e.get(_norm_wd_key(wd), set())
    flat = _flatten_shell_quotes(run)
    return any(
        _segment_is_test_cmd(seg.tokens, e2e_keys, wd, delegated_only=delegated_only)
        for _, logical, _ in logical_shell_lines(flat)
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


def _has_nonempty_env(mapping: object, key: str) -> bool:
    return bool(_str_env(mapping).get(key, "").strip())


def _has_run_id_assign(tokens: list[str]) -> bool:
    return any(
        tok.startswith("HARD_ENG_E2E_RUN_ID=")
        and len(tok) > len("HARD_ENG_E2E_RUN_ID=")
        for tok in tokens
    )


def _extra_has_run_id_flag(extra: list[str]) -> bool:
    return any(
        (tok == "--run-id" and idx + 1 < len(extra) and bool(extra[idx + 1]))
        or (tok.startswith("--run-id=") and len(tok) > len("--run-id="))
        for idx, tok in enumerate(extra)
    )


def _is_export_run_id_segment(tokens: list[str], assigned: bool) -> bool:
    from workflow_shell import SHELL_KEYWORDS

    idx = next(
        (i for i, tok in enumerate(tokens) if tok not in SHELL_KEYWORDS), len(tokens)
    )
    if idx >= len(tokens) or tokens[idx] != "export":
        return False
    rest = tokens[idx + 1 :]
    return _has_run_id_assign(rest) or (assigned and "HARD_ENG_E2E_RUN_ID" in rest)


def _script_exports_run_id(run: str, wd: str) -> bool:
    if "HARD_ENG_E2E_RUN_ID" not in run and "--run-id" not in run:
        return False
    calls = _script_cleanup_calls(run, wd)
    if any(
        _has_run_id_assign(tokens) or _extra_has_run_id_flag(extra)
        for tokens, extra in calls
    ):
        return True
    from workflow_shell import logical_shell_lines, split_shell_segments

    segments: list[list[str]] = []
    for _, logical, _ in logical_shell_lines(_flatten_shell_quotes(run)):
        for seg in split_shell_segments(logical):
            segments.append(seg.tokens)
    assigned = any(_has_run_id_assign(tokens) for tokens in segments)
    return any(_is_export_run_id_segment(tokens, assigned) for tokens in segments)


def _step_carries_run_id(step: dict[object, object], job_wd: str) -> bool:
    run = step.get("run")
    wd = _step_working_dir(step, job_wd)
    return _has_nonempty_env(step.get("env"), "HARD_ENG_E2E_RUN_ID") or (
        isinstance(run, str) and _script_exports_run_id(run, wd)
    )


def _step_sets_custom_run_id(step: dict[object, object]) -> bool:
    if _has_nonempty_env(step.get("env"), "HARD_ENG_E2E_RUN_ID"):
        return True
    run = step.get("run")
    if not isinstance(run, str) or "HARD_ENG_E2E_RUN_ID=" not in run:
        return False
    from workflow_shell import logical_shell_lines, split_shell_segments

    return any(
        _has_run_id_assign(seg.tokens)
        for _, logical, _ in logical_shell_lines(_flatten_shell_quotes(run))
        for seg in split_shell_segments(logical)
    )


def _job_steps(job: dict[object, object]) -> list[dict[object, object]]:
    listed = job.get("steps")
    if not isinstance(listed, list):
        return []
    steps: list[dict[object, object]] = []
    for item in listed:
        if isinstance(item, dict):
            steps.append(item)
    return steps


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
) -> bool:
    job_wd = _defaults_working_dir(job) or workflow_wd
    steps = _job_steps(job)
    last_test = (
        _last_test_step_index(steps, job_wd, pkg_e2e) if require_step_always else -1
    )
    job_has_run_id = _has_nonempty_env(job.get("env"), "HARD_ENG_E2E_RUN_ID")
    return any(
        idx > last_test
        and _step_runs_cleanup(step, job_wd, pkg_e2e)
        and (
            _has_always(step)
            if require_step_always
            else ("if" not in step or _has_always(step))
        )
        and (not require_run_id or job_has_run_id or _step_carries_run_id(step, job_wd))
        for idx, step in enumerate(steps)
    )


def _job_uses_custom_run_id(job: dict[object, object]) -> bool:
    strategy = job.get("strategy")
    if isinstance(strategy, dict) and "matrix" in strategy:
        return True
    if _has_nonempty_env(job.get("env"), "HARD_ENG_E2E_RUN_ID"):
        return True
    return any(_step_sets_custom_run_id(step) for step in _job_steps(job))


def _downstream_cleanup(
    jobs: dict[object, object],
    job_name: object,
    workflow_wd: str,
    pkg_e2e: dict[str, set[str]],
    *,
    require_run_id: bool,
) -> bool:
    return any(
        isinstance(other, dict)
        and (
            other.get("needs") == job_name
            or (isinstance(needs := other.get("needs"), list) and job_name in needs)
        )
        and _has_always(other)
        and _job_has_cleanup(
            other,
            workflow_wd,
            pkg_e2e,
            require_step_always=False,
            require_run_id=require_run_id,
        )
        for other in jobs.values()
    )


def _target_steps_for_job(
    steps: list[dict[object, object]], job_wd: str, pkg_e2e: dict[str, set[str]]
) -> list[dict[object, object]]:
    test_steps: list[dict[object, object]] = []
    fallback: list[dict[object, object]] = []
    for step in steps:
        if _step_runs_tests(step, job_wd, pkg_e2e):
            test_steps.append(step)
        elif not _step_runs_cleanup(step, job_wd, pkg_e2e) and isinstance(
            step.get("run"), str
        ):
            fallback.append(step)
    return test_steps or fallback


def _job_targets(
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    pkg_e2e: dict[str, set[str]],
) -> list[str]:
    """The settings that name where an E2E job's tests go: merged workflow/job/step env values, base URL flags and the deploy environment."""
    job_wd = _defaults_working_dir(job) or workflow_wd
    steps = _job_steps(job)
    base_env = {**_str_env(workflow_env), **_str_env(job.get("env"))}
    effective: list[dict[str, str]] = []
    for step in _target_steps_for_job(steps, job_wd, pkg_e2e):
        effective.append({**base_env, **_str_env(step.get("env"))})
    if not effective:
        effective = [base_env]
    found: list[str] = []
    for env in effective:
        for key, value in env.items():
            if TARGET_KEY.search(key):
                found.append(value)
    for step in steps:
        if isinstance(run := step.get("run"), str):
            found.extend(TARGET_FLAG.findall(run))
    environment = job.get("environment")
    if isinstance(environment, dict):
        environment = environment.get("name")
    if environment:
        found.append(str(environment))
    return found


def _job_is_hosted_e2e(
    job_name: str,
    job: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    pkg_e2e: dict[str, set[str]],
) -> bool:
    serialized = json.dumps(job, default=str)
    job_wd = _defaults_working_dir(job) or workflow_wd
    is_e2e = bool(E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)) or any(
        _step_runs_tests(step, job_wd, pkg_e2e, delegated_only=True)
        for step in _job_steps(job)
    )
    if not is_e2e or LOCAL_STACK_E2E.search(serialized):
        return False
    return any(
        not LOCAL_URL_RE.search(target)
        and bool(HOSTED_URL_RE.search(target) or HOSTED_TARGET_WORD.search(target))
        for target in _job_targets(job, workflow_env, workflow_wd, pkg_e2e)
    )


def _defaults_working_dir(mapping: dict[object, object]) -> str:
    defaults = mapping.get("defaults")
    run = defaults.get("run") if isinstance(defaults, dict) else None
    wd = run.get("working-directory") if isinstance(run, dict) else None
    return wd.strip() if isinstance(wd, str) else ""


def _join_wd(wd: str, raw: str) -> str:
    joined = posixpath.join(wd, raw) if wd else raw
    return posixpath.normpath(joined).strip("/")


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

    args = _strip_uv_run(skip_launcher_prefix(tokens))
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
    from e2e_ports import is_e2e_config

    cleaned = raw.strip("'\"")
    if not cleaned or is_e2e_config(PurePosixPath(cleaned)):
        return None
    bases = [wd, *sorted(cfg_dirs)] if cfg_dirs else [wd]
    return next(
        (
            cand
            for base in bases
            if (cand := _join_wd(base, cleaned)) in texts
            or any(name.startswith(f"{cand}/") for name in texts)
        ),
        None,
    )


def _run_cli_dirs(
    run: str, wd: str, cfg_dirs: set[str], texts: dict[str, str]
) -> set[str]:
    from workflow_shell import logical_shell_lines, split_shell_segments

    found: set[str] = set()
    for _, logical, _ in logical_shell_lines(_flatten_shell_quotes(run)):
        for seg in split_shell_segments(logical):
            for tok in _runner_positional_args(seg.tokens):
                if (
                    resolved := _resolve_cli_filter(tok, wd, cfg_dirs, texts)
                ) is not None:
                    found.add(resolved)
    return found


def _step_working_dir(step: dict[object, object], default_wd: str) -> str:
    wd = step.get("working-directory")
    return wd.strip() if isinstance(wd, str) and wd.strip() else default_wd


def _step_hosted_scope(run: str, wd: str, texts: dict[str, str]) -> set[str]:
    cfg_dirs: set[str] = set()
    for raw in CONFIG_FLAG.findall(run):
        resolved = _join_wd(wd, raw)
        if (cfg := texts.get(resolved)) is not None:
            cfg_dirs |= config_test_dirs(resolved, cfg)
    cli_dirs = _run_cli_dirs(run, wd, cfg_dirs, texts)
    norm_wd = _norm_wd_key(wd)
    wd_dirs = {norm_wd} if norm_wd else set()
    return cli_dirs or cfg_dirs or wd_dirs


def _job_hosted_scope(
    job: dict[object, object],
    workflow_wd: str,
    texts: dict[str, str],
    pkg_e2e: dict[str, set[str]],
) -> tuple[bool, set[str]]:
    job_wd = _defaults_working_dir(job) or workflow_wd
    runs: list[tuple[str, str]] = []
    for step in _job_steps(job):
        if _step_runs_tests(step, job_wd, pkg_e2e) and isinstance(
            run := step.get("run"), str
        ):
            runs.append((run, _step_working_dir(step, job_wd)))
    if not runs:
        return True, set()
    dirs: set[str] = set()
    for run, wd in runs:
        step_dirs = _step_hosted_scope(run, wd, texts)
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
    pkg_e2e: dict[str, set[str]],
) -> tuple[list[str], bool, bool, set[str]]:
    hosted: list[tuple[object, dict[object, object]]] = []
    for job_name, job in jobs.items():
        if isinstance(job, dict) and _job_is_hosted_e2e(
            str(job_name), job, workflow_env, workflow_wd, pkg_e2e
        ):
            hosted.append((job_name, job))
    if not hosted:
        return [], False, False, set()
    found: list[str] = []
    hosted_all = False
    hosted_dirs: set[str] = set()
    for job_name, job in hosted:
        if not (
            _job_has_cleanup(job, workflow_wd, pkg_e2e, require_step_always=True)
            or _downstream_cleanup(
                jobs,
                job_name,
                workflow_wd,
                pkg_e2e,
                require_run_id=_job_uses_custom_run_id(job),
            )
        ):
            found.append(
                f"{name} job {job_name}: hosted E2E job must run `python3 .hooks/hard-eng.py e2e-cleanup` with `if: always()` after the tests"
            )
        all_flag, job_dirs = _job_hosted_scope(job, workflow_wd, texts, pkg_e2e)
        hosted_all = hosted_all or all_flag
        hosted_dirs |= job_dirs
    return found, True, hosted_all, hosted_dirs


def _parse_workflow(text: str) -> dict[object, object] | None:
    import yaml

    try:
        loaded = yaml.safe_load(text)
    except yaml.YAMLError:
        return None
    return loaded if isinstance(loaded, dict) else None


def _workflow_jobs_entry(
    name: str, text: str, all_pkg_keys: set[str]
) -> tuple[str, dict[object, object], object, str] | None:
    if not (
        name.startswith(".github/workflows/")
        and name.endswith((".yml", ".yaml"))
        and (E2E_JOB_RE.search(text) or any(key in text for key in all_pkg_keys))
    ):
        return None
    wf = _parse_workflow(text)
    if wf is None:
        return None
    jobs = wf.get("jobs")
    return (
        (name, jobs, wf.get("env"), _defaults_working_dir(wf))
        if isinstance(jobs, dict)
        else None
    )


def _workflow_cleanup_hits(
    texts: dict[str, str],
) -> tuple[list[str], bool, bool, set[str]]:
    pkg_e2e = _e2e_package_scripts(texts)
    all_pkg_keys: set[str] = set()
    for keys in pkg_e2e.values():
        all_pkg_keys |= keys
    found: list[str] = []
    has_hosted = False
    hosted_all = False
    hosted_dirs: set[str] = set()
    for name, text in sorted(texts.items()):
        entry = _workflow_jobs_entry(name, text, all_pkg_keys)
        if entry is None:
            continue
        _, jobs, env, wd = entry
        hits, has_h, all_h, dirs = _workflow_job_hits(
            name, jobs, env, wd, texts, pkg_e2e
        )
        found.extend(hits)
        has_hosted = has_hosted or has_h
        hosted_all = hosted_all or all_h
        hosted_dirs |= dirs
    return found, has_hosted, hosted_all, hosted_dirs


def e2e_cleanup_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Fail when a hosted E2E workflow lacks `if: always()` cleanup or `e2e.leftovers`, or a hosted spec mutates account state without an always-run restore."""
    found, has_hosted, hosted_all, hosted_dirs = _workflow_cleanup_hits(texts)
    if has_hosted and _leftovers_command(root) is None:
        found.append(
            "hard-eng.gates.json: hosted E2E job found without `e2e.leftovers`; "
            'add `"e2e": {"leftovers": [<command>]}` that prints 0 when no tagged rows or changed accounts remain'
        )
    found += hosted_spec_hits(texts, hosted_all=hosted_all, hosted_dirs=hosted_dirs)
    return found


def run_cli(root: Path, *, tag_only: bool, run_id: str | None) -> int:
    if tag_only:
        print(run_tag(run_id))
        return 0
    findings = check_leftovers(root, run_id=run_id)
    if findings:
        print("\n".join(findings), file=sys.stderr)
        return 1
    return 0
