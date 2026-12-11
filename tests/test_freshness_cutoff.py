"""One commit gets one freshness answer for each UTC day, and for each base."""

import json
from datetime import UTC, datetime, timedelta
from pathlib import Path

import pytest
from conftest import commit, git
from freshness import judge_at, stale_dependencies, validate_freshness
from gate_config import JsonObject
from project_files import keeping
from test_freshness import PYPI, Registry, fixture, freshness_gate, moment

RECORDS = {
    PYPI + "httpx/json": fixture("pypi-httpx.json"),
    PYPI + "pytest/json": fixture("pypi-pytest.json"),
}


def dated_base(root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    """A repository whose base commit is dated 8 Dec 2024 at noon UTC, with one later commit on top."""
    git(root, "init", "-q")
    git(root, "config", "user.email", "test@example.com")
    git(root, "config", "user.name", "Test")
    (root / "base.txt").write_text("base\n")
    with monkeypatch.context() as dated:
        dated.setenv("GIT_COMMITTER_DATE", "2024-12-08T12:00:00Z")
        dated.setenv("GIT_AUTHOR_DATE", "2024-12-08T12:00:00Z")
        base = commit(root, "base")
    (root / "head.txt").write_text("head\n")
    commit(root, "head")
    return base


def judged(root: Path, tool: str, report: str, holds: list[JsonObject]) -> None:
    path = root / "freshness.report"
    path.write_text(report)
    gate = freshness_gate(tool, holds)
    validate_freshness(path, gate, Registry(RECORDS), directory=root)


def test_a_check_with_a_base_judges_freshness_at_its_merge_base_day(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    import gate_runner

    base = dated_base(tmp_path, monkeypatch)
    monkeypatch.setattr(gate_runner, "ROOT", tmp_path)
    with keeping("references"):
        gate_runner.before_gates([], True, base)
        with pytest.raises(ValueError, match=r"httpx 0\.27\.0 → 0\.28\.0"):
            judged(tmp_path, "uv", fixture("uv-tree.txt"), [])
        judged(tmp_path, "flutter", json.dumps({"packages": []}), [])
    assert capsys.readouterr().out == (
        "Every direct dependency is on its newest release dated at or before "
        "2024-12-06 00:00 UTC (the two-day cutoff counted from the start of the "
        "UTC day of the merge base, 2024-12-08)\n"
    )


@pytest.mark.parametrize("held", [True, False])
def test_a_dated_check_keeps_todays_date_for_holds(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, held: bool
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    until = datetime.now(UTC).date() + timedelta(days=10)
    holds: list[JsonObject] = [
        {"package": name, "version": version, "reason": "wait", "until": str(until)}
        for name, version in (("httpx", "0.28.0"), ("pytest", "8.3.4"))
    ]
    if not held:
        holds[0]["until"] = "2024-12-20"
    with keeping("references"):
        judge_at(base)
        if held:
            judged(tmp_path, "uv", fixture("uv-tree.txt"), holds)
            return
        with pytest.raises(ValueError, match=r"httpx 0\.27\.0 → 0\.28\.0"):
            judged(tmp_path, "uv", fixture("uv-tree.txt"), holds)


def test_a_release_that_turns_two_days_old_mid_day_keeps_its_verdict_until_utc_midnight() -> (
    None
):
    report = fixture("uv-tree.txt")
    records = {
        PYPI + "httpx/json": fixture("pypi-httpx.json"),
        PYPI + "pytest/json": fixture("pypi-pytest.json"),
    }
    verdicts = [
        stale_dependencies("uv", report, Registry(records), moment(stamp))
        for stamp in (
            "2024-12-08T00:00:00+00:00",
            "2024-12-08T15:37:22+00:00",
            "2024-12-08T23:59:59+00:00",
            "2024-12-09T00:00:00+00:00",
        )
    ]
    assert verdicts[0] == verdicts[1] == verdicts[2]
    assert ("httpx", "0.27.0", "0.28.0") in verdicts[1]
    assert ("httpx", "0.27.0", "0.28.1") in verdicts[3]


def test_the_passing_summary_names_the_cutoff_that_the_verdict_used(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = tmp_path / "freshness.report"
    path.write_text(json.dumps({"packages": []}))
    validate_freshness(
        path,
        freshness_gate("flutter"),
        Registry({}),
        moment("2026-11-07T21:00:00+00:00"),
    )
    assert capsys.readouterr().out == (
        "Every direct dependency is on its newest release dated at or before "
        "2026-11-05 00:00 UTC (the two-day cutoff counted from the start of the UTC day)\n"
    )
