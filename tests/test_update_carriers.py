"""Ship and an open Hard Eng update do not wait for each other: a proven update with no failed check lets a task go on (#1224)."""

from __future__ import annotations

import fcntl
import json
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from unittest.mock import Mock

import pytest
import ship_actions
import shipping
import update
import update_runner
from conftest import git
from shipping import Shipment
from test_base_blocked import (
    GH_TASK,
    GH_UPDATE,
    GL_TASK,
    GL_UPDATE,
    NEW_REV,
    NEWER_REV,
    UPDATE_DEBT,
    _job,
    _make_repo,
    _mock_github,
    _mock_gitlab,
    _run,
)
from test_update_pr import BRANCH

OPENED = "2026-12-05T12:00:00Z"
TASKS = {"github": GH_TASK, "gitlab": GL_TASK}


@dataclass(frozen=True)
class Checks:
    """One check of the update as each forge tells it."""

    github: list[dict[str, object]]
    gitlab: list[dict[str, object]]


RUNNING = Checks(
    [_run(100, "ci", None, status="in_progress", suite=50)],
    [_job(101, "ci", "running")],
)
PASSED = Checks([_run(100, "ci", "success", suite=50)], [_job(101, "ci", "success")])
CANCELLED = Checks(
    [_run(100, "ci", "cancelled", suite=50)], [_job(101, "ci", "canceled")]
)
SKIPPED = Checks(
    [
        _run(100, "ci", "skipped", suite=50),
        _run(101, "extra", "success", suite=50),
    ],
    [_job(101, "ci", "skipped"), _job(102, "extra", "success")],
)


def show_update(
    monkeypatch: pytest.MonkeyPatch, head: str, checks: Checks, state: str = "OPEN"
) -> None:
    """The view of the update PR beside the answers that `_mock_github` gives."""
    answer: Callable[..., str] = shipping.gh
    rollup = [
        {
            "name": run["name"],
            "status": str(run["status"]).upper(),
            "conclusion": str(run["conclusion"] or "").upper(),
        }
        for run in checks.github
    ]
    shown = {"state": state, "headRefOid": head, "statusCheckRollup": rollup}

    def gh(root: Path, *args: str) -> str:
        if args[:3] == ("pr", "view", GH_UPDATE):
            return json.dumps(shown)
        return answer(root, *args)

    monkeypatch.setattr(shipping, "gh", gh)


def use_forge(
    monkeypatch: pytest.MonkeyPatch,
    forge_kind: str,
    base: str,
    head: str,
    checks: Checks,
) -> None:
    if forge_kind == "github":
        _mock_github(monkeypatch, base, head, update_checks=checks.github)
        show_update(monkeypatch, head, checks)
    else:
        _mock_gitlab(monkeypatch, base, head, update_jobs=checks.gitlab)


def releases(
    monkeypatch: pytest.MonkeyPatch, newest: str = NEWER_REV, before: str = NEW_REV
) -> None:
    """`before` came out before the task was opened, and `newest` is the newest release."""
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "newer_revisions", Mock(return_value=(newest, before)))


def refused(repo: Path, task: str) -> bool:
    with pytest.raises(ValueError, match="Shipping stays blocked|still running"):
        update.freshness_notice(repo, OPENED, task)
    return True


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
@pytest.mark.parametrize(
    ("checks", "words"),
    [(RUNNING, "its checks still run"), (PASSED, "its checks passed")],
    ids=["running", "passed"],
)
@pytest.mark.parametrize(
    ("newest", "before"),
    [(NEWER_REV, NEW_REV), (NEW_REV, "d" * 40)],
    ids=["the missed release", "the newest release"],
)
def test_a_task_ships_while_a_proven_update_is_open_and_no_check_failed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    forge_kind: str,
    checks: Checks,
    words: str,
    newest: str,
    before: str,
) -> None:
    repo, base, head = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind=forge_kind,
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    use_forge(monkeypatch, forge_kind, base, head, checks)
    releases(monkeypatch, newest, before)
    url = GH_UPDATE if forge_kind == "github" else GL_UPDATE
    note = update.freshness_notice(repo, OPENED, TASKS[forge_kind])
    assert note is not None
    assert note.startswith(
        f"Hard Eng: newer verified revision {NEW_REV} came before this PR opened. The "
        f"verified update {url} brings it to origin/main and {words}, so this PR ships "
        f"with the installed revision. After it merges, run `{update_runner.UPDATE_COMMAND}`. "
    )


@dataclass(frozen=True)
class Refusal:
    setup: str = ""
    checks: Checks = field(default=RUNNING)
    upgrade: bool = True
    newest: str = NEWER_REV
    before: str = NEW_REV


REFUSALS = {
    "a project file is in the update": Refusal("amended-project-file"),
    "a commit sits on the update": Refusal("extra-commit-above"),
    "the update is behind the base": Refusal("stale-behind-base"),
    "the branch has another head": Refusal("head-sha-mismatch"),
    "the update holds another release": Refusal(newest="d" * 40, before="c" * 40),
    "the branch repairs the installed release": Refusal(upgrade=False),
    "a required check was cancelled": Refusal(checks=CANCELLED),
    "a required check was skipped": Refusal(checks=SKIPPED),
}


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
@pytest.mark.parametrize("cause", REFUSALS)
def test_an_open_update_that_is_not_proven_or_not_healthy_still_refuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, cause: str
) -> None:
    case = REFUSALS[cause]
    repo, base, head = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind=forge_kind,
        with_debt=True,
        upgrade=case.upgrade,
        debt_payload=UPDATE_DEBT if case.upgrade else None,
        extra_setup=case.setup,
    )
    reported = "f" * 40 if case.setup == "head-sha-mismatch" else head
    use_forge(monkeypatch, forge_kind, base, reported, case.checks)
    releases(monkeypatch, case.newest, case.before)
    assert refused(repo, TASKS[forge_kind])


@pytest.mark.parametrize(
    ("state", "shown"), [("MERGED", ""), ("CLOSED", ""), ("OPEN", "e" * 40)]
)
def test_an_update_that_closed_or_moved_since_the_list_still_refuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, state: str, shown: str
) -> None:
    repo, base, head = _make_repo(
        tmp_path, monkeypatch, forge_kind="github", with_debt=True
    )
    _mock_github(monkeypatch, base, head, update_checks=PASSED.github)
    show_update(monkeypatch, shown or head, PASSED, state)
    releases(monkeypatch)
    assert refused(repo, GH_TASK)


@pytest.mark.parametrize("cause", ["fork", "update branch", "other base"])
@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
def test_a_task_that_is_not_own_work_into_the_base_still_refuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, cause: str
) -> None:
    repo, base, head = _make_repo(
        tmp_path, monkeypatch, forge_kind=forge_kind, with_debt=True
    )
    source = BRANCH if cause == "update branch" else "fix/repair"
    target = "release" if cause == "other base" else "main"
    if forge_kind == "github":
        _mock_github(monkeypatch, base, head, update_checks=PASSED.github)
        show_update(monkeypatch, head, PASSED)
        answer: Callable[..., str] = shipping.gh
        viewed = {
            "baseRefName": target,
            "headRefName": source,
            "isCrossRepository": cause == "fork",
        }

        def gh(root: Path, *args: str) -> str:
            if args[:3] == ("pr", "view", "1"):
                return json.dumps(viewed)
            return answer(root, *args)

        monkeypatch.setattr(shipping, "gh", gh)
    else:
        _mock_gitlab(
            monkeypatch,
            base,
            head,
            update_jobs=PASSED.gitlab,
            task_target=target,
            task_source_branch=source,
            task_source_pid=99 if cause == "fork" else 10,
        )
    releases(monkeypatch)
    assert refused(repo, TASKS[forge_kind])


@pytest.mark.parametrize("cause", ["running", "silent"])
def test_a_running_update_or_a_silent_forge_still_refuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, cause: str
) -> None:
    repo, base, head = _make_repo(
        tmp_path, monkeypatch, forge_kind="github", with_debt=True
    )
    use_forge(monkeypatch, "github", base, head, PASSED)
    releases(monkeypatch)
    if cause == "silent":
        monkeypatch.setattr(
            shipping, "gh", Mock(side_effect=shipping.ShippingError("no answer"))
        )
        assert refused(repo, GH_TASK)
        return
    lock = update_runner.lock_file(repo)
    lock.parent.mkdir(parents=True, exist_ok=True)
    with lock.open("w") as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        assert refused(repo, GH_TASK)


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_the_review_still_runs_after_the_note(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stage: str,
) -> None:
    class ReviewReached(Exception):
        pass

    repo, base, head = _make_repo(
        tmp_path, monkeypatch, forge_kind="github", with_debt=True
    )
    use_forge(monkeypatch, "github", base, head, RUNNING)
    releases(monkeypatch)
    shipment = Shipment(
        repo,
        None,
        GH_TASK,
        "fixture/project",
        "origin",
        str(tmp_path / "origin.git"),
        "fix/repair",
        git(repo, "rev-parse", "HEAD"),
        "main",
        None,
        "Merge",
        opened_at=OPENED,
    )
    monkeypatch.setattr(
        ship_actions, "stage_proof", Mock(return_value=(shipment, False))
    )
    review = Mock(side_effect=ReviewReached)
    monkeypatch.setattr(ship_actions, "pass_review", review)
    method = "rebase" if stage == "merge" else None
    with pytest.raises(ReviewReached):
        ship_actions.run(repo, None, GH_TASK, stage, None, method)
    assert "so this PR ships with the installed revision" in capsys.readouterr().out
    review.assert_called_once()
