"""A run of an update command that refuses nothing starts the processes and the Git calls that it started before the texts of #1441 and #1484, and not one more."""

import json
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_pr
import update_runner
from conftest import commit, git
from test_update_base import ships_to_develop
from test_update_pr import BRANCH, FakeGh
from test_update_pr_hygiene import built, gh, world

__all__ = ["built", "gh", "world"]


def counted(
    monkeypatch: pytest.MonkeyPatch, folder: Path, run: Callable[[], object]
) -> tuple[int, int]:
    """The processes that this process starts in `run`, and the Git calls among them; what Git starts itself is not counted."""
    started = Mock(side_effect=subprocess.Popen)
    folder.mkdir()
    with monkeypatch.context() as patch:
        patch.setenv("GIT_TRACE2_EVENT", str(folder))
        patch.setattr(subprocess, "Popen", started)
        run()
    first = [json.loads(p.read_text().partition("\n")[0]) for p in folder.iterdir()]
    return started.call_count, sum("/" not in event["sid"] for event in first)


RECORD = """{
  "version": 1,
  "schedules": [{"total": 1, "prs": 0}],
  "gates": {},
  "rules": {"HE-COMMENT-LINES": {"a.py:N holds a TODO marker": 1}}
}
"""


def record_a_commit(target: Path) -> None:
    """The ready update branch holds a second generated commit, as after `update-pr` recorded the old findings."""
    work = target.parent / "record"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    (work / "hard-eng.debt.json").write_text(RECORD)
    commit(work, update_pr.RECORD_SUBJECT)
    git(target, "worktree", "remove", "--force", str(work))


def in_state(target: Path, state: str) -> None:
    if "another base" in state:
        ships_to_develop(target)
        assert update_runner.apply_update(target) == 0
    if "two commits" in state:
        record_a_commit(target)


def update_command(target: Path) -> None:
    """`update`: the process that waits, then the one that does the work, which runs here to be counted."""
    done = [sys.executable, "-c", "pass"]
    with pytest.MonkeyPatch.context() as patch:
        patch.setattr(update_runner, "update_command", Mock(return_value=done))
        assert update_runner.run_update(target) == 0
    assert update_runner.apply_update(target) == 0


def update_pr_command(target: Path) -> None:
    assert update_pr.publish(target) == 0


def setup(target: Path) -> None:
    """Setup again: the update is ready, or it holds a second commit that `update-pr` publishes."""
    outcome = update_runner.locked_update(target, repair=True)
    assert "python3 .hooks/hard-eng.py update-pr" in outcome


def setup_repair(target: Path) -> None:
    """Setup finds no newer release and installs the hook that this clone lacks."""
    (target / ".git/hooks/pre-push").unlink()
    with pytest.MonkeyPatch.context() as patch:
        patch.setattr(update, "latest_verified", Mock(return_value=None))
        outcome = update_runner.locked_update(target, repair=True)
    assert "installed the missing pre-push hook" in outcome


# (processes, Git calls), measured on the release before the change.
ROWS = {
    ("a hook", update_command): (59, 57),
    ("a hook", update_pr_command): (43, 63),
    ("a hook", setup): (41, 60),
    ("a hook", setup_repair): (63, 102),
    ("another base", update_command): (60, 58),
    ("another base", update_pr_command): (43, 63),
    ("another base", setup): (41, 60),
    ("another base", setup_repair): (63, 102),
    ("two commits", update_command): (57, 55),
    ("two commits", update_pr_command): (31, 33),
    ("two commits", setup): (39, 58),
    ("two commits", setup_repair): (38, 57),
    ("another base, two commits", update_pr_command): (31, 33),
}


@pytest.mark.parametrize(
    ("state", "command", "cost"),
    [(state, command, cost) for (state, command), cost in ROWS.items()],
    ids=[f"{state}-{command.__name__}" for state, command in ROWS],
)
def test_a_run_that_refuses_nothing_costs_what_it_cost_before(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    state: str,
    command: Callable[[Path], None],
    cost: tuple[int, int],
) -> None:
    _, target, _ = built
    in_state(target, state)
    assert counted(monkeypatch, tmp_path / "trace", lambda: command(target)) == cost
