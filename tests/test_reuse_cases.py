"""The repair rules of `reuse`: closed name forms, local checks first, the whole record, two output lines, and which run tested which tree (#1617)."""

import sys
from collections.abc import Callable
from pathlib import Path

import pytest
import shipping
from test_reuse_evidence import (
    BRANCH,
    COVERED,
    EARLIER,
    JOB,
    JOBS,
    NOT_COVERED,
    STEPS,
    WORKFLOW,
    Asked,
    _covered_push_run,
    _host,
    _job,
    _merged_request,
    _release,
    _reuse,
    _run,
)
from test_shipping import _merged_push, _native

PLAIN = {"runs-on": "ubuntu-latest"}
NAMES: dict[str, tuple[dict[str, object], str]] = {
    "asking-name-not-a-string": (
        {JOB: PLAIN | {"name": 5}},
        f"Reason: job {JOB} has a name that is not a plain string.",
    ),
    "asking-name-with-an-expression": (
        {JOB: PLAIN | {"name": "${{ 'db-tests' }}"}},
        f"Reason: job {JOB} has a name with an expression.",
    ),
    "asking-name-differs": (
        {JOB: PLAIN | {"name": "Database tests"}},
        f"Reason: job {JOB} has the display name Database tests.",
    ),
    "asking-job-with-a-matrix": (
        {JOB: PLAIN | {"strategy": {"matrix": {"shard": [1, 2]}}}},
        f"Reason: job {JOB} is expanded by a matrix.",
    ),
    "other-name-with-an-expression": (
        {JOB: PLAIN, "build": PLAIN | {"name": "${{ matrix.target }}"}},
        "Reason: job build has a name with an expression.",
    ),
    "other-name-not-a-string": (
        {JOB: PLAIN, "build": PLAIN | {"name": ["db", "tests"]}},
        "Reason: job build has a name that is not a plain string.",
    ),
    "other-name-equal": (
        {JOB: PLAIN, "build": PLAIN | {"name": JOB}},
        f"Reason: job build also has the display name {JOB}.",
    ),
    "no-job-of-the-key": (
        {"lint": PLAIN},
        f"Reason: {WORKFLOW} has no job {JOB}.",
    ),
    "a-reusable-workflow": (
        {JOB: PLAIN, "shared": {"uses": "./.github/workflows/shared.yml"}},
        f"Reason: {WORKFLOW} has a job that calls a reusable workflow.",
    ),
}


@pytest.mark.parametrize("case", NAMES)
def test_a_job_name_outside_the_closed_forms_is_refused_with_no_call(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    jobs, reason = NAMES[case]
    asked = _release(tmp_path, monkeypatch)
    asked.workflow(jobs)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert asked.calls == []
    asked.workflow(JOBS | {JOB: PLAIN | {"name": JOB}})
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[0] == "reused=true"


def _push(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Asked:
    push = _merged_push(tmp_path, monkeypatch)
    asked = _host(monkeypatch, push.root, push.base, push.head, push.responses)
    _merged_request(asked, push.pulls[0], 7, BRANCH, push.head)
    return asked


def _env(name: str, value: str | None) -> Callable[[Asked, pytest.MonkeyPatch], None]:
    def change(_asked: Asked, monkeypatch: pytest.MonkeyPatch) -> None:
        if value is None:
            monkeypatch.delenv(name)
        else:
            monkeypatch.setenv(name, value)

    return change


def _bad_yaml(asked: Asked, _monkeypatch: pytest.MonkeyPatch) -> None:
    (asked.root / WORKFLOW).write_text("jobs: [")


def _no_yaml(_asked: Asked, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)


def _uncommitted(asked: Asked, _monkeypatch: pytest.MonkeyPatch) -> None:
    (asked.root / "source.txt").write_text("not committed\n")


def _bad_base(asked: Asked, _monkeypatch: pytest.MonkeyPatch) -> None:
    asked.base = "not-a-commit"


LOCAL: dict[str, tuple[Callable[[Asked, pytest.MonkeyPatch], None], str]] = {
    "another-job": (
        _env("GITHUB_JOB", "lint"),
        f"Reason: --job {JOB} names another job; GITHUB_JOB is lint.",
    ),
    "no-job": (
        _env("GITHUB_JOB", None),
        f"Reason: --job {JOB} names another job; GITHUB_JOB is not set.",
    ),
    "no-workflow-ref": (
        _env("GITHUB_WORKFLOW_REF", None),
        "Reason: GITHUB_WORKFLOW_REF names no workflow file.",
    ),
    "bad-yaml": (
        _bad_yaml,
        f"Reason: the workflow file cannot be read: {WORKFLOW} is not valid YAML.",
    ),
    "no-yaml-module": (
        _no_yaml,
        (
            "Reason: the workflow file cannot be read: "
            "import of yaml halted; None in sys.modules."
        ),
    ),
    "no-run-id": (
        _env("GITHUB_RUN_ID", None),
        "Reason: GITHUB_RUN_ID is not a run id.",
    ),
    "bad-run-id": (
        _env("GITHUB_RUN_ID", "12a"),
        "Reason: GITHUB_RUN_ID is not a run id.",
    ),
    "no-repository": (
        _env("GITHUB_REPOSITORY", None),
        "Reason: GITHUB_REPOSITORY is not an owner/name repository.",
    ),
    "bad-repository": (
        _env("GITHUB_REPOSITORY", "acme"),
        "Reason: GITHUB_REPOSITORY is not an owner/name repository.",
    ),
    "uncommitted-changes": (
        _uncommitted,
        "Reason: no covering commit: the checkout has uncommitted changes.",
    ),
    "another-event": (_env("GITHUB_EVENT_NAME", "workflow_dispatch"), NOT_COVERED),
}


@pytest.mark.parametrize("start", [_release, _push], ids=["release", "push"])
@pytest.mark.parametrize("case", LOCAL)
def test_each_local_refusal_comes_before_any_host_call(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
    start: Callable[[Path, pytest.MonkeyPatch], Asked],
) -> None:
    change, reason = LOCAL[case]
    asked = start(tmp_path, monkeypatch)
    change(asked, monkeypatch)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert asked.calls == []


def test_a_bad_base_on_a_push_is_refused_with_no_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    asked = _push(tmp_path, monkeypatch)
    _bad_base(asked, monkeypatch)
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [
        "reused=false",
        "Reason: no covering commit: push base has invalid commit SHA.",
    ]
    assert asked.calls == []


OLD = "2026-01-02T03:04:05Z"
FAILED = [STEPS[0] | {"conclusion": "skipped"}, STEPS[1] | {"conclusion": "failure"}]


def _expired_middle(asked: Asked) -> None:
    asked.runs()
    _covered_push_run(
        asked, asked.head, _native(asked.root, "rev-parse", "HEAD^{tree}")
    )
    asked.jobs(
        _job(run_id=EARLIER + 1, steps=COVERED, completed_at=OLD), run=EARLIER + 1
    )


WHOLE: dict[str, tuple[Callable[[Asked], None], str, int]] = {
    "a-skipped-and-a-failed-step": (
        lambda asked: asked.jobs(_job(steps=FAILED)),
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 has the step "
            f"{STEPS[1]['name']} that ended failure."
        ),
        2,
    ),
    "a-skipped-step-and-an-old-record": (
        lambda asked: asked.jobs(_job(steps=COVERED, completed_at=OLD)),
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 ended at {OLD}, "
            "more than 7 days ago."
        ),
        2,
    ),
    "an-expired-middle-record-with-evidence-behind": (
        _expired_middle,
        (
            f"Reason: job {JOB} in run {EARLIER + 1} attempt 1 ended at {OLD}, "
            "more than 7 days ago."
        ),
        2,
    ),
}


@pytest.mark.parametrize("case", WHOLE)
def test_a_record_is_judged_whole_before_any_walk(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    change, reason, calls = WHOLE[case]
    asked = _release(tmp_path, monkeypatch)
    change(asked)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == ["reused=false", reason]
    assert code == 0
    assert len(asked.calls) == calls


BREAKS = {"carriage-return": "\r", "next-line": "\x85", "line-separator": "\u2028"}


@pytest.mark.parametrize("mark", BREAKS.values(), ids=BREAKS)
def test_the_output_is_two_lines_always(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mark: str,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    output = tmp_path / "output.txt"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    _code, lines = _reuse(monkeypatch, capsys, asked, job=f"db{mark}tests")
    assert (
        lines[1] == "Reason: --job db tests names another job; GITHUB_JOB is db-tests."
    )
    (asked.root / WORKFLOW).write_text(
        f"jobs:\n  {JOB}:\n    name: |\n      {JOB}\n    runs-on: ubuntu-latest\n"
    )
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == f"Reason: job {JOB} has the display name {JOB} ."
    asked.workflow(JOBS)

    def broken(_root: Path, *_args: str) -> str:
        asked.calls.append("broken")
        raise shipping.ShippingError("gh query failed:\nsecond line")

    monkeypatch.setattr(shipping, "gh", broken)
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines[1] == "Reason: the lookup failed: gh query failed: second line."
    assert output.read_text() == "reused=false\n" * 3


@pytest.mark.parametrize("value", [True, 0, "800"], ids=["a-bool", "zero", "a-string"])
def test_a_run_with_a_bad_id_gives_the_shared_reason(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    value: object,
) -> None:
    asked = _release(tmp_path, monkeypatch)
    asked.runs(_run(asked.head, id=value))
    _code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [
        "reused=false",
        "Reason: the lookup failed: required check has no valid run identity.",
    ]
    assert len(asked.calls) == 1


NOT_CONTAINED = {"commit": {"tree": {"sha": "a" * 40}}}


def _release_merge_push(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Asked:
    """A push whose merged head has the checkout's tree but not the previous base, as after a merge-commit release."""
    asked = _push(tmp_path, monkeypatch)
    asked.responses[f"compare/{asked.base}...{asked.head}"] = {
        "status": "diverged",
        "base_commit": NOT_CONTAINED,
        "merge_base_commit": {"commit": {"tree": {"sha": "b" * 40}}},
    }
    return asked


def _only_a_request_run(asked: Asked) -> None:
    asked.runs(_run(asked.head, event="pull_request"))


def _another_tree(asked: Asked) -> None:
    asked.responses[f"git/commits/{asked.head}"] = {"tree": {"sha": "f" * 40}}


def _a_covered_push_run(asked: Asked) -> None:
    asked.runs()
    _covered_push_run(
        asked, asked.head, _native(asked.root, "rev-parse", "HEAD^{tree}")
    )


TESTED: dict[str, tuple[Callable[[Asked], None], str, str, int]] = {
    "a-push-run-on-the-head": (
        lambda asked: None,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {{head}}, "
            "which has this tree."
        ),
        5,
    ),
    "only-a-request-run": (
        _only_a_request_run,
        "reused=false",
        (
            f"Reason: no earlier run on {{head}} counts: run {EARLIER} is a request run, "
            "which tested a merge with a base that {head} is not shown to contain."
        ),
        4,
    ),
    "another-tree": (
        _another_tree,
        "reused=false",
        "Reason: no covering commit: the covering PR tested a different tree.",
        3,
    ),
    "a-covered-push-run-walks-back": (
        _a_covered_push_run,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {'c' * 40}, "
            "which has this tree, 1 step back."
        ),
        13,
    ),
}


@pytest.mark.parametrize("case", TESTED)
def test_a_push_run_tested_the_head_tree_and_a_request_run_a_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    _judge(
        monkeypatch, capsys, _release_merge_push(tmp_path, monkeypatch), TESTED[case]
    )


def _judge(
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    asked: Asked,
    row: tuple[Callable[[Asked], None], str, str, int],
) -> None:
    change, reused, reason, calls = row
    change(asked)
    code, lines = _reuse(monkeypatch, capsys, asked)
    assert lines == [reused, reason.replace("{head}", asked.head)]
    assert code == 0
    assert len(asked.calls) == calls


LISTED = f"pulls?state=all&head=acme:{BRANCH}&per_page=100"
EVENTS = "issues/7/events?per_page=100"


def _listed(*numbers: int) -> Callable[[Asked], None]:
    def change(asked: Asked) -> None:
        asked.responses[LISTED] = [
            {"number": number, "head": {"sha": asked.head, "ref": BRANCH}}
            for number in numbers
        ]

    return change


def _events(*names: str) -> Callable[[Asked], None]:
    def change(asked: Asked) -> None:
        asked.responses[EVENTS] = [{"event": name} for name in names]

    return change


def _pull_head(head: dict[str, object]) -> Callable[[Asked], None]:
    def change(asked: Asked) -> None:
        pulls = asked.responses[
            f"commits/{_native(asked.root, 'rev-parse', 'HEAD')}/pulls"
        ]
        assert isinstance(pulls, list)
        pulls[0]["head"] = {"sha": asked.head} | head

    return change


def _push_run_behind(asked: Asked) -> None:
    _events("base_ref_changed")(asked)
    asked.runs(_run(asked.head, id=EARLIER + 3, event="pull_request"), _run(asked.head))


REQUEST = f"Reason: no earlier run on {{head}} counts: run {EARLIER} is a request run"
OWNED: dict[str, tuple[Callable[[Asked], None], str, str, int]] = {
    "the-merged-request": (
        lambda asked: None,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {{head}}, "
            "which has this tree."
        ),
        7,
    ),
    "no-head-branch": (
        _pull_head({"repo": {"full_name": "acme/widget"}}),
        "reused=false",
        f"{REQUEST}, and the merged request has no head branch in acme/widget.",
        4,
    ),
    "a-head-in-a-fork": (
        _pull_head({"ref": BRANCH, "repo": {"full_name": "someone/widget"}}),
        "reused=false",
        f"{REQUEST}, and the merged request has no head branch in acme/widget.",
        4,
    ),
    "no-request-with-the-head": (
        _listed(),
        "reused=false",
        f"{REQUEST}, and 0 requests from {BRANCH} have the head {{head}}.",
        5,
    ),
    "two-requests-with-the-head": (
        _listed(7, 9),
        "reused=false",
        f"{REQUEST}, and 2 requests from {BRANCH} have the head {{head}}.",
        5,
    ),
    "another-request-with-the-head": (
        _listed(9),
        "reused=false",
        f"{REQUEST}, and the request from {BRANCH} with the head {{head}} is #9, not #7.",
        5,
    ),
    "a-full-request-page": (
        _listed(*range(100)),
        "reused=false",
        f"{REQUEST}, and the list of requests from {BRANCH} fills a page.",
        5,
    ),
    "another-head-branch": (
        lambda asked: asked.runs(
            _run(asked.head, event="pull_request", head_branch="feature/other")
        ),
        "reused=false",
        f"{REQUEST} from feature/other, not {BRANCH}.",
        6,
    ),
    "a-base-change": (
        _events("merged", "base_ref_changed"),
        "reused=false",
        f"{REQUEST}, and request #7 changed its base.",
        6,
    ),
    "an-automatic-base-change": (
        _events("automatic_base_change_succeeded"),
        "reused=false",
        f"{REQUEST}, and request #7 changed its base.",
        6,
    ),
    "a-full-event-page": (
        _events(*["labeled"] * 100),
        "reused=false",
        f"{REQUEST}, and the events of request #7 fill a page.",
        6,
    ),
    "a-push-run-still-counts": (
        _push_run_behind,
        "reused=true",
        (
            f"Reason: job {JOB} in run {EARLIER} attempt 1 did its work on {{head}}, "
            "which has this tree."
        ),
        7,
    ),
}


@pytest.mark.parametrize("case", OWNED)
def test_a_request_run_counts_only_for_the_merged_request(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    asked = _push(tmp_path, monkeypatch)
    asked.runs(_run(asked.head, event="pull_request"))
    _judge(monkeypatch, capsys, asked, OWNED[case])
