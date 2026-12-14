"""The freshness check of an installed Hard Eng compares newer releases with the time the PR opened."""

import json
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_pr
import update_runner
from test_update_runner import held_lock, installed_repository

OPENED = "2026-12-05T12:00:00Z"


@pytest.fixture
def installed(repository: Path) -> Path:
    return installed_repository(repository)


def newer_commits(*dates: str) -> Mock:
    """Upstream commits after the installed one, newest first, with the time each was committed."""
    return Mock(
        return_value=iter(
            [(f"{number:x}" * 40, date) for number, date in enumerate(dates, 1)]
        )
    )


def upstream(
    monkeypatch: pytest.MonkeyPatch, commits: Mock, verified: bool = True
) -> Mock:
    """Fake the upstream walk; the mock of the check that a commit passed."""

    def passes(revision: str) -> bool:
        return revision == "a" * 40 or verified

    check = Mock(side_effect=passes)
    monkeypatch.setattr(update, "upstream_moved", Mock(return_value=True))
    monkeypatch.setattr(update, "newer_commits", commits)
    monkeypatch.setattr(update, "verified_revision", check)
    return check


def test_a_release_after_the_pull_request_opened_gives_a_notice_with_the_update_command(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(monkeypatch, newer_commits("2026-12-05T13:00:00Z"))
    notice = update.freshness_notice(installed, OPENED)
    assert notice is not None
    assert "1" * 40 in notice
    assert update_runner.UPDATE_COMMAND in notice


def test_a_release_before_the_pull_request_opened_refuses_and_names_the_next_step(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(
        monkeypatch,
        newer_commits("2026-12-05T13:00:00Z", "2026-12-05T11:00:00Z"),
    )
    monkeypatch.setattr(update_pr, "gh", Mock(return_value="[]"))
    with pytest.raises(update_runner.UpdateNeeded, match="update-pr") as refused:
        update.freshness_notice(installed, OPENED)
    assert "2" * 40 in str(refused.value)
    assert "before this PR was opened" in str(refused.value)


def test_a_release_before_the_pull_request_opened_that_failed_its_checks_does_not_refuse(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(monkeypatch, newer_commits("2026-12-05T11:00:00Z"), verified=False)
    assert update.freshness_notice(installed, OPENED) is None


def test_a_running_update_for_a_release_before_the_pull_request_opened_is_named_in_the_refusal(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(monkeypatch, newer_commits("2026-12-05T11:00:00Z"))
    with held_lock(installed), pytest.raises(ValueError, match="still running") as run:
        update.freshness_notice(installed, OPENED)
    assert not isinstance(run.value, update_runner.UpdateNeeded)


def test_a_running_update_is_named_in_the_notice_for_a_release_after_the_pull_request(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(monkeypatch, newer_commits("2026-12-05T13:00:00Z"))
    with held_lock(installed):
        notice = update.freshness_notice(installed, OPENED)
    assert notice is not None
    assert "running in the background" in notice


def test_a_current_install_gives_no_notice(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "upstream_moved", Mock(return_value=False))
    assert update.freshness_notice(installed, OPENED) is None


def test_an_unknown_open_time_refuses_when_a_newer_release_exists(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(monkeypatch, newer_commits("2026-12-05T13:00:00Z"))
    with pytest.raises(ValueError, match="could not be verified"):
        update.freshness_notice(installed, None)


def test_a_newer_commit_without_a_commit_time_refuses_the_freshness_check_only(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream(monkeypatch, newer_commits(""))
    with pytest.raises(ValueError, match="a newer commit was made"):
        update.freshness_notice(installed, OPENED)


def test_an_installed_revision_that_is_not_verified_still_refuses(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=False))
    monkeypatch.setattr(update, "upstream_moved", Mock(return_value=False))
    with pytest.raises(ValueError, match="could not be verified"):
        update.freshness_notice(installed, OPENED)


def test_an_installed_revision_that_is_not_a_commit_id_still_refuses(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (installed / update.SOURCE_FILE).write_text(json.dumps({"revision": "main"}))
    with pytest.raises(ValueError, match="could not be verified"):
        update.freshness_notice(installed, OPENED)


def test_the_walk_checks_only_the_commits_it_needs(
    installed: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    check = upstream(
        monkeypatch,
        newer_commits(
            "2026-12-05T15:00:00Z",
            "2026-12-05T14:00:00Z",
            "2026-12-05T11:00:00Z",
            "2026-12-05T10:00:00Z",
        ),
    )
    assert update.newer_revisions("a" * 40, OPENED) == ("1" * 40, "3" * 40)
    assert check.call_count == 2


def test_update_branch_with_companion_env_files_still_skips_freshness(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    from conftest import commit, git
    from gate_config import Group
    from test_debt_schedule import scheduled
    from test_update_pr_refusal import write_env_plan
    from test_updates import select_release
    from update_gates import without_freshness_for_update

    source, target, _ = release
    scheduled(target, 10, [(10, 0)])
    base = commit(target, "base holds existing debt")
    git(target, "update-ref", "refs/remotes/origin/main", base)
    git(target, "switch", "-qc", "hard-eng/update")
    select_release(source, monkeypatch)
    update.update(target)
    pushed = git(target, "rev-parse", "HEAD")
    write_env_plan(target)
    env_tip = commit(target, "Add companion environments and plan")
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    stale: Group = {
        "path": ".",
        "checks": [
            {"name": "freshness", "role": "freshness", "command": ["old-dep"]},
            {"name": "tests", "role": "tests", "command": ["tests"]},
        ],
    }
    for ref in (base, pushed):
        left = without_freshness_for_update(target, ref, [stale])
        assert [gate["name"] for gate in left[0]["checks"]] == ["tests"]
    for name, body in (
        ("pyproject.toml", '[project]\nname = "demo"\n'),
        ("uv.lock", "version = 1\n"),
    ):
        git(target, "reset", "--hard", "-q", env_tip)
        (target / name).write_text(body)
        commit(target, f"touch {name} beside env fix")
        left = without_freshness_for_update(target, base, [stale])
        assert [gate["name"] for gate in left[0]["checks"]] == ["freshness", "tests"]
