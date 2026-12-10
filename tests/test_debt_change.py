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
    assert debt.record(project, [group], {"./lint"}, output, update=True) == 0
    assert debt.parse(json.loads(path.read_text())).gates == {
        "./lint": {"a.py:N:N: FN bad": 1}
    }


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
