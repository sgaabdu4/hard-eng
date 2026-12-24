"""`fold` joins a branch's commits under the commit limit, keeps the tree, the plan order and the review records."""

import json
import os
import re
from collections.abc import Callable
from contextlib import suppress
from pathlib import Path

import fold as fold_module
import plan_hotfix
import plan_order
import plan_order_full
import plan_parent
import plans
import pytest
import ship_record
from challenge import earlier_reviews, shipping_note, store
from conftest import commit, git
from fold import fold, fold_command
from gate_config import DEBT_FILE, SOURCE_FILE
from look_branch import branch_heads
from look_records import records_for
from plan_order import order_problem
from project_files import UPDATE_SUBJECT
from test_look import (
    full_plan,
    good_answer,
    install_agent,
    look_project,
    make_images,
    run_look,
)
from test_plan_order import PLAN, ROW, TEST, plan, write
from update_pr import RECORD_SUBJECT
from update_runner import REPAIR_SUBJECT

project = pytest.fixture(look_project)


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
    assert "to --max 2: no commit can join" in out and "PR of their own" in out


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

    def rules(root: Path, point: str, judged: str) -> list[Callable[[], object]]:
        def rule() -> None:
            if judged != head:
                raise ValueError("a history rule broke")
            if prior_problem is not None:
                raise ValueError(prior_problem)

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


def cite(root: Path, *ids: str) -> None:
    write(root, PLAN, plan() + f"\nCommits: {', '.join(ids)}.\n")


def code(root: Path, name: str, message: str) -> str:
    write(root, f"src/{name}.txt", f"{name}\n")
    return commit(root, message)


def cited_branch(root: Path, *names: str) -> tuple[str, str, str]:
    base = git(root, "rev-parse", "HEAD")
    write(root, PLAN, plan())
    commit(root, "plan first")
    commits = [code(root, name, name) for name in names]
    cite(root, commits[0][:9])
    return base, commits[0], commit(root, "plan cites")


def regression_plan(*rows: tuple[str, str]) -> str:
    lines = "\n".join(
        f"- [ ] Regression: case {number} → `{test}`, fixing `{fixed}`"
        for number, (test, fixed) in enumerate(rows)
    )
    cause = "Same cause: the old value stays."
    return (
        plan()
        .replace("Same cause: N/A — fixture command, not a fix.", cause)
        .replace(ROW, lines)
    )


def planned_steps(root: Path, text: str, *steps: tuple[str, str]) -> str:
    base = git(root, "rev-parse", "HEAD")
    write(root, PLAN, text)
    commit(root, "plan first")
    for number, (name, content) in enumerate(steps):
        write(root, name, content)
        commit(root, f"s{number}")
    order_problem(root, base)
    return base


def test_a_fold_keeps_a_python_test_add_where_the_single_commits_show_it(
    repository: Path,
) -> None:
    zero = "def test_0():\n    assert True\n"
    both = zero + "\n\ndef test_1():\n    assert True\n"
    base = planned_steps(
        repository,
        regression_plan(
            (f"{TEST}::test_0", "src/fix0.py"), (f"{TEST}::test_1", "src/fix1.py")
        ),
        ("src/c.py", "c = 1\n"),
        ("src/d.py", "d = 1\n"),
        (TEST, zero + ")\n"),
        ("src/fix0.py", "x = 1\n"),
        (TEST, zero),
        (TEST, zero.replace("True", "1 == 1")),
        (TEST, both),
        ("src/fix1.py", "x = 1\n"),
        (TEST, both + "# done\n"),
        ("src/a.py", "a = 1\n"),
        ("src/b.py", "b = 1\n"),
    )
    assert fold(repository, base, 10) == 0
    order_problem(repository, base)
    assert subjects(repository, base) == [
        "plan first",
        *("s0", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s10"),
    ]


def rust_branch(root: Path) -> str:
    rust = "tests/t.rs"
    write(root, rust, "// works\n")
    commit(root, "comment on the base")
    return planned_steps(
        root,
        regression_plan((f"{rust}::works", "src/a.rs")),
        ("src/a.rs", "fn a() {}\n"),
        (rust, "use works;\n"),
        (rust, "// works\nfn works() {}\n"),
        (rust, "// works\n// done\n"),
    )


def test_a_fold_keeps_a_rust_test_add_where_the_single_commits_show_it(
    repository: Path,
) -> None:
    base = rust_branch(repository)
    assert fold(repository, base, 4) == 0
    order_problem(repository, base)
    assert subjects(repository, base) == ["plan first", "s0", "s1", "s2"]


def test_a_fold_looks_past_a_step_that_moves_a_test_add(repository: Path) -> None:
    base = rust_branch(repository)
    assert fold(repository, base, 3) == 0
    order_problem(repository, base)
    assert subjects(repository, base) == ["plan first", "s0", "s1"]


def test_a_fold_keeps_the_clean_look_and_review(tmp_path: Path, project: Path) -> None:
    git(project, "branch", "-M", "main")
    base = git(project, "rev-parse", "HEAD")
    git(project, "switch", "-qc", "work")
    board = "features/kpi-board/PLAN.md"
    write(project, ".gitignore", ".hard-eng/\n")
    write(project, board, full_plan("A KPI board with one card."))
    commit(project, "inputs")
    for name in ("one", "two", "three"):
        code(project, name, name)
    old = git(project, "rev-parse", "HEAD")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images, extra=["--plan", board])
    run_look(project, "claude", images, extra=["--plan", board])
    output = project / ".hard-eng/review.txt"
    output.write_text("no findings\n")
    record = store(project, old).with_suffix(".json")
    record.parent.mkdir(parents=True, exist_ok=True)
    review = {"reviewer": "codex", "revision": old, "covers": base}
    review.update(outcome="clean", output=str(output))
    record.write_text(json.dumps(review))
    asked = (tmp_path / "claude.log").read_text()
    assert fold(project, "main", 3) == 0
    new = git(project, "rev-parse", "HEAD")
    assert new != old
    looks = records_for(project, new)
    assert [(r["outcome"], r["carried_from"]) for r in looks] == [("clean", old)]
    note = shipping_note(project, new, verdict=(False, "a big change"))
    assert note is not None and note.endswith(": clean")
    assert (tmp_path / "claude.log").read_text() == asked


@pytest.mark.parametrize("named", [True, False], ids=["a base", "no base"])
def test_the_printed_max_of_a_refused_fold_works(
    repository: Path, capsys: pytest.CaptureFixture[str], named: bool
) -> None:
    git(repository, "branch", "-M", "main")
    base = git(repository, "rev-parse", "HEAD")
    git(repository, "switch", "-qc", "work")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    for name in ("one", "two", "three"):
        code(repository, name, name)
    write(repository, PLAN, plan() + "\n")
    head = commit(repository, "plan last")
    assert fold(repository, base if named else None, 2) == 1
    assert git(repository, "rev-parse", "HEAD") == head
    out = capsys.readouterr().out
    assert "cannot bring the 5 commits to --max 2:" in out and "PR of their own" in out
    step = re.search(r"Run `python3 \.hooks/hard-eng\.py fold ([^`]+)`, or move", out)
    assert step is not None
    asked = ["--base", base] if named else []
    assert step[1].split() == [*asked, "--max", "3"]
    assert fold_command(repository, step[1].split()) == 0
    assert len(subjects(repository, base)) == 3


def test_a_refusal_below_one_commit_says_what_a_join_leaves(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    round_robin(repository, 2, 2)
    assert fold(repository, base, 0) == 1
    assert "--max 0: fold keeps at least one commit. Run" in capsys.readouterr().out


def test_a_refused_fold_that_can_join_nothing_prints_no_max_step(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    code(repository, "one", "one")
    write(repository, PLAN, plan() + "\n")
    commit(repository, "plan last")
    assert fold(repository, base, 2) == 1
    out = capsys.readouterr().out
    assert (
        "bring the 3 commits to --max 2: no commit can join the commit before it" in out
    )
    assert "fold --" not in out
    assert "Move the oldest finished commits to a PR of their own." in out


RUST_PIN = (
    "- [ ] Pin: old behavior → `tests/t.rs::works`, and `src/a.rs`",
    (PLAN, ""),
    ("src/a.rs", "fn a() {}\n"),
    ("tests/t.rs", "use works;\n"),
    ("tests/t.rs", "// works\nfn works() {}\n"),
)
RUST_PLAN_FIRST = (
    "- [ ] The app works → `tests/t.rs::works`",
    ("tests/t.rs", "use works;\n"),
    ("tests/t.rs", "// works\nfn works() {}\n"),
    (PLAN, ""),
    ("src/a.txt", "a\n"),
    ("src/b.txt", "b\n"),
)


@pytest.mark.parametrize("case", [RUST_PIN, RUST_PLAN_FIRST], ids=["pin", "plan-first"])
def test_a_refused_fold_prints_no_step_that_would_fail(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    case: tuple[str | tuple[str, str], ...],
) -> None:
    row, *steps = case
    assert isinstance(row, str)
    write(repository, "tests/t.rs", "// works\n")
    base = commit(repository, "comment on the base")
    for number, (name, content) in enumerate(steps):
        write(repository, name, content or plan().replace(ROW, row))
        commit(repository, f"s{number}")
    order_problem(repository, base)
    head = git(repository, "rev-parse", "HEAD")
    assert fold(repository, base, 2) == 1
    assert git(repository, "rev-parse", "HEAD") == head
    out = capsys.readouterr().out
    if step := re.search(r"Run `python3 \.hooks/hard-eng\.py fold ([^`]+)`", out):
        assert fold_command(repository, step[1].split()) == 0
    assert step is None and "Move the oldest finished commits to a PR" in out
    assert "only to" not in out
    assert f"cannot bring the {len(steps)} commits to --max 2:" in out


def repository_state(root: Path) -> dict[str, bytes]:
    meta = root / ".git"
    held = {
        path.relative_to(meta).as_posix(): path.read_bytes()
        for path in meta.rglob("*")
        if path.is_file() and path.relative_to(meta).parts[0] != "objects"
    }
    held["the plan file"] = (root / PLAN).read_bytes()
    return held


@pytest.mark.parametrize(
    "fault",
    ["", "_history_state"],
    ids=["no fault", "the check fails"],
)
def test_a_refused_fold_writes_no_ref_index_or_plan_file(
    repository: Path, monkeypatch: pytest.MonkeyPatch, fault: str
) -> None:
    base, _, _ = cited_branch(repository, "one", "two", "three")
    for path in repository.rglob("*"):
        if path.is_file() and ".git" not in path.parts:
            os.utime(path, (1_000_000_000, 1_000_000_000))
    git(repository, "update-index", "--refresh")
    if fault:
        real: Callable[..., object] = getattr(fold_module, fault)
        calls: list[object] = []

        def failing(*args: object) -> object:
            calls.append(args)
            if len(calls) == 2:
                raise OSError("the second call fails")
            return real(*args)

        monkeypatch.setattr(fold_module, fault, failing)
    before = repository_state(repository)
    with suppress(OSError, ValueError):
        assert fold(repository, base, 2) == 1
    assert repository_state(repository) == before


def test_a_refused_fold_asks_no_join_question_twice(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _, _ = cited_branch(repository, "one", "two", "three")
    asked: list[tuple[tuple[str, ...], ...]] = []
    real: Callable[..., bool] = fold_module._moves

    def counted(*args: list[fold_module.Change]) -> bool:
        asked.append(tuple(tuple(c.sha for c in part) for part in args[-2:]))
        return real(*args)

    monkeypatch.setattr(fold_module, "_moves", counted)
    assert fold(repository, base, 2) == 1
    assert asked and len(asked) == len(set(asked))


def unnamed_commit(root: Path, changes: dict[str, str]) -> str:
    """A commit with `changes` that no branch names; the work tree stays."""
    branch = git(root, "branch", "--show-current")
    git(root, "switch", "-qc", "unnamed")
    for name, text in changes.items():
        write(root, name, text)
    sha = commit(root, "unnamed")
    git(root, "switch", "-q", branch)
    git(root, "branch", "-qD", "unnamed")
    return sha


def test_the_history_rules_judge_a_commit_that_no_branch_names(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    write(repository, "src/a.py", "x = 1\n")
    commit(repository, "code")
    write(repository, TEST, "def test_works():\n    pass\n")
    commit(repository, "test")
    text = regression_plan((f"{TEST}::test_works", "src/a.py"))
    judged = unnamed_commit(repository, {PLAN: text})
    plan_order_full.full_order_problem(repository, base)
    with pytest.raises(ValueError, match="regression first"):
        plan_order_full.full_order_problem(repository, base, judged)
    assert plans.judged_text(repository, PLAN, judged) == text
    assert plans.judged_text(repository, PLAN) == plan()


def test_each_history_reader_reads_the_commit_it_is_given(repository: Path) -> None:
    write(repository, "src/a.py", "x = 1\n")
    base = commit(repository, "base file")
    write(repository, PLAN, plan())
    held = commit(repository, "plan first")
    git(repository, "update-ref", "refs/remotes/origin/main", held)
    git(
        repository,
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    )
    later = regression_plan(("tests/test_app.py::test_works", "src/b.py"))
    judged = unnamed_commit(
        repository,
        {
            "src/b.py": "x = 1\n",
            "src/a.py": "",
            "features/later/PLAN.md": plan(),
            PLAN: later,
        },
    )
    assert plan_order.read_history(repository, base, {"src/b.py"}) == []
    assert len(plan_order.read_history(repository, base, {"src/b.py"}, judged)) == 1
    assert plan_order._commit_date(repository, "src/b.py") == ""
    assert plan_order._commit_date(repository, "src/b.py", head=judged)
    assert plan_order._moved(repository, base) == set()
    cause = plan_order._regression_history(repository, {PLAN})[1][PLAN][1]
    assert cause.startswith("N/A")
    cause = plan_order._regression_history(repository, {PLAN}, judged)[1][PLAN][1]
    assert cause == "the old value stays."
    assert plan_hotfix.stacked_start(repository, base, {PLAN}) is None
    assert plan_hotfix.stacked_start(repository, base, {PLAN}, judged) == judged
    assert plan_hotfix.unlanded_commits(repository, base) == (held, set())
    assert plan_hotfix.unlanded_commits(repository, base, judged) == (held, {judged})
    assert ship_record.unshipped_commits(repository, base, base) == {held}
    assert ship_record.unshipped_commits(repository, base, base, judged) == {
        held,
        judged,
    }


def test_a_fold_keeps_the_fix_of_a_repair_row_apart(repository: Path) -> None:
    fixed = "src/fix.py"
    first, second = (f"{TEST}::test_{number}" for number in (0, 1))
    zero = "def test_0():\n    assert True\n"
    both = zero + "\n\ndef test_1():\n    assert True\n"
    tests = {"name": "tests", "role": "tests", "command": ["pytest"]}
    group = {"name": "app", "path": ".", "language": "python", "checks": [tests]}
    gates = json.dumps({"packages": [group], "shared": []})
    write(repository, "hard-eng.gates.json", gates)
    commit(repository, "gates")
    base = planned_steps(
        repository,
        regression_plan((first, fixed)),
        (TEST, zero),
        (fixed, "a = 1\n"),
        (PLAN, regression_plan((first, fixed), (second, fixed))),
        (TEST, both),
        (fixed, "a = 2\n"),
        ("src/c.py", "c = 1\n"),
        ("src/d.py", "d = 1\n"),
    )
    fold(repository, base, 7)
    assert subjects(repository, base) == [
        "plan first",
        "s0",
        "s1",
        "s2",
        "s3",
        "s4",
        "s5",
    ]
    order_problem(repository, base)
