"""A join of landed work from the default branch skips only its unchanged history."""

import subprocess
from pathlib import Path

import pytest
from conftest import commit, git
from plan_order import order_problem
from test_plan_order import (
    FIX,
    GRANTED,
    PLAN,
    PROPOSED,
    REGRESSION,
    ROW,
    SCREEN,
    TEST,
    autonomous_branch,
    fix_plan,
    on_this_machine,
    plan,
    screen_project,
    write,
)

HOTFIX_LINES = 'Hotfix: "tax is wrong, fix only that" — chat, 6 Dec\nFollow-up: None'


def late_hotfix(root: Path, test: str) -> str:
    row = REGRESSION.replace("test_tax", test)
    hotfix = fix_plan(row).replace("Status: Ready", f"Status: Ready\n{HOTFIX_LINES}")
    write(root, PLAN, hotfix)
    commit(root, "plan first")
    write(root, FIX, f"TOTAL = '{test}'\n")
    commit(root, "fix")
    write(root, TEST, f"def {test}():\n    assert True\n")
    return commit(root, "test after the fix")


def default_tip(root: Path, tip: str) -> None:
    git(root, "update-ref", "refs/remotes/origin/main", tip)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")


def develop_beside(root: Path) -> tuple[str, str]:
    default = git(root, "rev-parse", "--abbrev-ref", "HEAD")
    git(root, "switch", "-qc", "develop")
    write(root, "src/develop.py", "z = 0\n")
    develop = commit(root, "develop work")
    git(root, "switch", "-q", default)
    return default, develop


def join(root: Path, default: str, develop: str) -> None:
    git(root, "switch", "-qc", "join", develop)
    git(root, "merge", "-q", "--no-ff", default, "-m", "Join the default branch")


@pytest.mark.parametrize("landed", [True, False])
def test_a_join_does_not_judge_the_history_of_a_hotfix_the_default_branch_holds(
    repository: Path, landed: bool
) -> None:
    start = git(repository, "rev-parse", "HEAD")
    default, develop = develop_beside(repository)
    tip = late_hotfix(repository, "test_tax")
    default_tip(repository, tip if landed else start)
    join(repository, default, develop)
    if landed:
        order_problem(repository, develop)
    else:
        with pytest.raises(ValueError, match="regression first"):
            order_problem(repository, develop)


def landed_changes(root: Path, kind: str) -> str:
    """Two changes that landed on the default branch one after the other, each in order in its own pull request; `kind` is the finding that the joined range gives."""
    if kind == "regression first":
        write(root, FIX, "TOTAL = 1\n")
        commit(root, "an earlier landed change of the same file")
        write(root, PLAN, fix_plan())
        commit(root, "plan first")
        write(root, TEST, "def test_tax():\n    assert True\n")
        commit(root, "failing test")
        write(root, FIX, "TOTAL = 2\n")
        return commit(root, "fix")
    write(root, TEST, "def test_works():\n    assert True\n")
    commit(root, "an earlier landed change adds the test")
    write(root, PLAN, plan())
    return commit(root, "a later plan names that test")


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize("kind", ["regression first", "plan first"])
@pytest.mark.parametrize("landed", [True, False])
def test_a_join_does_not_judge_the_history_of_an_ordinary_plan_the_default_branch_holds(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    landed: bool,
    kind: str,
    push: str,
) -> None:
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    start = git(repository, "rev-parse", "HEAD")
    default, develop = develop_beside(repository)
    tip = landed_changes(repository, kind)
    default_tip(repository, tip if landed else start)
    join(repository, default, develop)
    if landed:
        order_problem(repository, develop)
    else:
        with pytest.raises(ValueError, match=kind):
            order_problem(repository, develop)


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize("where", ["a new plan", "the landed plan"])
def test_own_late_work_after_a_join_of_an_ordinary_plan_is_still_judged(
    repository: Path, monkeypatch: pytest.MonkeyPatch, where: str, push: str
) -> None:
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    default, develop = develop_beside(repository)
    default_tip(repository, landed_changes(repository, "regression first"))
    join(repository, default, develop)
    row = REGRESSION.replace("test_tax", "test_rounding")
    name = "features/own/PLAN.md" if where == "a new plan" else PLAN
    text = fix_plan(row if where == "a new plan" else f"{REGRESSION}\n{row}")
    write(repository, name, text)
    commit(repository, "own plan row")
    write(repository, FIX, "TOTAL = 3\n")
    commit(repository, "own fix")
    tests = (repository / TEST).read_text()
    write(repository, TEST, f"{tests}def test_rounding():\n    assert True\n")
    commit(repository, "own test after the fix")
    with pytest.raises(ValueError, match="regression first.*test_rounding") as found:
        order_problem(repository, develop)
    assert "test_tax" not in str(found.value)


def older_plan_in_develop(
    root: Path, monkeypatch: pytest.MonkeyPatch, kind: str
) -> tuple[str, str]:
    """Develop holds an older version of a plan from an earlier join; since then the default branch changed that plan in pull requests of its own. `kind` is the finding that the joined range gives."""
    write(root, FIX, "TOTAL = 0\n")
    if kind == "plan first":
        draft = plan().replace("Status: Ready", "Status: Draft")
        write(root, PLAN, draft.replace(ROW, "- [ ] [TODO: Observable behavior]"))
        commit(root, "a draft plan for later work")
        default, develop = develop_beside(root)
        landed_changes(root, kind)
        return default, develop
    with monkeypatch.context() as dated:
        for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
            dated.setenv(name, "2001-01-01T00:00:00Z")
        write(root, PLAN, fix_plan(""))
        commit(root, "a fix plan from before the Regression rule")
    write(root, ".hooks/plan_order.py", 'FORM = "- [ ] Regression:"\n')
    commit(root, "install the Regression rule")
    default, develop = develop_beside(root)
    complete = fix_plan("").replace("Status: Ready", "Status: Complete")
    write(root, PLAN, complete)
    commit(root, "complete the old fix plan")
    write(root, FIX, "TOTAL = 1\n")
    commit(root, "an earlier landed change of the same file")
    write(root, "features/tax/PLAN.md", fix_plan())
    commit(root, "a new fix plan first")
    write(root, TEST, "def test_tax():\n    assert True\n")
    commit(root, "failing test")
    write(root, FIX, "TOTAL = 2\n")
    commit(root, "fix")
    return default, develop


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize("kind", ["regression first", "plan first"])
def test_a_join_does_not_judge_a_landed_plan_that_the_branch_point_holds_in_an_older_version(
    repository: Path, monkeypatch: pytest.MonkeyPatch, kind: str, push: str
) -> None:
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    start = git(repository, "rev-parse", "HEAD")
    default, develop = older_plan_in_develop(repository, monkeypatch, kind)
    tip = git(repository, "rev-parse", "HEAD")
    default_tip(repository, start)
    join(repository, default, develop)
    with pytest.raises(ValueError, match=kind):
        order_problem(repository, develop)
    default_tip(repository, tip)
    order_problem(repository, develop)


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize("kind", ["regression first", "plan first"])
def test_own_late_work_beside_a_landed_plan_of_an_older_version_is_still_judged(
    repository: Path, monkeypatch: pytest.MonkeyPatch, kind: str, push: str
) -> None:
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    default, develop = older_plan_in_develop(repository, monkeypatch, kind)
    default_tip(repository, git(repository, "rev-parse", "HEAD"))
    join(repository, default, develop)
    write(repository, FIX, "TOTAL = 3\n")
    commit(repository, "own fix")
    tests = (repository / TEST).read_text()
    write(repository, TEST, f"{tests}def test_rounding():\n    assert True\n")
    commit(repository, "own test after the fix")
    row = REGRESSION.replace("test_tax", "test_rounding")
    write(repository, "features/own/PLAN.md", fix_plan(row))
    commit(repository, "own plan last")
    with pytest.raises(ValueError, match="test_rounding") as found:
        order_problem(repository, develop)
    assert PLAN not in str(found.value)


def landed_with_no_plan(root: Path, name: str, before: str, after: str) -> str:
    """The default branch lands an edit with no plan, then an ordinary plan with no mock; each pull request passes alone. Returns the commit that develop holds."""
    if before:
        write(root, name, before)
    screen_project(root)
    default, develop = develop_beside(root)
    write(root, name, after)
    commit(root, "a landed edit with no plan")
    write(root, PLAN, plan())
    commit(root, "a later plan")
    write(root, TEST, "def test_works():\n    assert True\n")
    commit(root, "the test of the later plan")
    default_tip(root, git(root, "rev-parse", "HEAD"))
    join(root, default, develop)
    return develop


PAGE = "export const Page = () => <main>{}</main>;\n"


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize(
    ("name", "before", "after", "finding"),
    [
        (SCREEN, PAGE.format("Hi"), PAGE.format("Hello"), "mock first"),
        ("lib/OrderScreen.tsx", "", PAGE.format("Hi"), "no plan row names"),
    ],
    ids=["a screen edit", "a new screen"],
)
def test_a_join_does_not_judge_a_landed_screen_change_that_had_no_plan(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    before: str,
    after: str,
    finding: str,
    push: str,
) -> None:
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    start = git(repository, "rev-parse", "HEAD")
    develop = landed_with_no_plan(repository, name, before, after)
    order_problem(repository, develop)
    default_tip(repository, start)
    with pytest.raises(ValueError, match=finding):
        order_problem(repository, develop)


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize(
    ("name", "finding"),
    [("src/own.tsx", "mock first"), ("lib/OwnScreen.tsx", "no plan row names")],
)
def test_own_screen_change_after_a_join_is_still_judged(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    finding: str,
    push: str,
) -> None:
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    develop = landed_with_no_plan(
        repository, SCREEN, PAGE.format("Hi"), PAGE.format("Hello")
    )
    write(repository, name, PAGE.format("Own"))
    commit(repository, "own screen")
    with pytest.raises(ValueError, match=f"{finding}.*{name}") as found:
        order_problem(repository, develop)
    assert SCREEN not in str(found.value)


@pytest.mark.parametrize("push", ["refs/heads/join", ""])
@pytest.mark.parametrize("then", ["nothing", "a ticked row", "an own late plan"])
def test_own_test_after_a_landed_plan_that_names_it_is_judged_against_the_landed_rows(
    repository: Path, monkeypatch: pytest.MonkeyPatch, then: str, push: str
) -> None:
    """The default branch landed a test and then an open plan that names it and a test still to be written."""
    monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    default, develop = develop_beside(repository)
    first = "def test_works():\n    assert True\n"
    own = f"{first}def test_next():\n    assert True\n"
    write(repository, TEST, first)
    commit(repository, "a landed test")
    row = f"- [ ] The next part works → `{TEST}::test_next`"
    late = then == "an own late plan"
    text = plan() if late else plan().replace(ROW, f"{ROW}\n{row}")
    write(repository, PLAN, text)
    default_tip(repository, commit(repository, "an open plan"))
    join(repository, default, develop)
    write(repository, TEST, own)
    commit(repository, "own test")
    if late:
        write(repository, "features/own/PLAN.md", plan().replace(ROW, row))
        commit(repository, "own plan after its test")
        with pytest.raises(ValueError, match="own/PLAN.md: plan first.*test_next"):
            order_problem(repository, develop)
        return
    if then == "a ticked row":
        write(repository, PLAN, text.replace(row, row.replace("[ ]", "[x]")))
        commit(repository, "tick the row")
    order_problem(repository, develop)


@pytest.mark.parametrize("merges_main", [False, True])
def test_a_backport_that_copies_a_landed_hotfix_plan_is_still_judged(
    repository: Path, merges_main: bool
) -> None:
    default, develop = develop_beside(repository)
    tip = late_hotfix(repository, "test_tax")
    default_tip(repository, tip)
    hotfix_text = (repository / PLAN).read_text()
    git(repository, "switch", "-qc", "backport", develop)
    write(repository, FIX, "TOTAL = 'test_tax'\n")
    commit(repository, "backport fix")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    commit(repository, "backport test after fix")
    write(repository, PLAN, hotfix_text)
    commit(repository, "copy landed hotfix plan")
    if merges_main:
        git(repository, "merge", "-q", "--no-ff", default, "-m", "Merge main")
    with pytest.raises(ValueError, match="regression first"):
        order_problem(repository, develop)


@pytest.mark.parametrize("new_mock", [False, True])
def test_a_join_needs_no_records_here_for_a_landed_autonomous_hotfix_mock(
    repository: Path, monkeypatch: pytest.MonkeyPatch, new_mock: bool
) -> None:
    on_this_machine(monkeypatch)
    default, develop = develop_beside(repository)
    autonomous_branch(repository)
    hotfix = plan(PROPOSED, GRANTED).replace(
        "Status: Ready", f"Status: Ready\n{HOTFIX_LINES}"
    )
    write(repository, PLAN, hotfix)
    default_tip(repository, commit(repository, "the hotfix plan"))
    join(repository, default, develop)
    if not new_mock:
        order_problem(repository, develop)
        return
    write(repository, "previews/later.png", "later png bytes")
    write(repository, PLAN, hotfix.replace("previews/after.png", "previews/later.png"))
    commit(repository, "a new mock under the landed plan")
    with pytest.raises(ValueError, match="previews/later.png.*`look`"):
        order_problem(repository, develop)


@pytest.mark.parametrize("late_followup", [False, True])
def test_a_followup_editing_a_shared_test_file_keeps_a_landed_mock_exemption(
    repository: Path, monkeypatch: pytest.MonkeyPatch, late_followup: bool
) -> None:
    on_this_machine(monkeypatch)
    default, develop = develop_beside(repository)
    autonomous_branch(repository)
    hotfix = plan(PROPOSED, GRANTED).replace(
        "Status: Ready", f"Status: Ready\n{HOTFIX_LINES}"
    )
    write(repository, PLAN, hotfix)
    commit(repository, "the hotfix plan")
    write(repository, TEST, "def test_works():\n    assert True\n")
    default_tip(repository, commit(repository, "the hotfix test"))
    join(repository, default, develop)
    followup = "features/followup/PLAN.md"
    followup_plan = plan().replace(
        ROW, f"{ROW}\n- [ ] Follow-up → `{TEST}::test_followup`"
    )
    shared = (repository / TEST).read_text() + "def test_followup():\n    assert True\n"
    if late_followup:
        write(repository, TEST, shared)
        commit(repository, "followup test before plan")
        write(repository, followup, followup_plan)
        commit(repository, "followup plan after test")
        with pytest.raises(ValueError, match="plan first.*test_followup"):
            order_problem(repository, develop)
    else:
        write(repository, followup, followup_plan)
        commit(repository, "followup plan first")
        write(repository, TEST, shared)
        commit(repository, "followup test in shared file")
        order_problem(repository, develop)


@pytest.mark.parametrize("late_fix", [False, True])
def test_a_followup_fixing_the_same_file_after_a_join_is_judged_on_its_own_commits(
    repository: Path, late_fix: bool
) -> None:
    default, develop = develop_beside(repository)
    default_tip(repository, late_hotfix(repository, "test_tax"))
    join(repository, default, develop)
    git(repository, "switch", "-q", default)
    write(repository, "src/later.py", "LATER = 1\n")
    default_tip(repository, commit(repository, "newer unrelated hotfix on main"))
    git(repository, "switch", "-q", "join")
    followup = "features/followup/PLAN.md"
    write(
        repository,
        followup,
        fix_plan(REGRESSION.replace("test_tax", "test_rounding")),
    )
    commit(repository, "followup plan first")
    shared = (repository / TEST).read_text() + "def test_rounding():\n    assert True\n"
    if late_fix:
        write(repository, FIX, "TOTAL = 'rounding'\n")
        commit(repository, "followup fix before test")
        write(repository, TEST, shared)
        commit(repository, "followup test after fix")
        with pytest.raises(ValueError, match="regression first.*test_rounding"):
            order_problem(repository, develop)
    else:
        write(repository, TEST, shared)
        commit(repository, "followup failing test")
        write(repository, FIX, "TOTAL = 'rounding'\n")
        commit(repository, "followup fix")
        order_problem(repository, develop)


def test_an_ordinary_late_test_branch_skips_hotfix_git_lookups(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import forge
    import plan_hotfix
    import plans

    calls: list[object] = []

    def fail_if_called(*args: object) -> None:
        calls.append(args)
        raise AssertionError("hotfix git lookup should not run without a hotfix plan")

    monkeypatch.setattr(plans, "held_text", fail_if_called)
    monkeypatch.setattr(forge, "release_branch", fail_if_called)
    monkeypatch.setattr(plan_hotfix, "unlanded_commits", fail_if_called)
    base = git(repository, "rev-parse", "HEAD")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "fix before test")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    write(repository, PLAN, fix_plan())
    commit(repository, "plan and test after fix")
    with pytest.raises(ValueError, match="regression first"):
        order_problem(repository, base)
    assert calls == []


@pytest.mark.parametrize("picked_up", ["at the branch point", "by a merge"])
@pytest.mark.parametrize("late", [True, False])
def test_a_later_fix_under_a_landed_hotfix_plan_is_still_judged(
    repository: Path, picked_up: str, late: bool
) -> None:
    default, develop = develop_beside(repository)
    tip = late_hotfix(repository, "test_tax")
    default_tip(repository, tip)
    point = tip
    if picked_up == "by a merge":
        join(repository, default, develop)
        point = develop
    if late:
        late_hotfix(repository, "test_rounding")
        with pytest.raises(
            ValueError, match=f"regression first — `{TEST}::test_rounding`"
        ):
            order_problem(repository, point)
        return
    row = REGRESSION.replace("test_tax", "test_rounding")
    write(
        repository,
        PLAN,
        (repository / PLAN).read_text().replace(REGRESSION, f"{REGRESSION}\n{row}"),
    )
    commit(repository, "followup row in landed hotfix plan")
    write(
        repository,
        TEST,
        (repository / TEST).read_text() + "def test_rounding():\n    assert True\n",
    )
    commit(repository, "followup failing test")
    write(repository, FIX, "TOTAL = 'test_rounding'\n")
    commit(repository, "followup fix")
    order_problem(repository, point)


def test_a_mock_retry_still_catches_a_late_same_named_followup_regression_test(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    default, develop = develop_beside(repository)
    autonomous_branch(repository)
    hotfix = (
        plan(PROPOSED, GRANTED)
        .replace("Status: Ready", f"Status: Ready\n{HOTFIX_LINES}")
        .replace("test_works", "test_tax")
    )
    write(repository, PLAN, hotfix)
    commit(repository, "the hotfix plan")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    default_tip(repository, commit(repository, "the hotfix test"))
    join(repository, default, develop)
    followup = "features/followup/PLAN.md"
    write(repository, followup, fix_plan())
    commit(repository, "followup plan first")
    write(repository, FIX, "TOTAL = 2\n")
    commit(repository, "followup fix before test")
    write(
        repository,
        TEST,
        (repository / TEST).read_text()
        + "class TestFollowup:\n    def test_tax(self):\n        assert True\n",
    )
    commit(repository, "followup same-named test after fix")
    with pytest.raises(ValueError, match="regression first.*test_tax"):
        order_problem(repository, develop)


def test_an_unmerged_hotfix_branch_skips_rev_list_when_merge_base_matches_point(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_hotfix

    point = git(repository, "rev-parse", "HEAD")
    git(repository, "switch", "-qc", "other")
    write(repository, "src/later.py", "LATER = 1\n")
    default_tip(repository, commit(repository, "newer main commit"))
    git(repository, "switch", "-q", "-")
    late_hotfix(repository, "test_tax")
    seen: list[list[str]] = []

    class SpySubprocess:
        def run(
            self,
            cmd: list[str],
            *,
            cwd: Path,
            capture_output: bool,
            text: bool,
            check: bool,
        ) -> subprocess.CompletedProcess[str]:
            seen.append(cmd)
            return subprocess.run(
                cmd, cwd=cwd, capture_output=capture_output, text=text, check=check
            )

    monkeypatch.setattr(plan_hotfix, "subprocess", SpySubprocess())
    with pytest.raises(ValueError, match="regression first"):
        order_problem(repository, point)
    assert not any("rev-list" in cmd for cmd in seen)
