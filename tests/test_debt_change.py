"""Which change may add or carry the debt record: an install or update, alone or beside other work, a dependency bump, and the first record that a release PR brings."""

import json
from pathlib import Path

import debt
import pytest
from conftest import commit, git
from gate_config import Gate, Group
from test_debt_schedule import (
    MARKER,
    NEW,
    adopted,
    install,
    project,
    recorded,
    schedules,
    updated,
    worked,
)

__all__ = ["project"]

LINT: Group = {
    "path": ".",
    "checks": [{"name": "lint", "role": "lint", "command": ["ruff"]}],
}
FOUND = {"./lint": "a.py:1:1: F1 bad\n"}
ALONE = "holds the Hard Eng update alone"


def test_an_ordinary_change_cannot_add_the_debt_file(project: Path) -> None:
    base = git(project, "rev-parse", "HEAD")
    recorded(project, 2, 2, 0)
    with pytest.raises(ValueError, match="only the change that installs or updates"):
        debt.require_shrink(project, base)


def test_a_dependency_bump_keeps_each_schedule_and_owes_no_tenth(project: Path) -> None:
    manifest = project / "package.json"
    manifest.write_text('{"dependencies": {"left-pad": "1.0.0"}}\n')
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "bump")
    manifest.write_text('{"dependencies": {"left-pad": "1.0.1"}}\n')
    commit(project, "bump left-pad")
    debt.require_shrink(project, main)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    debt.require_shrink(project, main)
    kept = (project / debt.DEBT_FILE).read_text()
    grown = json.loads(kept)
    grown["rules"][MARKER]["ghost.py:N holds a TODO marker"] = 1
    (project / debt.DEBT_FILE).write_text(json.dumps(grown))
    with pytest.raises(ValueError, match="grew for rule HE-COMMENT-LINES"):
        debt.require_shrink(project, main)
    (project / debt.DEBT_FILE).write_text(kept)
    manifest.write_text(
        '{"scripts": {"x": "y"}, "dependencies": {"left-pad": "1.0.1"}}\n'
    )
    commit(project, "a script beside the bump")
    with pytest.raises(ValueError, match="at most 1 lines"):
        debt.require_shrink(project, main)


@pytest.mark.parametrize("mark", [False, True])
def test_a_new_record_beside_other_commits_is_refused(
    project: Path, capsys: pytest.CaptureFixture[str], mark: bool
) -> None:
    git(project, "switch", "-qc", "work")
    if mark:
        updated(project)
    else:
        install(project, NEW)
    commit(project, "Update Hard Eng")
    before = (project / debt.DEBT_FILE).read_text() if mark else None
    (project / "a.py").write_text("x = 1\n")
    commit(project, "a change with a new lint finding")
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    output = {"./lint": "a.py:1:1: F1 bad\n"}
    assert debt.record(project, [group], {"./lint"}, output) == 1
    assert "holds the Hard Eng update alone" in capsys.readouterr().out
    path = project / debt.DEBT_FILE
    assert (path.read_text() if path.exists() else None) == before


def test_a_release_pr_that_brings_the_first_record_to_main_passes(
    project: Path,
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "integration")
    install(project, NEW)
    worked(project, 10, [(10, 0)], "update")
    worked(project, 9, [(10, 1)], "pr1")
    debt.require_shrink(project, main)
    worked(project, 10, [(10, 1)], "too-many")
    with pytest.raises(ValueError, match="at most 9 lines; it holds 10"):
        debt.require_shrink(project, main)


@pytest.mark.parametrize("mark", [False, True])
@pytest.mark.parametrize("side", ["adopt", "check"])
def test_a_first_record_beside_other_work_is_refused_by_adopt_update_and_the_check(
    project: Path, capsys: pytest.CaptureFixture[str], side: str, mark: bool
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "work")
    (project / "a.py").write_text("x = 1\n")
    commit(project, "a change with a new lint finding")
    if mark:
        updated(project)
    else:
        install(project, NEW)
    commit(project, "Update Hard Eng")
    path = project / debt.DEBT_FILE
    if side == "adopt":
        before = path.read_text() if mark else None
        assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 1
        assert ALONE in capsys.readouterr().out
        assert (path.read_text() if path.exists() else None) == before
    else:
        if not mark:
            recorded(project, 2, 2, 0)
            commit(project, "a first record beside the work")
        for full in (False, True):
            with pytest.raises(ValueError, match=ALONE):
                debt.require_shrink(project, main, full=full)


def test_a_sole_update_whose_gate_rewrote_a_tracked_file_records_and_passes(
    project: Path,
) -> None:
    main = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "hard-eng/update")
    updated(project)
    commit(project, "Update Hard Eng")
    page = project / "app/blog/[slug]/page2.py"
    page.write_text(page.read_text() + "\n")
    assert debt.record(project, [LINT], {"./lint"}, FOUND, update=True) == 0
    git(project, "add", debt.DEBT_FILE)
    git(project, "commit", "-qm", "Record the old findings")
    assert git(project, "status", "--porcelain").strip().endswith("page2.py")
    for full in (False, True):
        debt.require_shrink(project, main, full=full)
