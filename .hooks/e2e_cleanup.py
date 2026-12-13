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
TEST_RUN_RE = re.compile(
    r"\b(?:(?:npm|pnpm|yarn|bun)\s+(?:run\s+)?test\b|pytest\b|vitest\b|jest\b)",
    re.IGNORECASE,
)
LOCAL_URL_RE = re.compile(
    r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?::|/|\s|['\"`]|$)",
    re.IGNORECASE,
)
TARGET_KEY = re.compile(
    r"(?:^|_)(?:BASE_?URL|APP_URL|SITE_URL|TARGET_URL)$|^(?:E2E|PLAYWRIGHT|CYPRESS)_\w*URL$",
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


def _strip_uv_run(args: list[str]) -> list[str]:
    if (
        len(args) >= 3
        and PurePosixPath(args[0]).name.lower() == "uv"
        and args[1] == "run"
    ):
        idx = next(
            (i for i in range(2, len(args)) if not args[i].startswith("-")), len(args)
        )
        return args[idx:]
    return args


def _segment_cleanup_args(tokens: list[str]) -> list[str] | None:
    from workflow_shell import skip_launcher_prefix

    args = _strip_uv_run(skip_launcher_prefix(tokens))
    if not args:
        return None
    head = PurePosixPath(args[0]).name.lower()
    if head in {"sh", "bash", "zsh"} and "-c" in args[1:]:
        pos = args.index("-c")
        if pos + 1 >= len(args):
            return None
        calls = _script_cleanup_calls(args[pos + 1])
        return calls[0][1] if calls else None
    if head == "hard-eng.py" and len(args) >= 2 and args[1] == "e2e-cleanup":
        return args[2:]
    if not head.startswith("python"):
        return None
    idx = next(
        (i for i in range(1, len(args)) if args[i] not in PY_SKIP_FLAGS), len(args)
    )
    if (
        idx + 1 < len(args)
        and PurePosixPath(args[idx]).name == "hard-eng.py"
        and args[idx + 1] == "e2e-cleanup"
    ):
        return args[idx + 2 :]
    return None


def _step_quote_char(ch: str, quote: str, escaped: bool) -> tuple[str, str, bool]:
    if escaped:
        return ch, quote, False
    if ch == "\\" and quote != "'":
        return ch, quote, True
    if not quote and ch in ("'", '"'):
        return ch, ch, False
    if quote and ch == quote:
        return ch, "", False
    return (" " if quote and ch == "\n" else ch), quote, False


def _flatten_shell_quotes(run: str) -> str:
    if "\n" not in run or ("'" not in run and '"' not in run):
        return run
    quote = ""
    escaped = False
    out: list[str] = []
    for ch in run:
        emitted, quote, escaped = _step_quote_char(ch, quote, escaped)
        out.append(emitted)
    return "".join(out)


def _script_cleanup_calls(run: str) -> list[tuple[list[str], list[str]]]:
    if "e2e-cleanup" not in run:
        return []
    from workflow_shell import logical_shell_lines, split_shell_segments

    flat = _flatten_shell_quotes(run)
    return [
        (seg.tokens, extra)
        for _, logical, _ in logical_shell_lines(flat)
        for seg in split_shell_segments(logical)
        if (extra := _segment_cleanup_args(seg.tokens)) is not None
    ]


def _step_runs_cleanup(step: dict[object, object]) -> bool:
    run = step.get("run")
    return isinstance(run, str) and bool(_script_cleanup_calls(run))


def _has_nonempty_env(mapping: object, key: str) -> bool:
    return bool(_str_env(mapping).get(key, "").strip())


def _script_sets_run_id(run: str) -> bool:
    if "HARD_ENG_E2E_RUN_ID" not in run and "--run-id" not in run:
        return False
    from workflow_shell import logical_shell_lines, split_shell_segments

    tokens = [
        tok
        for _, logical, _ in logical_shell_lines(run)
        for seg in split_shell_segments(logical)
        for tok in seg.tokens
    ]
    return any(
        tok.startswith("HARD_ENG_E2E_RUN_ID=")
        and len(tok) > len("HARD_ENG_E2E_RUN_ID=")
        for tok in tokens
    ) or any(
        "--run-id" in extra or any(a.startswith("--run-id=") for a in extra)
        for _, extra in _script_cleanup_calls(run)
    )


def _step_carries_run_id(step: dict[object, object]) -> bool:
    run = step.get("run")
    return _has_nonempty_env(step.get("env"), "HARD_ENG_E2E_RUN_ID") or (
        isinstance(run, str) and _script_sets_run_id(run)
    )


def _job_steps(job: dict[object, object]) -> list[dict[object, object]]:
    listed = job.get("steps")
    steps: list[dict[object, object]] = (
        [s for s in listed if isinstance(s, dict)] if isinstance(listed, list) else []
    )
    return steps


def _last_test_step_index(steps: list[dict[object, object]]) -> int:
    test_idxs = [
        idx
        for idx, step in enumerate(steps)
        if not _step_runs_cleanup(step)
        and isinstance(run := step.get("run"), str)
        and (
            (E2E_JOB_RE.search(run) and not E2E_INSTALL_RE.search(run))
            or TEST_RUN_RE.search(run)
        )
    ]
    if test_idxs:
        return max(test_idxs)
    run_idxs = [
        idx
        for idx, step in enumerate(steps)
        if not _step_runs_cleanup(step)
        and isinstance(run := step.get("run"), str)
        and not E2E_INSTALL_RE.search(run)
    ]
    return max(run_idxs, default=-1)


def _job_has_cleanup(
    job: dict[object, object],
    *,
    require_step_always: bool = True,
    require_run_id: bool = False,
) -> bool:
    steps = _job_steps(job)
    last_test = _last_test_step_index(steps) if require_step_always else -1
    job_has_run_id = _has_nonempty_env(job.get("env"), "HARD_ENG_E2E_RUN_ID")
    return any(
        idx > last_test
        and _step_runs_cleanup(step)
        and (
            _has_always(step)
            if require_step_always
            else ("if" not in step or _has_always(step))
        )
        and (not require_run_id or job_has_run_id or _step_carries_run_id(step))
        for idx, step in enumerate(steps)
    )


def _job_uses_custom_run_id(job: dict[object, object]) -> bool:
    strategy = job.get("strategy")
    if isinstance(strategy, dict) and "matrix" in strategy:
        return True
    if _has_nonempty_env(job.get("env"), "HARD_ENG_E2E_RUN_ID"):
        return True
    return any(_step_carries_run_id(step) for step in _job_steps(job))


def _downstream_cleanup(
    jobs: dict[object, object], job_name: object, *, require_run_id: bool
) -> bool:
    return any(
        isinstance(other, dict)
        and (
            other.get("needs") == job_name
            or (isinstance(needs := other.get("needs"), list) and job_name in needs)
        )
        and _has_always(other)
        and _job_has_cleanup(
            other, require_step_always=False, require_run_id=require_run_id
        )
        for other in jobs.values()
    )


def _job_targets(job: dict[object, object], workflow_env: object) -> list[str]:
    """The settings that name where an E2E job's tests go: merged workflow/job/step env values, base URL flags and the deploy environment."""
    steps = _job_steps(job)
    base_env = {**_str_env(workflow_env), **_str_env(job.get("env"))}
    run_steps = [
        s for s in steps if not _step_runs_cleanup(s) and isinstance(s.get("run"), str)
    ]
    target_steps = [
        s for s in run_steps if E2E_JOB_RE.search(str(s.get("run", "")))
    ] or run_steps
    step_envs = [{**base_env, **_str_env(step.get("env"))} for step in target_steps]
    effective = step_envs or [base_env]
    found = [
        value
        for env in effective
        for key, value in env.items()
        if TARGET_KEY.search(key)
    ]
    found += [
        flag
        for step in steps
        if isinstance(run := step.get("run"), str)
        for flag in TARGET_FLAG.findall(run)
    ]
    environment = job.get("environment")
    if isinstance(environment, dict):
        environment = environment.get("name")
    return [*found, *([str(environment)] if environment else [])]


def _job_is_hosted_e2e(
    job_name: str, job: dict[object, object], workflow_env: object
) -> bool:
    serialized = json.dumps(job, default=str)
    if not (E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)):
        return False
    if LOCAL_STACK_E2E.search(serialized):
        return False
    return any(
        not LOCAL_URL_RE.search(target)
        and bool(HOSTED_URL_RE.search(target) or HOSTED_TARGET_WORD.search(target))
        for target in _job_targets(job, workflow_env)
    )


def _defaults_working_dir(mapping: dict[object, object]) -> str:
    defaults = mapping.get("defaults")
    run = defaults.get("run") if isinstance(defaults, dict) else None
    wd = run.get("working-directory") if isinstance(run, dict) else None
    return wd.strip() if isinstance(wd, str) else ""


def _join_wd(wd: str, raw: str) -> str:
    joined = posixpath.join(wd, raw) if wd else raw
    return posixpath.normpath(joined).strip("/")


def _run_cli_dirs(run: str, wd: str, texts: dict[str, str]) -> set[str]:
    from workflow_shell import logical_shell_lines, split_shell_segments

    tokens = [
        tok.strip("'\"")
        for _, logical, _ in logical_shell_lines(run)
        for seg in split_shell_segments(logical)
        for tok in seg.tokens
        if "/" in tok and not tok.startswith("-")
    ]
    normed = [_join_wd(wd, tok) for tok in tokens]
    return {
        cand
        for cand in normed
        if cand in texts or any(name.startswith(f"{cand}/") for name in texts)
    }


def _step_working_dir(step: dict[object, object], default_wd: str) -> str:
    wd = step.get("working-directory")
    return wd.strip() if isinstance(wd, str) and wd.strip() else default_wd


def _job_hosted_scope(
    job: dict[object, object], workflow_wd: str, texts: dict[str, str]
) -> tuple[bool, set[str]]:
    job_wd = _defaults_working_dir(job) or workflow_wd
    runs = [
        (run, _step_working_dir(step, job_wd))
        for step in _job_steps(job)
        if not _step_runs_cleanup(step)
        and isinstance(run := step.get("run"), str)
        and (E2E_JOB_RE.search(run) and not E2E_INSTALL_RE.search(run))
    ]
    cfg_dirs = {
        d
        for run, wd in runs
        for raw in CONFIG_FLAG.findall(run)
        if (cfg := texts.get(resolved := _join_wd(wd, raw))) is not None
        for d in config_test_dirs(resolved, cfg)
    }
    cli_dirs = {d for run, wd in runs for d in _run_cli_dirs(run, wd, texts)}
    wd_dirs = (
        {posixpath.normpath(wd).strip("/") for _, wd in runs if wd}
        if runs and all(wd for _, wd in runs)
        else set()
    )
    dirs = cfg_dirs | cli_dirs or wd_dirs
    return (not dirs), dirs


def _workflow_job_hits(
    name: str,
    jobs: dict[object, object],
    workflow_env: object,
    workflow_wd: str,
    texts: dict[str, str],
) -> tuple[list[str], bool, bool, set[str]]:
    hosted = [
        (job_name, job)
        for job_name, job in jobs.items()
        if isinstance(job, dict)
        and _job_is_hosted_e2e(str(job_name), job, workflow_env)
    ]
    if not hosted:
        return [], False, False, set()
    found = [
        f"{name} job {job_name}: hosted E2E job must run `python3 .hooks/hard-eng.py e2e-cleanup` with `if: always()` after the tests"
        for job_name, job in hosted
        if not (
            _job_has_cleanup(job, require_step_always=True)
            or _downstream_cleanup(
                jobs, job_name, require_run_id=_job_uses_custom_run_id(job)
            )
        )
    ]
    scopes = [_job_hosted_scope(job, workflow_wd, texts) for _, job in hosted]
    hosted_all = any(flag for flag, _ in scopes)
    hosted_dirs = {d for _, dirs in scopes for d in dirs}
    return found, True, hosted_all, hosted_dirs


def _parse_workflow(text: str) -> dict[object, object] | None:
    import yaml

    try:
        loaded = yaml.safe_load(text)
    except yaml.YAMLError:
        return None
    return loaded if isinstance(loaded, dict) else None


def _workflow_jobs_entry(
    name: str, text: str
) -> tuple[str, dict[object, object], object, str] | None:
    if not (
        name.startswith(".github/workflows/")
        and name.endswith((".yml", ".yaml"))
        and E2E_JOB_RE.search(text)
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
    results = [
        _workflow_job_hits(name, jobs, env, wd, texts)
        for name, text in sorted(texts.items())
        if (entry := _workflow_jobs_entry(name, text)) is not None
        for _, jobs, env, wd in (entry,)
    ]
    found = [hit for hits, _, _, _ in results for hit in hits]
    has_hosted = any(h for _, h, _, _ in results)
    hosted_all = any(a for _, _, a, _ in results)
    hosted_dirs = {d for _, _, _, dirs in results for d in dirs}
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
