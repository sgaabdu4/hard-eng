"""`fold` joins a branch's commits under the commit limit, keeps the tree, the plan order and the review records."""

import json
from argparse import ArgumentParser
from collections.abc import Callable
from pathlib import Path

import change_size
import fold as fold_module
import pytest
from challenge import earlier_reviews, store
from conftest import commit, git
from deliver import add_deliver_commands, deliver
from fold import fold
from look_branch import branch_heads
from plan_order import order_problem
from test_plan_order import PLAN, TEST, plan, write


def round_robin(root: Path, count: int, files: int) -> None:
    for number in range(count):
        write(root, f"src/file{number % files}.txt", f"step {number}\n")
        commit(root, f"step {number}")


def test_a_long_branch_folds_under_the_limit_with_the_same_tree(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 120, 10)
    old = git(repository, "rev-parse", "HEAD")
    assert fold(repository, base, 85) == 0
    new = git(repository, "rev-parse", "HEAD")
    count = int(git(repository, "rev-list", "--count", f"{base}..HEAD"))
    assert count == 85
    assert git(repository, "rev-parse", f"{old}^{{tree}}") == git(
        repository, "rev-parse", f"{new}^{{tree}}"
    )
    messages = git(repository, "log", "--format=%B", f"{base}..HEAD")
    assert all(f"step {number}\n" in messages + "\n" for number in range(120))
    out = capsys.readouterr().out
    assert all(word in out for word in ("120", "85", old, new))
    assert git(repository, "reflog", "-1", "--format=%gs").startswith("fold:")


def test_a_fold_keeps_plan_commits_apart_from_code_commits(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, TEST, "def test_other():\n    pass\n")
    commit(repository, "an older test in the same file")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    write(
        repository,
        TEST,
        "def test_other():\n    pass\n\n\ndef test_works():\n    pass\n",
    )
    commit(repository, "the test the plan names")
    write(
        repository,
        TEST,
        "def test_other():\n    pass\n\n\ndef test_works():\n    pass\n\n",
    )
    commit(repository, "the test again")
    write(repository, PLAN, plan().replace("Status: Ready", "Status: Complete"))
    commit(repository, "plan done")
    order_problem(repository, base)
    old_tree = git(repository, "rev-parse", "HEAD^{tree}")
    assert fold(repository, base, 4) == 0
    order_problem(repository, base)
    assert git(repository, "rev-parse", "HEAD^{tree}") == old_tree
    assert subjects(repository, base) == [
        "an older test in the same file",
        "plan first",
        "the test the plan names",
        "plan done",
    ]


def subjects(root: Path, base: str) -> list[str]:
    return git(root, "log", "--reverse", "--format=%s", f"{base}..HEAD").splitlines()


def test_a_fix_never_moves_ahead_of_its_test_commit(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    for name, text, message in [
        ("src/app.py", "x = 1\n", "code"),
        ("tests/test_app.py", "def test_x():\n    pass\n", "failing test"),
        ("src/app.py", "x = 2\n", "fix"),
        ("src/app.py", "x = 3\n", "fix again"),
    ]:
        write(repository, name, text)
        commit(repository, message)
    assert fold(repository, base, 3) == 0
    assert subjects(repository, base) == ["code", "failing test", "fix"]


def test_a_fold_that_cannot_reach_the_limit_leaves_the_branch(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 3, 3)
    head = git(repository, "rev-parse", "HEAD")
    assert fold(repository, base, 2) == 1
    assert git(repository, "rev-parse", "HEAD") == head
    out = capsys.readouterr().out
    assert "only to 3" in out and "PR of their own" in out


def test_a_different_tree_is_refused(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 4, 2)
    head = git(repository, "rev-parse", "HEAD")

    def built(root: Path, point: str, groups: object) -> str:
        return base

    monkeypatch.setattr(fold_module, "_build", built)
    with pytest.raises(ValueError, match="different tree"):
        fold(repository, base, 2)
    assert git(repository, "rev-parse", "HEAD") == head


def test_a_fold_that_breaks_a_passing_history_rule_is_refused(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 4, 2)
    head = git(repository, "rev-parse", "HEAD")

    def rule() -> None:
        if git(repository, "rev-parse", "HEAD") != head:
            raise ValueError("a history rule broke")

    def rules(root: Path, point: str | None) -> list[Callable[[], object]]:
        return [rule]

    monkeypatch.setattr(change_size, "_history", rules)
    with pytest.raises(ValueError, match="a history rule broke"):
        fold(repository, base, 2)
    assert git(repository, "rev-parse", "HEAD") == head


def test_the_command_line_takes_a_base_and_a_max(repository: Path) -> None:
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    round_robin(repository, 4, 2)
    parser = ArgumentParser()
    add_deliver_commands(parser.add_subparsers(dest="command").add_parser)
    args = parser.parse_args(["fold", "--base", "main", "--max", "2"])
    assert deliver(repository, args, lambda update: 0) == 0
    assert subjects(repository, "main") == ["step 0", "step 1"]


def test_a_fold_keeps_the_old_head_for_look(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 4, 2)
    old = git(repository, "rev-parse", "HEAD")
    assert fold(repository, base, 2) == 0
    assert old in branch_heads(repository, git(repository, "rev-parse", "HEAD"))


def test_a_branch_with_a_merge_commit_is_refused(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    branch = git(repository, "branch", "--show-current")
    git(repository, "switch", "-qc", "side")
    write(repository, "side.txt", "side\n")
    commit(repository, "side")
    git(repository, "switch", "-q", branch)
    write(repository, "main.txt", "main\n")
    commit(repository, "main")
    git(repository, "merge", "-q", "--no-edit", "side")
    head = git(repository, "rev-parse", "HEAD")
    with pytest.raises(ValueError, match="merge commit"):
        fold(repository, base, 1)
    assert git(repository, "rev-parse", "HEAD") == head


def test_a_fold_keeps_the_branch_reflog_and_its_review(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 4, 2)
    old = git(repository, "rev-parse", "HEAD")
    text = repository / "review.txt"
    text.write_text("no findings\n")
    record = store(repository, old).with_suffix(".json")
    record.parent.mkdir(parents=True, exist_ok=True)
    record.write_text(
        json.dumps({"outcome": "clean", "reviewer": "codex", "output": str(text)})
    )
    assert fold(repository, base, 2) == 0
    new = git(repository, "rev-parse", "HEAD")
    assert earlier_reviews(repository, new) == [(old, "codex", "no findings\n")]
