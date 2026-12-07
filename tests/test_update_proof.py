"""The update proof: what it costs before any fetch, and what an error in it means."""

import subprocess
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
from conftest import commit, git
from test_updates import select_release


def test_an_update_beside_a_project_file_fetches_nothing_and_plans_no_tree(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import ci_setup

    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    (target / "src").mkdir()
    (target / "src/app.py").write_text("print('app')\n")
    commit(target, "a project file beside the update")
    names = set(git(target, "diff", "--name-only", base).splitlines())
    work = Mock(side_effect=AssertionError("fetched or planned"))
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "fetch_sources", work)
    monkeypatch.setattr(ci_setup, "base_plan", work)
    monkeypatch.setattr(update, "update_plan", work)
    assert update.check_scaffold_update(target, base) is False
    assert not change_size.update_only(target, base, names)
    assert work.call_count == 0


@pytest.mark.parametrize(
    "error", [subprocess.TimeoutExpired("git", 120), OSError("git is gone")]
)
def test_an_environment_error_in_the_update_proof_runs_every_gate(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    error: Exception,
) -> None:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    fetch = Mock(side_effect=error)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "fetch_sources", fetch)
    assert update.check_scaffold_update(target, base) is False
    assert fetch.call_count == 1
