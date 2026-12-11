"""One commit gets one freshness answer for each UTC day, and for each base."""

import json
import os
from datetime import datetime, timedelta
from pathlib import Path

import pytest
from conftest import commit, git
from freshness import freshness_waiting, stale_dependencies, validate_freshness
from gate_config import JsonObject
from project_files import keeping
from test_freshness import (
    PUB_UPGRADE,
    PYPI,
    Registry,
    fixture,
    freshness_gate,
    moment,
)

RECORDS = {
    PYPI + "httpx/json": fixture("pypi-httpx.json"),
    PYPI + "pytest/json": fixture("pypi-pytest.json"),
}


BEHIND_TODAY = "demo v0.1.0\n└── httpx v0.28.0 (latest: v0.28.1)\n"


def dated_commit(
    root: Path, name: str, day: str, monkeypatch: pytest.MonkeyPatch
) -> str:
    (root / f"{name}.txt").write_text(f"{name}\n")
    with monkeypatch.context() as dated:
        dated.setenv("GIT_COMMITTER_DATE", f"2024-12-{day}T12:00:00Z")
        dated.setenv("GIT_AUTHOR_DATE", f"2024-12-{day}T12:00:00Z")
        return commit(root, name)


def dated_base(root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    """A head and a base branch that part at a commit of 8 Dec 2024, noon UTC; the base tip is a day later."""
    git(root, "init", "-q")
    git(root, "config", "user.email", "test@example.com")
    git(root, "config", "user.name", "Test")
    dated_commit(root, "point", "08", monkeypatch)
    git(root, "switch", "-q", "-c", "base")
    base = dated_commit(root, "base", "09", monkeypatch)
    git(root, "switch", "-q", "-")
    (root / "head.txt").write_text("head\n")
    commit(root, "head")
    return base


def judged(
    root: Path,
    tool: str,
    report: str,
    holds: list[JsonObject],
    directory: Path | None = None,
    now: datetime | None = None,
) -> None:
    path = root / "freshness.report"
    path.write_text(report)
    gate = freshness_gate(tool, holds)
    validate_freshness(path, gate, Registry(RECORDS), now, directory=directory or root)


def named(root: Path, base: str, monkeypatch: pytest.MonkeyPatch) -> None:
    import gate_runner

    monkeypatch.setattr(gate_runner, "ROOT", root)
    gate_runner.before_gates([], True, base)


def test_a_check_with_a_base_judges_freshness_at_its_merge_base_day(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        with pytest.raises(ValueError, match=r"httpx 0\.27\.0 → 0\.28\.0"):
            judged(tmp_path, "uv", fixture("uv-tree.txt"), [])
        judged(tmp_path, "uv", BEHIND_TODAY, [])
    assert capsys.readouterr().out == (
        "Every direct dependency is on its newest release dated at or before "
        "2024-12-06 00:00 UTC (the two-day cutoff counted from the start of the "
        "UTC day of the merge base, 2024-12-08)\n"
    )


@pytest.mark.parametrize(
    ("targets", "until"),
    [
        (("0.28.0", "8.3.4"), None),
        (("0.28.1", "9.1.1"), None),
        (("0.28.0", "8.3.4"), "2024-12-20"),
    ],
)
def test_a_dated_check_keeps_todays_date_for_holds(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    targets: tuple[str, str],
    until: str | None,
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    today = moment("2026-12-11T00:00:00+00:00")
    later = str(today.date() + timedelta(days=10))
    holds: list[JsonObject] = [
        {"package": name, "version": version, "reason": "wait", "until": later}
        for name, version in zip(("httpx", "pytest"), targets, strict=True)
    ]
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        if until is None:
            judged(tmp_path, "uv", fixture("uv-tree.txt"), holds, now=today)
            return
        holds[0]["until"] = until
        with pytest.raises(ValueError, match=r"httpx 0\.27\.0 → 0\.28\.0"):
            judged(tmp_path, "uv", fixture("uv-tree.txt"), holds, now=today)


def watched_git(root: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A git on PATH that only leaves a marker file, which the returned path names."""
    started = root / "git started"
    fake = root / "bin/git"
    fake.parent.mkdir()
    fake.write_text(f"#!/bin/sh\ntouch '{started}'\nexit 1\n")
    fake.chmod(0o755)
    monkeypatch.setenv("PATH", f"{fake.parent}:{os.environ['PATH']}")
    return started


def test_a_pass_under_todays_clock_starts_no_git_process(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        started = watched_git(tmp_path, monkeypatch)
        judged(tmp_path, "uv", "demo v0.1.0\n└── httpx v0.28.1\n", [])
    assert not started.exists()


def test_a_pass_that_a_waiting_dependency_decides_today_starts_no_git_process(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    path = tmp_path / "freshness.report"
    path.write_text(BEHIND_TODAY)
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        started = watched_git(tmp_path, monkeypatch)
        validate_freshness(
            path,
            freshness_gate("uv", []),
            Registry(RECORDS),
            waiting=lambda _moment: lambda _name: True,
            directory=tmp_path,
        )
    assert not started.exists()


def test_a_gate_in_a_nested_repository_judges_at_the_root_merge_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = dated_base(tmp_path, monkeypatch)
    nested = tmp_path / "package"
    nested.mkdir()
    git(nested, "init", "-q")
    git(nested, "config", "user.email", "test@example.com")
    git(nested, "config", "user.name", "Test")
    (nested / "pyproject.toml").write_text("")
    commit(nested, "nested")
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        with pytest.raises(ValueError, match=r"httpx 0\.27\.0 → 0\.28\.0"):
            judged(tmp_path, "uv", fixture("uv-tree.txt"), [], nested)


def test_a_pass_the_merge_base_decided_is_not_kept(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_cache

    base = dated_base(tmp_path, monkeypatch)
    kept: list[bool] = []
    with keeping("references"):
        named(tmp_path, base, monkeypatch)
        gate_cache.DECISION.record = kept.append
        judged(tmp_path, "uv", BEHIND_TODAY, [])
        gate_cache.settle(False)
    assert kept == []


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


def test_the_pub_solver_runs_once_for_a_package_that_both_cutoffs_judge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tool = tmp_path / "bin/flutter"
    tool.parent.mkdir()
    seen = tmp_path / "seen.txt"
    tool.write_text(f'#!/bin/sh\necho "$@" >> {seen}\nexit 0\n')
    tool.chmod(0o755)
    monkeypatch.setenv("PATH", f"{tool.parent}:{os.environ['PATH']}")
    waiting = freshness_waiting(freshness_gate("flutter"), tmp_path)
    assert waiting is not None
    for day in ("2026-12-11", "2024-12-08"):
        assert not waiting(moment(f"{day}T00:00:00+00:00"))("build_runner")
    assert seen.read_text() == f"{PUB_UPGRADE} build_runner --dry-run\n"
