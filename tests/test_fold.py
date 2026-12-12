"""`fold` joins a branch's commits under the commit limit, keeps the tree, the plan order and the review records."""

import json
from pathlib import Path

import pytest
from challenge import earlier_reviews, store
from conftest import commit, git
from fold import fold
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
    write(repository, TEST, "def test_other():\n    pass\n\n\ndef test_works():\n    pass\n")
    commit(repository, "the test the plan names")
    write(repository, PLAN, plan().replace("Status: Ready", "Status: Complete"))
    commit(repository, "plan done")
    order_problem(repository, base)
    old_tree = git(repository, "rev-parse", "HEAD^{tree}")
    assert fold(repository, base, 1) == 1
    order_problem(repository, base)
    assert git(repository, "rev-parse", "HEAD^{tree}") == old_tree
    assert int(git(repository, "rev-list", "--count", f"{base}..HEAD")) == 4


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
