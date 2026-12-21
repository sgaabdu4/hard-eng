"""The repair rules of `reuse`: closed name forms, local checks first, the whole record, two output lines, and which run tested which tree (#1617)."""

from pathlib import Path

import pytest
from test_reuse_evidence import JOB, JOBS, WORKFLOW, _release, _reuse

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
