"""Each place that a debt line names for a fix takes the fix: the fix lands there under the rules of its own pull request, and the check that printed the line then passes."""

import subprocess
from pathlib import Path
from unittest import mock

import debt
import debt_change
import debt_update
import pytest
from conftest import commit, git
from gate_config import SOURCE_FILE
from test_debt_hop import pins, todos
from test_debt_schedule import NEW, install, project
from test_join_debt import (
    GROUPS,
    TWO_LINT,
    amend_debt,
    finish_join_merge,
    merge_commit,
    setup_join_repo,
    update_origin,
)

__all__ = ["project"]

BAD = "bad = 1\n"
JOIN_PLACE = "fix the reported project files in a separate pull request into the base branch, or into the default branch when only that branch has the fault; then merge the default branch into the base branch again"
ON_BASE = "in a separate pull request into the base branch; after it merges, run `python3 .hooks/hard-eng.py update-pr` again"
ON_CHECKED = "on the branch that this check ran on, then commit and push them there"


def lint(root: Path) -> tuple[set[str], dict[str, str]]:
    """The lint result of this tree: the old lines that a record of it holds, and one new line for the bad file."""
    recorded = debt.base_record(root, "origin/main")
    text = TWO_LINT if recorded and "./lint" in recorded.gates else ""
    if (root / "d.py").is_file() and (root / "d.py").read_text() == BAD:
        text += "d.py:1:1: E1 new\n"
    return ({"./lint"}, {"./lint": text}) if text else (set(), {})


def add_finding(root: Path, branch: str) -> None:
    git(root, "switch", "-q", branch)
    (root / "d.py").write_text(BAD)
    commit(root, f"a new finding on {branch}")
    update_origin(root, branch)


def give_develop_a_record(root: Path) -> None:
    merge_commit(root, "first-join")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "first-join")
    update_origin(root, "develop")
    git(root, "switch", "-q", "main")
    (root / "later.txt").write_text("later\n")
    commit(root, "main moves on")
    update_origin(root, "main")


def give_develop_a_foreign_mark(root: Path) -> None:
    give_develop_a_record(root)
    develop = debt.base_record(root, "origin/develop")
    assert debt_change.foreign(root, "origin/develop", develop)
    git(root, "switch", "-q", "main")
    assert debt.record(root, GROUPS, set(), {}) == 0
    amend_debt(root)
    update_origin(root, "main")


def join(root: Path, name: str) -> None:
    git(root, "switch", "-qc", name, "origin/develop")
    merging = ["git", "merge", "-q", "--no-ff", "--no-edit", "origin/main"]
    conflicted = subprocess.run(merging, cwd=root, check=False, capture_output=True)
    assert debt.record(root, GROUPS, *lint(root)) == 0
    finish_join_merge(root, bool(conflicted.returncode))


def judge_join(root: Path) -> int:
    return debt_update.judge_update(
        root, "origin/develop", (GROUPS, GROUPS), lint(root)
    )


def fix_in_its_own_pull_request(root: Path, branch: str) -> None:
    git(root, "switch", "-qc", f"fix-{branch}", f"origin/{branch}")
    (root / "d.py").write_text("good = 1\n")
    counted = debt_change.own_record(root, f"origin/{branch}") is not None
    if counted:
        todos(root, 6)
    commit(root, "Fix the finding")
    if counted:
        with mock.patch("plans.default_branch_point", return_value=f"origin/{branch}"):
            assert debt.record(root, GROUPS, *lint(root)) == 0
        amend_debt(root)
    debt.require_shrink(root, f"origin/{branch}", full=True)
    update_origin(root, branch)


@pytest.mark.parametrize("branch", ["develop", "main"])
@pytest.mark.parametrize("held", ["no record", "a record", "a foreign mark"])
def test_a_join_passes_after_the_fix_lands_where_its_line_says(
    project: Path, held: str, branch: str
) -> None:
    setup_join_repo(
        project, main_waiting_mark=held == "a foreign mark", fork_base="main"
    )
    if held == "a record":
        give_develop_a_record(project)
    if held == "a foreign mark":
        give_develop_a_foreign_mark(project)
        assert debt_update.fix_place(project, "origin/develop", False) == ON_BASE
    add_finding(project, branch)
    join(project, "first")
    with pytest.raises(ValueError) as refused:
        judge_join(project)
    assert str(refused.value) == (
        "HE-DEBT-SHRINK-ONLY: hard-eng.debt.json lacks 1 finding that the merged tree "
        f"still fails with; do not edit that file, {JOIN_PLACE}"
    )
    fix_in_its_own_pull_request(project, branch)
    join(project, "second")
    assert judge_join(project) == 0


def test_a_fix_commit_on_the_join_itself_is_refused(project: Path) -> None:
    setup_join_repo(project)
    give_develop_a_record(project)
    add_finding(project, "develop")
    join(project, "first")
    (project / "d.py").write_text("good = 1\n")
    commit(project, "Fix the finding on the join")
    with pytest.raises(ValueError, match="this PR must bring|does not count this PR"):
        debt.require_shrink(project, "origin/develop", full=True)


def update_beside(root: Path, base_holds: str) -> str:
    """An update commit on its own branch, from a base that holds the named files; the base."""
    todos(root, 10)
    (root / ".hooks").mkdir(exist_ok=True)
    pins(root, "1.0", "1.0")
    if "install" not in base_holds:
        (root / SOURCE_FILE).unlink()
    commit(root, "The base")
    if "record" in base_holds:
        assert debt.record(root, [], set(), {}, update=True) == 0
        commit(root, "The record")
    update_origin(root, "main")
    git(root, "switch", "-qc", "hard-eng/update")
    install(root, NEW)
    commit(root, "Update Hard Eng")
    return git(root, "rev-parse", "main")


@pytest.mark.parametrize("base_holds", ["install", "install and record", "nothing"])
def test_an_update_takes_the_fix_where_its_line_says(
    project: Path, monkeypatch: pytest.MonkeyPatch, base_holds: str
) -> None:
    base = update_beside(project, base_holds)

    def proven(
        _root: Path, _base: str, names: set[str], found: tuple[str, str]
    ) -> tuple[str, str, set[str]] | None:
        return None if "src/many.py" in names else (*found, names)

    monkeypatch.setattr(debt_change, "_verified_update", proven)
    place = debt_update.fix_place(project, base, False)
    todos(project, 5)
    commit(project, "Fix the reported files beside the update")
    if base_holds != "install":
        assert place == ON_CHECKED
        assert debt.record(project, [], set(), {}) == 0
        commit(project, "The record after the fix")
        debt.require_shrink(project, base, full=True)
        return
    assert place == ON_BASE
    assert debt.record(project, [], set(), {}) == 1
    git(project, "switch", "-qc", "fix", "main")
    todos(project, 5)
    commit(project, "Fix the reported files")
    debt.require_shrink(project, base, full=True)
    update_origin(project, "main")
    install(project, NEW)
    commit(project, "Update Hard Eng")
    assert debt.record(project, [], set(), {}, update=True) == 0
    commit(project, "The first record")
    debt.require_shrink(project, "origin/main", full=True)
