"""`fold` joins a branch's commits under the commit limit, keeps the tree, the plan order and the review records."""

import json
from collections.abc import Callable
from pathlib import Path

import fold as fold_module
import plan_parent
import pytest
from challenge import earlier_reviews, store
from conftest import commit, git
from fold import fold, fold_command
from gate_config import DEBT_FILE, SOURCE_FILE
from look_branch import branch_heads
from plan_order import order_problem
from test_plan_order import PLAN, ROW, TEST, plan, write
from update_pr import RECORD_SUBJECT
from update_runner import REPAIR_SUBJECT, UPDATE_SUBJECT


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


def test_neighbours_with_different_code_files_join(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 2, 2)
    assert fold(repository, base, 1) == 0
    assert git(repository, "log", "-1", "--format=%B") == "step 0\n\nstep 1"


def test_a_test_commit_joins_its_code_neighbours_in_order(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    for name, text, message in [
        ("src/app.py", "x = 1\n", "code"),
        ("tests/test_app.py", "def test_x():\n    pass\n", "failing test"),
        ("src/app.py", "x = 2\n", "fix"),
    ]:
        write(repository, name, text)
        commit(repository, message)
    assert fold(repository, base, 1) == 0
    assert git(repository, "log", "-1", "--format=%B") == "code\n\nfailing test\n\nfix"


def test_a_fold_that_cannot_reach_the_limit_leaves_the_branch(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 1, 1)
    write(repository, PLAN, plan())
    write(repository, "src/mixed.txt", "mixed\n")
    commit(repository, "mixed plan and code")
    write(repository, "src/last.txt", "last\n")
    commit(repository, "last")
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


@pytest.mark.parametrize("prior_problem", [None, "an existing history problem"])
def test_a_fold_that_adds_a_history_problem_is_refused(
    repository: Path, monkeypatch: pytest.MonkeyPatch, prior_problem: str | None
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 4, 2)
    head = git(repository, "rev-parse", "HEAD")

    def rule() -> None:
        if git(repository, "rev-parse", "HEAD") != head:
            raise ValueError("a history rule broke")
        if prior_problem is not None:
            raise ValueError(prior_problem)

    def rules(root: Path, point: str | None) -> list[Callable[[], object]]:
        return [rule]

    monkeypatch.setattr(plan_parent, "history_jobs", rules)
    with pytest.raises(ValueError, match="a history rule broke"):
        fold(repository, base, 2)
    assert git(repository, "rev-parse", "HEAD") == head


def test_a_fold_that_moves_the_regression_replay_parent_is_refused(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixed = "src/cache.rs"
    base = git(repository, "rev-parse", "HEAD")
    branch = git(repository, "branch", "--show-current")
    write(repository, PLAN, FIX_PLAN.format(fixed))
    commit(repository, "plan first")
    write(repository, "src/lib.rs", "#[test]\nfn drops_old() {}\n")
    test = commit(repository, "regression test")
    write(repository, "src/notes.txt", "present before the fix\n")
    notes = commit(repository, "notes")
    write(repository, fixed, "// fix\n")
    fix = commit(repository, "fix")
    round_robin(repository, 2, 2)
    head = git(repository, "rev-parse", "HEAD")

    git(repository, "switch", "-qc", "wrong-parent", test)
    git(repository, "cherry-pick", "--no-commit", notes, fix)
    commit(repository, "fix and notes")
    git(repository, "cherry-pick", f"{fix}..{head}")
    rewritten = git(repository, "rev-parse", "HEAD")
    order_problem(repository, base)
    git(repository, "switch", "-q", branch)

    def built(root: Path, point: str, groups: object) -> str:
        return rewritten

    monkeypatch.setattr(fold_module, "_build", built)
    with pytest.raises(ValueError, match="Regression replay tree"):
        fold(repository, base, 5)
    assert git(repository, "rev-parse", "HEAD") == head


def test_the_command_line_takes_a_base_and_a_max(repository: Path) -> None:
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    round_robin(repository, 4, 2)
    assert fold_command(repository, ["--base", "main", "--max", "2"]) == 0
    assert subjects(repository, "main") == ["step 0", "step 3"]


FIX_PLAN = (
    plan()
    .replace(
        "Same cause: N/A — fixture command, not a fix.",
        "Same cause: the cache keeps an old value.",
    )
    .replace(
        ROW, "- [ ] Regression: old values go → `src/lib.rs::drops_old`, fixing `{}`"
    )
)


@pytest.mark.parametrize("kind", ["Regression", "Pin"])
def test_the_first_row_file_change_of_an_unchanged_plan_stays_alone(
    repository: Path, kind: str
) -> None:
    fixed = "src/cache.rs"
    write(repository, PLAN, FIX_PLAN.format(fixed).replace("Regression:", f"{kind}:"))
    commit(repository, "plan on the base")
    base = git(repository, "rev-parse", "HEAD")
    write(repository, "src/lib.rs", "#[test]\nfn drops_old() {}\n")
    commit(repository, "test")
    before_fix = git(repository, "rev-parse", "HEAD^{tree}")
    write(repository, fixed, "// first change\n")
    commit(repository, "first change")
    after_fix = git(repository, "rev-parse", "HEAD^{tree}")
    write(repository, "src/lib.rs", "#[test]\nfn drops_old() { assert!(true); }\n")
    commit(repository, "test follow-up")
    write(repository, fixed, "// follow-up change\n")
    commit(repository, "code follow-up")
    assert fold(repository, base, 3) == 0
    assert subjects(repository, base) == ["test", "first change", "test follow-up"]
    assert git(repository, "rev-parse", "HEAD~2^{tree}") == before_fix
    assert git(repository, "rev-parse", "HEAD~1^{tree}") == after_fix


def test_an_inline_regression_keeps_the_first_fix_and_its_parent_tree(
    repository: Path,
) -> None:
    fixed = "src/lib.rs"
    write(repository, fixed, "fn tax() -> u32 { 1 }\n")
    commit(repository, "initial code")
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, FIX_PLAN.format(fixed))
    commit(repository, "plan first")
    write(repository, "src/prep.txt", "before the inline test\n")
    commit(repository, "prepare")
    rust_test = "#[test]\nfn drops_old() { assert_eq!(tax(), 2); }\n"
    write(repository, fixed, "fn tax() -> u32 { 1 }\n" + rust_test)
    commit(repository, "inline test")
    after_test = git(repository, "rev-parse", "HEAD^{tree}")
    round_robin(repository, 2, 2)
    before_fix = git(repository, "rev-parse", "HEAD^{tree}")
    write(repository, fixed, "fn tax() -> u32 { 2 }\n" + rust_test)
    commit(repository, "fix")
    order_problem(repository, base)
    assert fold(repository, base, 5) == 0
    order_problem(repository, base)
    assert subjects(repository, base) == [
        "plan first",
        "prepare",
        "inline test",
        "step 0",
        "fix",
    ]
    assert git(repository, "rev-parse", "HEAD~2^{tree}") == after_test
    assert git(repository, "rev-parse", "HEAD~1^{tree}") == before_fix


def test_a_pin_row_keeps_its_first_file_deletion_separate(repository: Path) -> None:
    obsolete = "src/obsolete.rs"
    write(repository, obsolete, "fn old() {}\n")
    write(repository, TEST, "def test_works():\n    pass\n")
    write(
        repository,
        PLAN,
        plan().replace(
            ROW, f"- [ ] Pin: behavior → `{TEST}::test_works` and `{obsolete}`"
        ),
    )
    base = commit(repository, "pin the older code")
    write(repository, "notes.txt", "preparation\n")
    before_deletion = commit(repository, "prepare")
    git(repository, "rm", "--", obsolete)
    deletion = commit(repository, "remove obsolete code")
    round_robin(repository, 2, 2)
    assert fold(repository, base, 3) == 0
    assert subjects(repository, base) == ["prepare", "remove obsolete code", "step 0"]
    assert git(repository, "rev-parse", "HEAD~2^{tree}") == git(
        repository, "rev-parse", f"{before_deletion}^{{tree}}"
    )
    assert git(repository, "rev-parse", "HEAD~1^{tree}") == git(
        repository, "rev-parse", f"{deletion}^{{tree}}"
    )


def test_folding_an_old_plan_draft_does_not_exempt_a_new_fix(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, ".hooks/plan_order.py", 'FORM = "- [ ] Regression:"\n')
    base = commit(repository, "install the Regression rule")
    write(repository, PLAN, plan())
    with monkeypatch.context() as dated:
        dated.setenv("GIT_AUTHOR_DATE", "2001-01-01T00:00:00Z")
        commit(repository, "rebase an old draft")
    write(repository, PLAN, plan().replace("Same cause: N/A", "Same cause: new fault"))
    commit(repository, "record a new fix")
    round_robin(repository, 2, 2)
    with pytest.raises(ValueError, match="Same cause line names a fix"):
        order_problem(repository, base)
    assert fold(repository, base, 3) == 0
    assert subjects(repository, base) == [
        "rebase an old draft",
        "record a new fix",
        "step 0",
    ]
    with pytest.raises(ValueError, match="Same cause line names a fix"):
        order_problem(repository, base)


@pytest.mark.parametrize(
    "subject,path",
    [
        (REPAIR_SUBJECT, "src/installed.txt"),
        (UPDATE_SUBJECT + "a" * 12, SOURCE_FILE),
        ("reworded update", SOURCE_FILE),
        (RECORD_SUBJECT, DEBT_FILE),
    ],
)
def test_an_update_subject_stays_first_in_its_group(
    repository: Path, subject: str, path: str
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, "src/settings.txt", "before update\n")
    commit(repository, "first")
    write(repository, path, "generated contents\n")
    commit(repository, subject)
    update_tree = git(repository, "rev-parse", "HEAD^{tree}")
    round_robin(repository, 2, 2)
    assert fold(repository, base, 3) == 0
    assert subjects(repository, base) == ["first", subject, "step 0"]
    assert git(repository, "rev-parse", "HEAD~1^{tree}") == update_tree


@pytest.mark.parametrize(
    "plan_file,other",
    [
        ("features/réglages/PLAN.md", "src/a.txt"),
        ("features/effort/PLAN.md", "features/effort/verifier.patch"),
    ],
)
def test_only_plan_files_and_their_pictures_count_as_plan_commits(
    repository: Path, plan_file: str, other: str
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, "src/a.txt", "one\n")
    commit(repository, "first")
    write(repository, plan_file, plan())
    commit(repository, "plan")
    write(repository, other, "two\n")
    commit(repository, "second")
    head = git(repository, "rev-parse", "HEAD")
    assert fold(repository, base, 2) == 1
    assert git(repository, "rev-parse", "HEAD") == head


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
