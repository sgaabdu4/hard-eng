"""Whether a project job already did its work on this tree, from the host's own Actions records (#1617)."""

import os
import re
import time
from dataclasses import dataclass
from pathlib import Path

from gate_config import JsonValue

EVENTS = ("pull_request", "push")
MAX_AGE_DAYS = 7
MAX_STEPS_BACK = 2
BREAKS = re.compile(r"[\x00-\x1f\x7f-\x9f\u2028\u2029]")
NOT_COVERED = (
    "no covering commit: this run is not a branch push or a release pull request "
    "of a project with a shipping policy."
)

Record = dict[str, JsonValue]
Local = tuple[str, int, str]


@dataclass
class _Step:
    """A covering commit of the walk: its head, its merged request on a base push, and whether the head is shown to contain the base before it."""

    head: str
    pull: Record | None
    contained: bool


def reuse_command(root: Path, job: str, base: str) -> int:
    reused, reason = _answer(root, job, base)
    value = "true" if reused else "false"
    print(f"reused={value}\nReason: {BREAKS.sub(' ', reason)}", flush=True)
    if output := os.environ.get("GITHUB_OUTPUT"):
        with Path(output).open("a", encoding="utf-8") as file:
            file.write(f"reused={value}\n")
    return 0


def _answer(root: Path, job: str, base: str) -> tuple[bool, str]:
    local = _local(root, job)
    if isinstance(local, str):
        return False, local
    try:
        covered = _covering(root, base)
    except (ValueError, OSError) as error:
        return False, f"no covering commit: {error}."
    if covered is None:
        return False, NOT_COVERED
    try:
        return _evidence(root, job, local, covered)
    except (ValueError, OSError) as error:
        return False, f"the lookup failed: {error}."


def _local(root: Path, job: str) -> Local | str:
    """The repository, the run now and the workflow file, each read from the environment or the checkout before any host call; else why one refuses."""
    from ci_usage import _workflow_path
    from shipping import _repo

    own = os.environ.get("GITHUB_JOB", "")
    if job != own:
        return f"--job {job} names another job; GITHUB_JOB is {own or 'not set'}."
    path = _workflow_path()
    if not path:
        return "GITHUB_WORKFLOW_REF names no workflow file."
    try:
        if refusal := _workflow_refusal(root, path, job):
            return refusal
    except (ValueError, OSError, ImportError) as error:
        return f"the workflow file cannot be read: {error}."
    current = os.environ.get("GITHUB_RUN_ID", "")
    if not (current.isascii() and current.isdigit() and int(current) > 0):
        return "GITHUB_RUN_ID is not a run id."
    try:
        repository = _repo(os.environ.get("GITHUB_REPOSITORY"), "workflow")
    except ValueError:
        return "GITHUB_REPOSITORY is not an owner/name repository."
    return repository, int(current), path


def _workflow_refusal(root: Path, path: str, job: str) -> str | None:
    """Why the checkout's workflow file lets another job's record carry the name `job`; None when only this job can."""
    import yaml

    from ci_jobs import workflow_jobs
    from shipping import ShippingError

    try:
        jobs = workflow_jobs(yaml.safe_load((root / path).read_text(encoding="utf-8")))
    except yaml.YAMLError as error:
        raise ShippingError(f"{path} is not valid YAML") from error
    if any(isinstance(spec, dict) and "uses" in spec for spec in jobs.values()):
        return f"{path} has a job that calls a reusable workflow."
    spec = jobs.get(job)
    if not isinstance(spec, dict):
        return f"{path} has no job {job}."
    if refusal := _name_refusal(jobs, job):
        return refusal
    strategy = spec.get("strategy")
    if isinstance(strategy, dict) and "matrix" in strategy:
        return f"job {job} is expanded by a matrix."
    return None


def _name_refusal(jobs: dict[object, object], job: str) -> str | None:
    """Why a job's display name could be `job` without being the asking job; each name must be a plain string."""
    for key, other in jobs.items():
        name = other.get("name", key) if isinstance(other, dict) else key
        if not isinstance(name, str):
            return f"job {key} has a name that is not a plain string."
        if "${{" in name:
            return f"job {key} has a name with an expression."
        if key == job and name != job:
            return f"job {job} has the display name {name}."
        if key != job and name == job:
            return f"job {key} also has the display name {job}."
    return None


def _covering(root: Path, base: str) -> _Step | None:
    from ci_usage import covering_revision, reuse_case
    from shipping import load_policy

    policy = load_policy(root, required=False)
    case = None if policy is None else reuse_case(root, policy["base"])
    if case is None or case[2] is not None:
        return None
    return _Step(*covering_revision(root, base, case[0], case[1], any_base=True))


def _evidence(root: Path, job: str, local: Local, step: _Step) -> tuple[bool, str]:
    """The newest allowed run on `head` decides; a record that skipped a step leads back at most two steps to the run that did the work."""
    from shipping import _run_identity, _text, newest_run

    repository, current, _workflow = local
    left_out = {current: "is this run"}
    runs, back = _runs(root, repository, step.head), 0
    while True:
        refused: list[str] = []
        kept = [
            run for run in runs if not _left_out(refused, run, local, step, left_out)
        ]
        if not kept:
            return False, (
                f"no earlier run on {step.head} counts: "
                f"{'; '.join(refused) or 'none found'}."
            )
        run = newest_run(kept)
        done, reason, skipped = _judged(root, repository, run, job, step.head)
        if done and back:
            reason = f"{reason[:-1]}, {back} step{'s' if back > 1 else ''} back."
        if done or not skipped or back == MAX_STEPS_BACK:
            return done, reason
        back += 1
        if _text(run, "event", "workflow run") == "pull_request":
            left_out[_run_identity(run, "id")] = "did not do the work"
            continue
        try:
            step = _pushed_step(root, repository, run, step.head)
        except ValueError as error:
            return False, f"step {back} back has no covering commit: {error}."
        runs = _runs(root, repository, step.head)


def _runs(root: Path, repository: str, head: str) -> list[Record]:
    from shipping import _api_items

    return _api_items(
        root,
        f"repos/{repository}/actions/runs?head_sha={head}&per_page=100",
        "workflow_runs",
        "workflow runs",
    )


def _left_out(
    refused: list[str], run: Record, local: Local, step: _Step, left_out: dict[int, str]
) -> bool:
    why = _refused_run(run, local, step, left_out)
    if why:
        refused.append(why)
    return why is not None


def _pushed_step(root: Path, repository: str, run: Record, revision: str) -> _Step:
    """The merged request head of the push that `run` tested; the push's check suite records its previous base."""
    from ci_usage import covering_revision
    from shipping import ShippingError, _json, _object, _sha, _text, gh

    suite = run.get("check_suite_id")
    if type(suite) is not int or suite <= 0:
        raise ShippingError("workflow run has no valid check_suite_id")
    reply = gh(root, "api", f"repos/{repository}/check-suites/{suite}")
    before = _object(_json(reply, "check suite"), "check suite").get("before")
    branch = _text(run, "head_branch", "workflow run")
    return _Step(
        *covering_revision(
            root,
            _sha(before, "check suite"),
            f"refs/heads/{branch}",
            "",
            True,
            revision,
        )
    )


def _refused_run(
    run: Record, local: Local, step: _Step, left_out: dict[int, str]
) -> str | None:
    """Why a run on the step's head is not evidence before its record is read; a request run tested a merge of the head with its base."""
    from shipping import _object, _repo, _run_identity, _sha, _text

    repository, _current, workflow = local
    run_id = _run_identity(run, "id")
    if run_id in left_out:
        return f"run {run_id} {left_out[run_id]}"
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
        (sha != step.head, f"is on {sha}"),
        (event not in EVENTS, f"was started by {event}"),
        (path != workflow, f"is from {path}"),
        (
            event == "pull_request" and not step.contained,
            (
                "is a request run, which tested a merge with a base that "
                f"{step.head} is not shown to contain"
            ),
        ),
    ):
        if failed:
            return f"run {run_id} {why}"
    return None


def _judged(
    root: Path, repository: str, run: Record, job: str, head: str
) -> tuple[bool, str, bool]:
    """The newest attempt of the newest allowed run decides, before any test of success."""
    from shipping import ShippingError, _api_items, _run_identity, _text

    run_id, attempt = _run_identity(run, "id"), run.get("run_attempt")
    if type(attempt) is not int or attempt < 1:
        raise ShippingError("workflow run has no valid run_attempt")
    where = f"run {run_id} attempt {attempt}"
    if (status := _text(run, "status", "workflow run")) != "completed":
        return False, f"{where} is {status}.", False
    if (conclusion := _text(run, "conclusion", "workflow run")) != "success":
        return False, f"{where} ended {conclusion}.", False
    jobs = _api_items(
        root,
        f"repos/{repository}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100",
        "jobs",
        "workflow jobs",
    )
    named = [record for record in jobs if _text(record, "name", "workflow job") == job]
    if len(named) != 1:
        return False, f"{where} has {len(named) or 'no'} jobs named {job}.", False
    return _did_the_work(named[0], f"job {job} in {where}", attempt, head)


def _did_the_work(
    record: Record, where: str, attempt: int, head: str
) -> tuple[bool, str, bool]:
    """Whether the record did the work, why, and whether only a skipped step refused it."""
    from shipping import ShippingError, _object, _text, _timestamp

    if record.get("run_attempt") != attempt:
        return (
            False,
            f"{where} is a record of attempt {record.get('run_attempt')}.",
            False,
        )
    if (status := _text(record, "status", "workflow job")) != "completed":
        return False, f"{where} is {status}.", False
    if (conclusion := _text(record, "conclusion", "workflow job")) != "success":
        return False, f"{where} ended {conclusion}.", False
    steps = record.get("steps")
    if not isinstance(steps, list) or not steps:
        raise ShippingError("workflow job has no steps")
    faults: list[str] = []
    skipped: list[str] = []
    for item in steps:
        step = _object(item, "workflow job step")
        name = _text(step, "name", "workflow job step")
        if (ended := _text(step, "conclusion", "workflow job step")) == "skipped":
            skipped.append(
                f"{where} skipped the step {name}, so it did not do the work."
            )
        elif ended != "success":
            faults.append(f"{where} has the step {name} that ended {ended}.")
    completed = _text(record, "completed_at", "workflow job")
    if time.time() - _timestamp(completed, "workflow job") > MAX_AGE_DAYS * 86400:
        faults.append(
            f"{where} ended at {completed}, more than {MAX_AGE_DAYS} days ago."
        )
    if faults or skipped:
        return False, (faults or skipped)[0], not faults
    return True, f"{where} did its work on {head}, which has this tree.", False
