"""The tidy of merged worktrees runs with no ship step: in the background after a merge, and once a day from the session start job."""

from __future__ import annotations

import os
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace

import project_files
import pytest
import ship_actions
import stale_updates
import update_runner
from conftest import git
from shipping import Shipment, ShippingError
from test_tidy import fake_gh, linked
from test_worktree_forge import idle
from worktree_repos import project

URL = "https://github.com/acme/widget/pull/1"


def merged_idle(primary: Path, name: str) -> Path:
    work = linked(primary, name)
    idle(work)
    return work


def shipment(root: Path) -> Shipment:
    return Shipment(
        root=root,
        plan=None,
        pr_url=URL,
        repository="acme/widget",
        remote="origin",
        remote_url="https://github.com/acme/widget.git",
        branch="task",
        head_sha="a" * 40,
        base="main",
        merged_sha="b" * 40,
        delivery_target="Merge",
    )


def ship_merge_with(
    primary: Path, monkeypatch: pytest.MonkeyPatch, merge: Callable[..., Shipment]
) -> list[Path]:
    """The merge stage of `ship` with its proof steps stubbed and the given merge; returns the roots that the tidy start received."""
    started: list[Path] = []
    found = shipment(primary)

    def proven(*_: object) -> tuple[Shipment, bool]:
        return found, False

    def no_notice(*_: object) -> None:
        return None

    monkeypatch.setattr(ship_actions, "stage_proof", proven)
    monkeypatch.setattr(ship_actions, "freshness_notice", no_notice)
    monkeypatch.setattr(ship_actions, "pass_review", no_notice)
    monkeypatch.setattr(ship_actions, "merge", merge)
    monkeypatch.setattr(ship_actions, "start_tidy", started.append)
    return started


def test_ship_merge_starts_the_tidy_in_the_background(
    primary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def merged(*_: object) -> Shipment:
        assert "records" in project_files.KEPT, "run keeps its records during the merge"
        return shipment(primary)

    started = ship_merge_with(primary, monkeypatch, merged)
    assert ship_actions.run(primary, None, URL, "merge", None, "rebase") == 0
    assert started == [primary.resolve()]


def test_ship_merge_starts_the_tidy_when_the_proof_of_the_merge_is_still_pending(
    primary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def pending(*_: object) -> Shipment:
        raise ShippingError("the checks of the base branch have not finished")

    started = ship_merge_with(primary, monkeypatch, pending)
    with pytest.raises(ShippingError):
        ship_actions.run(primary, None, URL, "merge", None, "rebase")
    assert started == [primary.resolve()]


def record_tidy_starts(
    monkeypatch: pytest.MonkeyPatch, root: Path
) -> list[tuple[list[str], dict[str, object]]]:
    calls: list[tuple[list[str], dict[str, object]]] = []
    lock = update_runner.lock_file(root)

    def pinned(_root: Path) -> Path:
        return lock

    def popen(command: list[str], **options: object) -> SimpleNamespace:
        calls.append((command, options))
        return SimpleNamespace()

    monkeypatch.setattr(update_runner, "lock_file", pinned)
    monkeypatch.setattr(update_runner.subprocess, "Popen", popen)
    return calls


def test_the_background_start_runs_the_tidy_program_detached(
    primary: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls = record_tidy_starts(monkeypatch, primary)
    ship_actions.start_tidy(primary)
    command, options = calls[0]
    assert command[:3] == [sys.executable, "-I", "-c"]
    assert command[-1] == str(Path(update_runner.__file__).parent)
    assert options["cwd"] == primary
    assert options["start_new_session"] is True
    assert options["stdin"] == subprocess.DEVNULL


def test_the_background_start_leaves_the_checkout_clean(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    bare = project(tmp_path)
    with monkeypatch.context() as patched:
        record_tidy_starts(patched, bare)
        ship_actions.start_tidy(bare)
    status = subprocess.run(
        ["git", "status", "--porcelain", "-uall"],
        cwd=bare,
        capture_output=True,
        text=True,
        check=True,
    )
    assert status.stdout == ""


def test_the_started_tidy_removes_a_merged_worktree_whatever_modules_the_folder_holds(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = primary
    (root / "json.py").write_text("raise RuntimeError('a module of the task')\n")
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    work = merged_idle(root, "done")
    with monkeypatch.context() as patched:
        calls = record_tidy_starts(patched, root)
        ship_actions.start_tidy(root)
    done = subprocess.run(
        calls[0][0], cwd=root, capture_output=True, text=True, timeout=300, check=False
    )
    assert done.returncode == 0, done.stderr
    assert not work.exists()
    assert f"Cleanup removed merged worktree {work}" in done.stderr


def test_the_session_job_tidies_once_a_day(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    session = linked(primary, "session")
    first = merged_idle(primary, "first")
    stale_updates.tidy(session)
    assert not first.exists()
    second = merged_idle(primary, "second")
    stale_updates.tidy(session)
    assert second.is_dir()
    stamp = stale_updates.common_dir(primary) / stale_updates.WORKTREE_STAMP
    old = stamp.stat().st_mtime - 2 * 86400
    os.utime(stamp, (old, old))
    stale_updates.tidy(session)
    assert not second.exists()


def test_the_command_that_runs_after_a_merge_ignores_the_daily_stamp(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    session = linked(primary, "session")
    stale_updates.tidy(session)
    work = merged_idle(primary, "later")
    stale_updates.tidy(session, forced=True)
    assert not work.exists()


def test_the_result_line_of_a_started_tidy_names_the_log_that_it_wrote(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    session = linked(primary, "session")
    merged_idle(primary, "later")
    stale_updates.tidy(session, forced=True)
    result = (session / update_runner.RESULT_FILE).read_text()
    log = update_runner.lock_file(primary).with_name("hard-eng-tidy.log")
    assert f"({log})" in result


def test_a_broken_worktree_is_kept_and_the_next_one_goes(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_gh(tmp_path, monkeypatch, {"open": {}})
    broken = merged_idle(primary, "broken")
    good = merged_idle(primary, "good")
    log = Path(git(broken, "rev-parse", "--absolute-git-dir")) / "logs/HEAD"
    log.write_text("not a log line\n")
    idle(broken)
    stale_updates.tidy(linked(primary, "session"), forced=True)
    assert broken.is_dir()
    assert not good.exists()
