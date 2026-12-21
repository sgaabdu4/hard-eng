"""Whether a project job already did its work on this tree, from the host's own Actions records (#1617)."""

import os
import time
from pathlib import Path

from gate_config import JsonValue

EVENTS = ("pull_request", "push")
MAX_AGE_DAYS = 7
NOT_COVERED = (
    "no covering commit: this run is not a branch push or a release pull request "
    "of a project with a shipping policy."
)

Record = dict[str, JsonValue]


def reuse_command(root: Path, job: str, base: str) -> int:
    reused, reason = _answer(root, job, base)
    value = "true" if reused else "false"
    print(f"reused={value}\nReason: {reason}", flush=True)
    if output := os.environ.get("GITHUB_OUTPUT"):
        with Path(output).open("a", encoding="utf-8") as file:
            file.write(f"reused={value}\n")
    return 0


def _answer(root: Path, job: str, base: str) -> tuple[bool, str]:
    own = os.environ.get("GITHUB_JOB", "")
    if job != own:
        return False, f"--job {job} names another job; GITHUB_JOB is {own or 'not set'}."
    try:
        if refusal := _workflow_refusal(root, job):
            return False, refusal
    except (ValueError, OSError, ImportError) as error:
        return False, f"the workflow file cannot be read: {error}."
    try:
        covered = _covering(root, base)
    except (ValueError, OSError) as error:
        return False, f"no covering commit: {error}."
    if covered is None:
        return False, NOT_COVERED
    try:
        return _evidence(root, job, *covered)
    except (ValueError, OSError) as error:
        return False, f"the lookup failed: {error}."


def _workflow_refusal(root: Path, job: str) -> str | None:
    """Why the checkout's workflow file lets another job's record carry the name `job`; None when only this job can."""
    from ci_jobs import workflow_jobs
    from ci_usage import _workflow_path
    from shipping import ShippingError

    path = _workflow_path()
    if not path:
        return "GITHUB_WORKFLOW_REF names no workflow file."
    import yaml

    try:
        jobs = workflow_jobs(yaml.safe_load((root / path).read_text(encoding="utf-8")))
    except yaml.YAMLError as error:
        raise ShippingError(f"{path} is not valid YAML") from error
    if any(isinstance(spec, dict) and "uses" in spec for spec in jobs.values()):
        return f"{path} has a job that calls a reusable workflow."
    spec = jobs.get(job)
    if not isinstance(spec, dict):
        return f"{path} has no job {job}."
    if spec.get("name", job) != job:
        return f"job {job} has the display name {spec.get('name')}."
    strategy = spec.get("strategy")
    if isinstance(strategy, dict) and "matrix" in strategy:
        return f"job {job} is expanded by a matrix."
    for key, other in jobs.items():
        if key != job and isinstance(other, dict) and other.get("name") == job:
            return f"job {key} also has the display name {job}."
    return None


def _covering(root: Path, base: str) -> tuple[str, tuple[str, ...]] | None:
    """The covering commit and the events whose runs tested its tree: a request run tested a merge with its base, which only a base push's head is shown to contain."""
    from ci_usage import covering_revision, reuse_case
    from shipping import load_policy

    policy = load_policy(root, required=False)
    case = None if policy is None else reuse_case(root, policy["base"])
    if case is None or case[2] is not None:
        return None
    head = covering_revision(root, base, case[0], case[1], contained_only=True)
    return head, ("push",) if case[1] else EVENTS


def _evidence(
    root: Path, job: str, head: str, events: tuple[str, ...]
) -> tuple[bool, str]:
    from ci_usage import _workflow_path
    from shipping import ShippingError, _api_items, _repo

    current = os.environ.get("GITHUB_RUN_ID", "")
    if not current.isdigit():
        raise ShippingError("GITHUB_RUN_ID is not set")
    repository = _repo(os.environ.get("GITHUB_REPOSITORY"), "workflow")
    runs = _api_items(
        root,
        f"repos/{repository}/actions/runs?head_sha={head}&per_page=100",
        "workflow_runs",
        "workflow runs",
    )
    kept: list[Record] = []
    refused: list[str] = []
    for run in runs:
        why = _refused_run(
            run, repository, head, int(current), (_workflow_path(), events)
        )
        if why:
            refused.append(why)
        else:
            kept.append(run)
    if not kept:
        return False, (
            f"no earlier run on {head} counts: {'; '.join(refused) or 'none found'}."
        )
    return _judged(root, repository, max(kept, key=_run_id), job, head)


def _run_id(run: Record) -> int:
    from shipping import ShippingError

    value = run.get("id")
    if type(value) is not int or value <= 0:
        raise ShippingError("workflow run has no valid id")
    return value


def _refused_run(
    run: Record,
    repository: str,
    head: str,
    current: int,
    allowed: tuple[str, tuple[str, ...]],
) -> str | None:
    from shipping import _object, _repo, _sha, _text

    workflow, events = allowed
    run_id = _run_id(run)
    if run_id == current:
        return f"run {run_id} is this run"
    if run.get("head_repository") is None:
        return f"run {run_id} has no head repository"
    sides = [
        _repo(_object(run.get(side), f"workflow run {side}").get("full_name"), "run")
        for side in ("repository", "head_repository")
    ]
    event = _text(run, "event", "workflow run")
    path = _text(run, "path", "workflow run")
    sha = _sha(run.get("head_sha"), "workflow run")
    for failed, why in (
        (sides[0] != repository, f"is in {sides[0]}"),
        (sides[1] != repository, f"has its head in {sides[1]}"),
        (sha != head, f"is on {sha}"),
        (event not in events, f"was started by {event}"),
        (path != workflow, f"is from {path}"),
    ):
        if failed:
            return f"run {run_id} {why}"
    return None


def _judged(
    root: Path, repository: str, run: Record, job: str, head: str
) -> tuple[bool, str]:
    """The newest attempt of the newest allowed run decides, before any test of success."""
    from shipping import ShippingError, _api_items, _text

    run_id, attempt = _run_id(run), run.get("run_attempt")
    if type(attempt) is not int or attempt < 1:
        raise ShippingError("workflow run has no valid run_attempt")
    where = f"run {run_id} attempt {attempt}"
    if (status := _text(run, "status", "workflow run")) != "completed":
        return False, f"{where} is {status}."
    if (conclusion := _text(run, "conclusion", "workflow run")) != "success":
        return False, f"{where} ended {conclusion}."
    jobs = _api_items(
        root,
        f"repos/{repository}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100",
        "jobs",
        "workflow jobs",
    )
    named = [record for record in jobs if _text(record, "name", "workflow job") == job]
    if len(named) != 1:
        return False, f"{where} has {len(named) or 'no'} jobs named {job}."
    return _did_the_work(named[0], f"job {job} in {where}", attempt, head)


def _did_the_work(
    record: Record, where: str, attempt: int, head: str
) -> tuple[bool, str]:
    from shipping import ShippingError, _object, _text, _timestamp

    if record.get("run_attempt") != attempt:
        return False, f"{where} is a record of attempt {record.get('run_attempt')}."
    if (status := _text(record, "status", "workflow job")) != "completed":
        return False, f"{where} is {status}."
    if (conclusion := _text(record, "conclusion", "workflow job")) != "success":
        return False, f"{where} ended {conclusion}."
    steps = record.get("steps")
    if not isinstance(steps, list) or not steps:
        raise ShippingError("workflow job has no steps")
    for item in steps:
        step = _object(item, "workflow job step")
        name = _text(step, "name", "workflow job step")
        if (ended := _text(step, "conclusion", "workflow job step")) == "skipped":
            return False, f"{where} skipped the step {name}, so it did not do the work."
        if ended != "success":
            return False, f"{where} has the step {name} that ended {ended}."
    completed = _text(record, "completed_at", "workflow job")
    if time.time() - _timestamp(completed, "workflow job") > MAX_AGE_DAYS * 86400:
        return False, f"{where} ended at {completed}, more than {MAX_AGE_DAYS} days ago."
    return True, f"{where} did its work on {head}, which has this tree."
