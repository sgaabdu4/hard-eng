"""A project job asks whether its own job already did its work on this tree, from the host's Actions records (#1617)."""

import json
import sys
import time
from collections.abc import Callable
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path

import gate_runner
import pytest
import shipping
from ci_usage import reused_pull_request
from test_ci_reuse_delivery import _promoted_pr
from test_shipping import _fixture, _merged_push, _native

JOB = "db-tests"
WORKFLOW = ".github/workflows/ci.yml"
EARLIER = 800
RUN_NOW = 900
SAME = {"full_name": "acme/widget"}
NOT_COVERED = (
    "Reason: no covering commit: this run is not a branch push or a release pull request "
    "of a project with a shipping policy."
)
STEPS = [
    {"name": "Set up job", "status": "completed", "conclusion": "success"},
    {"name": "Run the database tests", "status": "completed", "conclusion": "success"},
]
JOBS: dict[str, object] = {
    JOB: {"runs-on": "ubuntu-latest", "steps": [{"run": "true"}]},
    "lint": {"runs-on": "ubuntu-latest", "steps": [{"run": "true"}]},
}


NOW = datetime(2026, 12, 20, 12, 0, tzinfo=UTC).timestamp()


def _ended(hours_ago: float) -> str:
    moment = datetime.fromtimestamp(NOW - hours_ago * 3600, UTC)
    return moment.strftime("%Y-%m-%dT%H:%M:%SZ")


def _run(head: str, **changes: object) -> dict[str, object]:
    run: dict[str, object] = {
        "id": EARLIER,
        "event": "push",
        "path": WORKFLOW,
        "head_sha": head,
        "run_attempt": 1,
        "status": "completed",
        "conclusion": "success",
        "repository": SAME,
        "head_repository": SAME,
    }
    return run | changes


def _job(**changes: object) -> dict[str, object]:
    job: dict[str, object] = {
        "name": JOB,
        "run_id": EARLIER,
        "run_attempt": 1,
        "status": "completed",
        "conclusion": "success",
        "completed_at": _ended(1),
        "steps": STEPS,
    }
    return job | changes


@dataclass
class Asked:
    root: Path
    base: str
    head: str
    responses: dict[str, object]
    calls: list[str]

    def runs(self, *runs: dict[str, object]) -> None:
        self.responses[f"actions/runs?head_sha={self.head}&per_page=100"] = [
            {"total_count": len(runs), "workflow_runs": list(runs)}
        ]

    def jobs(
        self, *jobs: dict[str, object], run: int = EARLIER, attempt: int = 1
    ) -> None:
        endpoint = f"actions/runs/{run}/attempts/{attempt}/jobs?per_page=100"
        self.responses[endpoint] = [{"total_count": len(jobs), "jobs": list(jobs)}]

    def workflow(self, jobs: dict[str, object]) -> None:
        (self.root / WORKFLOW).write_text(json.dumps({"on": ["push"], "jobs": jobs}))


def _host(
    monkeypatch: pytest.MonkeyPatch,
    root: Path,
    base: str,
    head: str,
    responses: dict[str, object],
) -> Asked:
    asked = Asked(root, base, head, responses, [])

    def github(_root: Path, *args: str) -> str:
        endpoint = args[-1].removeprefix("repos/acme/widget/")
        asked.calls.append(endpoint)
        if endpoint not in responses:
            raise shipping.ShippingError("gh query failed: Not Found (HTTP 404)")
        return json.dumps(responses[endpoint])

    monkeypatch.setattr(shipping, "gh", github)
    monkeypatch.setattr(time, "time", lambda: NOW)
    for name, value in {
        "GITHUB_JOB": JOB,
        "GITHUB_RUN_ID": str(RUN_NOW),
        "GITHUB_WORKFLOW_REF": f"acme/widget/{WORKFLOW}@refs/pull/7/merge",
    }.items():
        monkeypatch.setenv(name, value)
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    (root / WORKFLOW).parent.mkdir(parents=True, exist_ok=True)
    with (root / ".git/info/exclude").open("a") as exclude:
        exclude.write(f"/{WORKFLOW}\n")
    asked.workflow(JOBS)
    asked.runs(_run(head))
    asked.jobs(_job())
    return asked


def _release(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Asked:
    root = _fixture(tmp_path).root
    head = _native(root, "rev-parse", "HEAD")
    _native(
        root, "commit", "-q", "--allow-empty", "-m", "Merge the PR into the release"
    )
    event = tmp_path / "event.json"
    pull = {
        "head": {"ref": "main", "sha": head, "repo": SAME},
        "base": {"ref": "release", "repo": SAME},
    }
    event.write_text(json.dumps({"pull_request": pull}))
    for name, value in {
        "GITHUB_ACTIONS": "true",
        "GITHUB_EVENT_NAME": "pull_request",
        "GITHUB_EVENT_PATH": str(event),
        "GITHUB_REF": "refs/pull/7/merge",
        "GITHUB_REPOSITORY": "acme/widget",
    }.items():
        monkeypatch.setenv(name, value)
    return _host(monkeypatch, root, _native(root, "rev-parse", "main"), head, {})


def _reuse(
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    asked: Asked,
    job: str = JOB,
) -> tuple[object, list[str]]:
    monkeypatch.setattr(gate_runner, "ROOT", asked.root)
    argv = ["hard-eng.py", "reuse", "--job", job, "--base", asked.base]
    monkeypatch.setattr(sys, "argv", argv)
    capsys.readouterr()
    try:
        code: object = gate_runner.main()
    except SystemExit as stop:
        code = stop.code
    return code, capsys.readouterr().out.splitlines()


def test_a_job_that_did_its_work_on_this_tree_is_reused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _release(tmp_path, monkeypatch)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {asked.head}, "
            "which has this tree."
        ),
    ]
    assert code == 0
    assert asked.calls == [
        f"actions/runs?head_sha={asked.head}&per_page=100",
        f"actions/runs/{EARLIER}/attempts/1/jobs?per_page=100",
    ]


def test_a_passing_rerun_counts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _release(tmp_path, monkeypatch)
    asked.runs(_run(asked.head, run_attempt=2))
    asked.jobs(_job(run_attempt=2), attempt=2)
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[0] == "reused=true"
    assert lines[1].startswith(
        f"Reason: job {JOB} in run {EARLIER} attempt 2 did its work"
    )


def test_a_base_push_needs_a_head_that_contains_the_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    push = _merged_push(tmp_path, monkeypatch)
    asked = _host(monkeypatch, push.root, push.base, push.head, push.responses)
    asked.runs(_run(push.head, event="pull_request"))
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[0] == "reused=true"
    assert code == 0
    assert [call.partition("?")[0].rsplit("/", 2)[-2:] for call in asked.calls] == [
        [_native(push.root, "rev-parse", "HEAD"), "pulls"],
        ["compare", f"{push.base}...{push.head}"],
        ["commits", push.head],
        ["actions", "runs"],
        ["1", "jobs"],
    ]
    same_tree = {"commit": {"tree": {"sha": "a" * 40}}}
    push.responses[f"compare/{push.base}...{push.head}"] = {
        "status": "diverged",
        "base_commit": same_tree,
        "merge_base_commit": same_tree,
    }
    asked.calls.clear()
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [
        "reused=false",
        "Reason: no covering commit: PR head does not contain the previous base.",
    ]
    assert len(asked.calls) == 2
    assert reused_pull_request(push.root, push.base) == push.head
    push.pulls[0]["merged_at"] = None
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == "Reason: no covering commit: push merges no single PR."


def _another_tree(asked: Asked) -> None:
    (asked.root / "source.txt").write_text("changed after the pass\n")
    _native(asked.root, "commit", "-qam", "Change the merged tree")


def _failed_after_a_pass(asked: Asked) -> None:
    asked.runs(_run(asked.head, run_attempt=2, conclusion="failure"))
    asked.jobs(_job(run_attempt=2, conclusion="failure"), attempt=2)


def _newer_failed_run(asked: Asked) -> None:
    asked.runs(_run(asked.head), _run(asked.head, id=EARLIER + 1, conclusion="failure"))


def _event(name: str) -> Callable[[Asked], None]:
    return lambda asked: asked.runs(_run(asked.head, event=name))


def _changed_run(**changes: object) -> Callable[[Asked], None]:
    return lambda asked: asked.runs(_run(asked.head, **changes))


def _changed_job(**changes: object) -> Callable[[Asked], None]:
    return lambda asked: asked.jobs(_job(**changes))


def _another_attempt_record(asked: Asked) -> None:
    asked.runs(_run(asked.head, run_attempt=2))
    asked.jobs(_job(), attempt=2)


def _missing_field(asked: Asked) -> None:
    run = _run(asked.head)
    del run["path"]
    asked.runs(run)


def _skipped_step(asked: Asked) -> None:
    covered = [STEPS[0], STEPS[1] | {"conclusion": "skipped"}]
    asked.jobs(_job(steps=covered))


ATTEMPT = f"job {JOB} in run {EARLIER} attempt"
EARLIER_RUN = f"run {EARLIER} attempt 1"
COUNTS = "Reason: no earlier run on {head} counts: run 800"
CASES: dict[str, tuple[Callable[[Asked], None], str, int]] = {
    "another-tree": (
        _another_tree,
        "Reason: no covering commit: the covering PR tested a different tree.",
        0,
    ),
    "failed-after-a-pass": (
        _failed_after_a_pass,
        f"Reason: run {EARLIER} attempt 2 ended failure.",
        1,
    ),
    "newer-failed-run": (
        _newer_failed_run,
        f"Reason: run {EARLIER + 1} attempt 1 ended failure.",
        1,
    ),
    "newer-cancelled-run": (
        lambda asked: asked.runs(
            _run(asked.head), _run(asked.head, id=EARLIER + 1, conclusion="cancelled")
        ),
        f"Reason: run {EARLIER + 1} attempt 1 ended cancelled.",
        1,
    ),
    "newer-unfinished-run": (
        lambda asked: asked.runs(
            _run(asked.head),
            _run(asked.head, id=EARLIER + 1, status="queued", conclusion=None),
        ),
        f"Reason: run {EARLIER + 1} attempt 1 is queued.",
        1,
    ),
    "a-request-run-on-a-release-head": (
        _event("pull_request"),
        f"{COUNTS} was started by pull_request.",
        1,
    ),
    "cancelled-run": (
        _changed_run(conclusion="cancelled"),
        f"Reason: {EARLIER_RUN} ended cancelled.",
        1,
    ),
    "still-running": (
        _changed_run(status="in_progress", conclusion=None),
        f"Reason: {EARLIER_RUN} is in_progress.",
        1,
    ),
    "unknown-run-conclusion": (
        _changed_run(conclusion="neutral"),
        f"Reason: {EARLIER_RUN} ended neutral.",
        1,
    ),
    "skipped-job": (
        _changed_job(conclusion="skipped"),
        f"Reason: {ATTEMPT} 1 ended skipped.",
        2,
    ),
    "job-still-running": (
        _changed_job(status="in_progress", conclusion=None),
        f"Reason: {ATTEMPT} 1 is in_progress.",
        2,
    ),
    "timed-out": (
        _changed_job(conclusion="timed_out"),
        f"Reason: {ATTEMPT} 1 ended timed_out.",
        2,
    ),
    "unknown-job-conclusion": (
        _changed_job(conclusion="stale"),
        f"Reason: {ATTEMPT} 1 ended stale.",
        2,
    ),
    "skipped-step-and-no-step-back": (
        _skipped_step,
        "Reason: step 1 back has no covering commit: workflow run has no valid check_suite_id.",
        2,
    ),
    "failed-step": (
        _changed_job(steps=[STEPS[0], STEPS[1] | {"conclusion": "failure"}]),
        f"Reason: {ATTEMPT} 1 has the step Run the database tests that ended failure.",
        2,
    ),
    "another-workflow": (
        _changed_run(path=".github/workflows/other.yml"),
        f"{COUNTS} is from .github/workflows/other.yml.",
        1,
    ),
    "pull-request-target": (
        _event("pull_request_target"),
        f"{COUNTS} was started by pull_request_target.",
        1,
    ),
    "workflow-dispatch": (
        _event("workflow_dispatch"),
        f"{COUNTS} was started by workflow_dispatch.",
        1,
    ),
    "workflow-run": (
        _event("workflow_run"),
        f"{COUNTS} was started by workflow_run.",
        1,
    ),
    "schedule": (_event("schedule"), f"{COUNTS} was started by schedule.", 1),
    "fork-head": (
        _changed_run(head_repository={"full_name": "someone/widget"}),
        f"{COUNTS} has its head in someone/widget.",
        1,
    ),
    "missing-head-repository": (
        _changed_run(head_repository=None),
        f"{COUNTS} has no head repository.",
        1,
    ),
    "another-repository": (
        _changed_run(repository={"full_name": "acme/gadget"}),
        f"{COUNTS} is in acme/gadget.",
        1,
    ),
    "another-commit": (
        _changed_run(head_sha="b" * 40),
        f"{COUNTS} is on {'b' * 40}.",
        1,
    ),
    "older-than-7-days": (
        _changed_job(completed_at="2026-01-02T03:04:05Z"),
        f"Reason: {ATTEMPT} 1 ended at 2026-01-02T03:04:05Z, more than 7 days ago.",
        2,
    ),
    "the-run-now-in-another-attempt": (
        _changed_run(id=RUN_NOW, run_attempt=2, event="pull_request"),
        "Reason: no earlier run on {head} counts: run 900 is this run.",
        1,
    ),
    "no-run": (
        lambda asked: asked.runs(),
        "Reason: no earlier run on {head} counts: none found.",
        1,
    ),
    "no-job-of-the-name": (
        _changed_job(name="lint"),
        f"Reason: {EARLIER_RUN} has no jobs named {JOB}.",
        2,
    ),
    "two-jobs-of-the-name": (
        lambda asked: asked.jobs(_job(), _job()),
        f"Reason: {EARLIER_RUN} has 2 jobs named {JOB}.",
        2,
    ),
    "record-of-another-attempt": (
        _another_attempt_record,
        f"Reason: {ATTEMPT} 2 is a record of attempt 1.",
        2,
    ),
    "missing-field": (
        _missing_field,
        "Reason: the lookup failed: workflow run has no valid path.",
        1,
    ),
    "host-call-error": (
        lambda asked: asked.responses.clear(),
        "Reason: the lookup failed: gh query failed: Not Found (HTTP 404).",
        1,
    ),
    "no-run-id": (
        lambda asked: asked.responses.update(unset="GITHUB_RUN_ID"),
        "Reason: the lookup failed: GITHUB_RUN_ID is not set.",
        0,
    ),
    "not-a-push-or-pull-request": (
        lambda asked: asked.responses.update(event_name="workflow_dispatch"),
        NOT_COVERED,
        0,
    ),
    "task-pull-request": (
        lambda asked: asked.responses.update(head_ref="feature/shipping"),
        NOT_COVERED,
        0,
    ),
}


@pytest.mark.parametrize("case", CASES)
def test_each_refusal_gives_its_own_reason(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    change, reason, calls = CASES[case]
    asked = _release(tmp_path, monkeypatch)
    change(asked)
    if isinstance(unset := asked.responses.pop("unset", None), str):
        monkeypatch.delenv(unset)
    if isinstance(event := asked.responses.pop("event_name", None), str):
        monkeypatch.setenv("GITHUB_EVENT_NAME", event)
    if isinstance(ref := asked.responses.pop("head_ref", None), str):
        event_file = tmp_path / "event.json"
        event_text = json.loads(event_file.read_text())
        event_text["pull_request"]["head"]["ref"] = ref
        event_file.write_text(json.dumps(event_text))
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason.replace("{head}", asked.head)]
    assert code == 0
    assert len(asked.calls) == calls


WORKFLOW_CASES: dict[str, tuple[dict[str, object], str]] = {
    "a-display-name": (
        {JOB: {"name": "Database tests", "runs-on": "ubuntu-latest"}},
        f"Reason: job {JOB} has the display name Database tests.",
    ),
    "a-matrix": (
        {JOB: {"strategy": {"matrix": {"shard": [1, 2]}}, "runs-on": "ubuntu-latest"}},
        f"Reason: job {JOB} is expanded by a matrix.",
    ),
    "a-reusable-workflow": (
        {
            JOB: {"runs-on": "ubuntu-latest"},
            "shared": {"uses": "./.github/workflows/shared.yml"},
        },
        f"Reason: {WORKFLOW} has a job that calls a reusable workflow.",
    ),
    "another-job-with-the-name": (
        {
            JOB: {"runs-on": "ubuntu-latest"},
            "lint": {"name": JOB, "runs-on": "ubuntu-latest"},
        },
        f"Reason: job lint also has the display name {JOB}.",
    ),
    "no-job-of-the-key": (
        {"lint": {"runs-on": "ubuntu-latest"}},
        f"Reason: {WORKFLOW} has no job {JOB}.",
    ),
}


@pytest.mark.parametrize("case", WORKFLOW_CASES)
def test_a_job_may_ask_only_for_itself(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    jobs, reason = WORKFLOW_CASES[case]
    asked = _release(tmp_path, monkeypatch)
    asked.workflow(jobs)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert asked.calls == []


def test_a_name_that_is_not_the_asking_job_is_refused_with_no_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _release(tmp_path, monkeypatch)
    code, lines = _reuse(monkeypatch, capsys, asked, job="lint")
    assert lines == [
        "reused=false",
        f"Reason: --job lint names another job; GITHUB_JOB is {JOB}.",
    ]
    assert code == 0
    monkeypatch.delenv("GITHUB_JOB")
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == f"Reason: --job {JOB} names another job; GITHUB_JOB is not set."
    monkeypatch.setenv("GITHUB_JOB", JOB)
    monkeypatch.delenv("GITHUB_WORKFLOW_REF")
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == "Reason: GITHUB_WORKFLOW_REF names no workflow file."
    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF", f"acme/widget/{WORKFLOW}@refs/pull/7/merge"
    )
    (asked.root / WORKFLOW).write_text("jobs: [")
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert (
        lines[1]
        == f"Reason: the workflow file cannot be read: {WORKFLOW} is not valid YAML."
    )
    asked.workflow(JOBS)
    monkeypatch.setitem(sys.modules, "yaml", None)
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == (
        "Reason: the workflow file cannot be read: import of yaml halted; None in sys.modules."
    )
    assert asked.calls == []


def test_a_commit_that_moves_only_plan_lines_is_not_covered(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    pr = _promoted_pr(tmp_path, monkeypatch)
    pr.event_path.write_text(json.dumps(pr.event))
    asked = _host(monkeypatch, pr.root, pr.base, pr.before, {})
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", NOT_COVERED]
    assert code == 0
    assert asked.calls == []


def test_the_step_output_holds_the_value(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _release(tmp_path, monkeypatch)
    output = tmp_path / "output.txt"
    output.write_text("earlier=1\n")
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    _reuse(monkeypatch, capsys, asked)
    assert output.read_text() == "earlier=1\nreused=true\n"


def test_a_lookup_fault_ends_with_exit_0(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _release(tmp_path, monkeypatch)
    asked.responses.clear()
    output = tmp_path / "output.txt"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert code == 0
    assert lines[0] == "reused=false"
    assert output.read_text() == "reused=false\n"


SUITE = 51
BEFORE = "d" * 40
DEEP = "c" * 40
COVERED = [STEPS[0], STEPS[1] | {"conclusion": "skipped"}]


def _covered_push_run(asked: Asked, revision: str, tree: str) -> None:
    covered = _run(
        revision, id=EARLIER + 1, check_suite_id=SUITE, head_branch="develop"
    )
    asked.responses[f"actions/runs/{EARLIER + 1}/attempts/1/jobs?per_page=100"] = [
        {"total_count": 1, "jobs": [_job(run_id=EARLIER + 1, steps=COVERED)]}
    ]
    asked.responses[f"check-suites/{SUITE}"] = {"before": BEFORE, "after": revision}
    asked.responses[f"commits/{revision}/pulls"] = [
        {
            "number": 6,
            "merged_at": "2026-12-01T10:00:00Z",
            "base": {"ref": "develop"},
            "head": {"sha": DEEP},
        }
    ]
    asked.responses[f"compare/{BEFORE}...{DEEP}"] = {"status": "ahead"}
    asked.responses[f"git/commits/{DEEP}"] = {"tree": {"sha": tree}}
    asked.responses[f"actions/runs?head_sha={DEEP}&per_page=100"] = [
        {"total_count": 1, "workflow_runs": [_run(DEEP, event="pull_request")]}
    ]
    runs = asked.responses[f"actions/runs?head_sha={revision}&per_page=100"]
    assert isinstance(runs, list)
    runs[0]["workflow_runs"].append(covered)


def test_the_walk_back_finds_the_run_that_did_the_work_one_step_back(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _release(tmp_path, monkeypatch)
    asked.runs()
    _covered_push_run(
        asked, asked.head, _native(asked.root, "rev-parse", "HEAD^{tree}")
    )
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {DEEP}, "
            "which has this tree, 1 step back."
        ),
    ]
    assert code == 0
    assert len(asked.calls) == 8


WALKS: dict[str, tuple[Callable[[Asked], None], str, str, int]] = {
    "a-real-run-two-steps-back": (
        lambda asked: None,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {DEEP}, "
            "which has this tree, 2 steps back."
        ),
        12,
    ),
    "a-covered-job-at-each-depth": (
        lambda asked: asked.jobs(_job(steps=COVERED)),
        "reused=false",
        f"Reason: {ATTEMPT} 1 skipped the step Run the database tests, so it did not do the work.",
        12,
    ),
    "another-tree-two-steps-back": (
        lambda asked: asked.responses.update(
            {f"git/commits/{DEEP}": {"tree": {"sha": "f" * 40}}}
        ),
        "reused=false",
        "Reason: step 2 back has no covering commit: the covering PR tested a different tree.",
        10,
    ),
    "a-record-older-than-7-days-two-steps-back": (
        lambda asked: asked.jobs(_job(completed_at="2026-01-02T03:04:05Z")),
        "reused=false",
        f"Reason: {ATTEMPT} 1 ended at 2026-01-02T03:04:05Z, more than 7 days ago.",
        12,
    ),
    "only-a-covered-request-run": (
        lambda asked: asked.runs(
            _run(asked.head, id=EARLIER + 2, event="pull_request")
        ),
        "reused=false",
        "Reason: no earlier run on {head} counts: run 802 did not do the work.",
        5,
    ),
    "a-failed-job-ends-the-walk": (
        lambda asked: asked.responses.update(
            {
                f"actions/runs/{EARLIER + 2}/attempts/1/jobs?per_page=100": [
                    {
                        "total_count": 1,
                        "jobs": [_job(run_id=EARLIER + 2, conclusion="failure")],
                    }
                ]
            }
        ),
        "reused=false",
        f"Reason: job {JOB} in run {EARLIER + 2} attempt 1 ended failure.",
        5,
    ),
}


@pytest.mark.parametrize("case", WALKS)
def test_the_walk_back_finds_the_run_that_did_the_work(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    change, reused, reason, calls = WALKS[case]
    push = _merged_push(tmp_path, monkeypatch)
    asked = _host(monkeypatch, push.root, push.base, push.head, push.responses)
    request = _run(push.head, id=EARLIER + 2, event="pull_request")
    asked.runs(request)
    asked.responses[f"actions/runs/{EARLIER + 2}/attempts/1/jobs?per_page=100"] = [
        {"total_count": 1, "jobs": [_job(run_id=EARLIER + 2, steps=COVERED)]}
    ]
    _covered_push_run(asked, push.head, _native(push.root, "rev-parse", "HEAD^{tree}"))
    change(asked)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [reused, reason.replace("{head}", push.head)]
    assert code == 0
    assert len(asked.calls) == calls
