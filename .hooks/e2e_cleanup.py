"""E2E cleanup: run-id tagging helper, leftovers command check, and hosted E2E CI job gate."""

import json
import os
import re
import secrets
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path

from e2e_accounts import (
    HOSTED_TARGET_WORD,
    HOSTED_URL_RE,
    has_hosted_config,
    hosted_spec_hits,
)
from e2e_ports import E2E_PORT_HEADER, e2e_port_hits

__all__ = [
    "E2E_CLEANUP_HEADER",
    "E2E_PORT_HEADER",
    "check_leftovers",
    "e2e_cleanup_hits",
    "e2e_port_hits",
    "is_older_tag",
    "run_cli",
    "run_tag",
]

E2E_CLEANUP_HEADER = "E2E-CLEANUP: Hosted E2E runs must tag created rows, restore mutated accounts in always-run blocks, and verify no leftovers remain:"
DEFAULT_PREFIX = "he-e2e"
E2E_JOB_RE = re.compile(r"\b(?:playwright|cypress|e2e)\b", re.IGNORECASE)
LOCAL_URL_RE = re.compile(
    r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0)\b", re.IGNORECASE
)
TARGET_KEY = re.compile(
    r"(?:^|_)(?:BASE_?URL|APP_URL|SITE_URL|TARGET_URL)$|^(?:E2E|PLAYWRIGHT|CYPRESS)_\w*URL$",
    re.IGNORECASE,
)
TARGET_FLAG = re.compile(r"--(?:base-?url|baseURL)[= ]+(\S+)", re.IGNORECASE)
LOCAL_STACK_E2E = re.compile(r"\bscripts/local-stack\.sh\s+e2e\b")
CLEANUP_CMD_RE = re.compile(r"\bhard-eng\.py\s+e2e-cleanup\b")
ALWAYS_EXPR = re.compile(r"\balways\s*\(\s*\)", re.IGNORECASE)
TABLE_COUNT_LINE = re.compile(r"^\s*([A-Za-z_][\w.-]*)\s*[:=]\s*(\d+)\s*$")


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
    rows: list[tuple[str, int]] = []
    for line in stripped.splitlines():
        if not line.strip():
            continue
        match = TABLE_COUNT_LINE.match(line)
        if not match:
            return None
        rows.append((match[1], int(match[2])))
    return rows or None


def check_leftovers(root: Path, run_id: str | None = None) -> list[str]:
    """Run the project's `e2e.leftovers` command and fail if any tagged rows remain."""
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
    return isinstance(cond, str) and bool(ALWAYS_EXPR.search(cond))


def _step_runs_cleanup(step: object) -> bool:
    return (
        isinstance(step, dict)
        and isinstance(step.get("run"), str)
        and bool(CLEANUP_CMD_RE.search(step["run"]))
    )


def _job_has_cleanup(
    job: dict[object, object], *, require_step_always: bool = True
) -> bool:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return False
    for step in steps:
        if not _step_runs_cleanup(step):
            continue
        assert isinstance(step, dict)
        if require_step_always:
            if _has_always(step):
                return True
        elif "if" not in step or _has_always(step):
            return True
    return False


def _job_has_any_cleanup(job: dict[object, object]) -> bool:
    steps = job.get("steps")
    return isinstance(steps, list) and any(_step_runs_cleanup(step) for step in steps)


def _downstream_cleanup(
    jobs: dict[object, object], job_name: object, *, require_always: bool
) -> bool:
    for other in jobs.values():
        if not isinstance(other, dict):
            continue
        needs = other.get("needs")
        depends = needs == job_name or (isinstance(needs, list) and job_name in needs)
        if not depends:
            continue
        if require_always:
            if _has_always(other) and _job_has_cleanup(
                other, require_step_always=False
            ):
                return True
        elif _job_has_any_cleanup(other):
            return True
    return False


def _job_targets(job: dict[object, object]) -> list[str]:
    """The settings that name where an E2E job's tests go: URL-like env values, base URL flags and the deploy environment."""
    listed = job.get("steps")
    steps = (
        [s for s in listed if isinstance(s, dict)] if isinstance(listed, list) else []
    )
    found = [
        str(value)
        for env in (job.get("env"), *(step.get("env") for step in steps))
        if isinstance(env, dict)
        for key, value in env.items()
        if TARGET_KEY.search(str(key))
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


def _job_is_hosted_e2e(job_name: str, job: dict[object, object]) -> bool:
    serialized = json.dumps(job, default=str)
    if not (E2E_JOB_RE.search(job_name) or E2E_JOB_RE.search(serialized)):
        return False
    if LOCAL_STACK_E2E.search(serialized):
        return False
    return any(
        not LOCAL_URL_RE.search(target)
        and bool(HOSTED_URL_RE.search(target) or HOSTED_TARGET_WORD.search(target))
        for target in _job_targets(job)
    )


def _workflow_job_hits(name: str, jobs: dict[object, object]) -> tuple[list[str], bool]:
    found: list[str] = []
    has_hosted = False
    for job_name, job in jobs.items():
        if not isinstance(job, dict) or not _job_is_hosted_e2e(str(job_name), job):
            continue
        has_hosted = True
        if _job_has_cleanup(job, require_step_always=True) or _downstream_cleanup(
            jobs, job_name, require_always=True
        ):
            continue
        if _job_has_any_cleanup(job) or _downstream_cleanup(
            jobs, job_name, require_always=False
        ):
            found.append(
                f"{name} job {job_name}: hosted E2E cleanup step must run with `if: always()`"
            )
        else:
            found.append(
                f"{name} job {job_name}: hosted E2E job lacks an e2e-cleanup step; "
                "add `python3 .hooks/hard-eng.py e2e-cleanup` (with `if: always()`)"
            )
    return found, has_hosted


def _workflow_cleanup_hits(texts: dict[str, str]) -> tuple[list[str], bool]:
    import yaml

    found: list[str] = []
    has_hosted = False
    for name, text in sorted(texts.items()):
        if not (
            name.startswith(".github/workflows/")
            and name.endswith((".yml", ".yaml"))
            and E2E_JOB_RE.search(text)
        ):
            continue
        try:
            workflow = yaml.safe_load(text)
        except yaml.YAMLError:
            continue
        jobs = workflow.get("jobs") if isinstance(workflow, dict) else None
        if isinstance(jobs, dict):
            job_hits, job_hosted = _workflow_job_hits(name, jobs)
            found += job_hits
            has_hosted = has_hosted or job_hosted
    return found, has_hosted


def e2e_cleanup_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Fail when a hosted E2E workflow lacks `if: always()` cleanup or `e2e.leftovers`, or a hosted spec mutates account state without an always-run restore."""
    found, has_hosted = _workflow_cleanup_hits(texts)
    if has_hosted and _leftovers_command(root) is None:
        found.append(
            "hard-eng.gates.json: hosted E2E job found without `e2e.leftovers`; "
            'add `"e2e": {"leftovers": [<command>]}` that prints 0 when no tagged rows or changed accounts remain'
        )
    repo_hosted = has_hosted or has_hosted_config(texts)
    found += hosted_spec_hits(texts, repo_hosted)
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
