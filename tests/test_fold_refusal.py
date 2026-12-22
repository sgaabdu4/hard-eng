from pathlib import Path
from unittest.mock import Mock

import fold as fold_module
import pytest
from conftest import commit, git
from fold import fold
from plan_order import order_problem
from test_fold import cited_branch, code
from test_plan_hotfix import FIXED, FOLLOW, HOTFIX, follow_up, hotfix
from test_plan_order import FIX, PLAN, TEST, fix_plan, write
from test_row_rule_invariants import ROW as TICKED


def test_a_refusal_with_no_join_says_so_and_names_no_count(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base, _, head = cited_branch(repository, "one")
    assert fold(repository, base, 2) == 1
    assert git(repository, "rev-parse", "HEAD") == head
    assert capsys.readouterr().out == (
        "Hard Eng: fold cannot bring the 3 commits to --max 2: no commit can join "
        "the commit before it. Move the oldest finished commits to a PR of their "
        "own. The branch did not move.\n"
    )


@pytest.mark.parametrize("limit", [0, -1])
def test_a_refusal_of_one_commit_says_fold_keeps_one(
    repository: Path, capsys: pytest.CaptureFixture[str], limit: int
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, "src/one.txt", "one\n")
    head = commit(repository, "one")
    assert fold(repository, base, limit) == 1
    assert git(repository, "rev-parse", "HEAD") == head
    assert capsys.readouterr().out == (
        f"Hard Eng: fold cannot bring the 1 commits to --max {limit}: fold keeps at "
        "least one commit. Move the oldest finished commits to a PR of their own. "
        "The branch did not move.\n"
    )


@pytest.mark.parametrize("grouping", ["kept apart", "joined"])
def test_a_ticked_row_passes_after_a_fold_or_the_fold_is_refused(
    repository: Path, monkeypatch: pytest.MonkeyPatch, grouping: str
) -> None:
    for name in ("GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan(TICKED))
    commit(repository, "plan first")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    commit(repository, "test")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "fix")
    git(repository, "rm", "-q", FIX)
    commit(repository, "take the fix out")
    for name in ("one", "two"):
        head = code(repository, name, name)
    order_problem(repository, base)
    if grouping == "kept apart":
        assert fold(repository, base, 4) == 0
        order_problem(repository, base)
        return
    monkeypatch.setattr(fold_module, "_row_barriers", Mock(return_value=set()))
    monkeypatch.setattr(fold_module, "_moves", Mock(return_value=False))
    said = "fold added a history problem: .*names no file that a commit of this"
    with pytest.raises(ValueError, match=said):
        fold(repository, base, 2)
    assert git(repository, "rev-parse", "HEAD") == head


@pytest.mark.parametrize("limit", [0, -1])
def test_a_branch_with_no_commit_has_nothing_to_fold(
    repository: Path, capsys: pytest.CaptureFixture[str], limit: int
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    assert fold(repository, base, limit) == 0
    assert capsys.readouterr().out == (
        "Hard Eng: the branch has 0 commits; nothing to fold.\n"
    )


def test_a_refused_fold_of_a_crlf_hotfix_branch_names_the_step_that_works(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(repository, FIXED, "x = 0\n")
    base = commit(repository, "app")
    write(repository, HOTFIX, hotfix().replace("\n", "\r\n"))
    write(repository, FOLLOW, follow_up().replace("\n", "\r\n"))
    commit(repository, "plans")
    for number in (1, 2):
        write(repository, FIXED, f"x = {number}\n")
        commit(repository, f"fix {number}")
    assert fold(repository, base, 1) == 1
    assert f"fold --base {base} --max 2`" in capsys.readouterr().out
    assert fold(repository, base, 2) == 0
