"""In a branch, a plan's rows come before the tests they name, and an approved mock comes before screen code."""

import json
from pathlib import Path

import pytest
from conftest import commit, git, plan_document
from plan_order import order_problem

PLAN = "features/effort/PLAN.md"
TEST = "tests/test_app.py"
ROW = f"- [ ] The app works → `{TEST}::test_works`"
PROPOSED = "Proposed: ![Proposed](previews/after.png)"
ASKED = 'Mock approval: Human-loop — "yes, build that one" (chat, 6 Dec)'
SCREEN = "src/page.tsx"
GRANTED = 'Mock approval: Autonomous — "build it all without stops" (brief, 6 Dec)'


def write(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


def plan(*ux: str) -> str:
    text = plan_document().replace("Status: Complete", "Status: Ready")
    text = text.replace(
        "- [x] Observe the configured command exit → N/A — fixture plan has no product test.",
        ROW,
    )
    if ux:
        text = text.replace(
            "N/A — fixture commands have no visual interface.",
            "Result: Passed\n" + "\n".join(ux),
        )
    return text


def screen_project(root: Path) -> str:
    write(
        root, "hard-eng.gates.json", json.dumps({"shipping": {"ui_paths": ["src/**"]}})
    )
    return commit(root, "screen files")


def test_a_plan_written_after_its_test_fails(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "code first")
    write(repository, PLAN, plan())
    commit(repository, "plan after")
    with pytest.raises(ValueError, match=f"{PLAN}: plan first .*{TEST}::test_works"):
        order_problem(repository, base)


def test_a_plan_committed_before_its_test_passes(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "code")
    order_problem(repository, base)


def test_a_plan_in_the_same_commit_as_its_test_fails(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "plan and code together")
    with pytest.raises(ValueError, match="plan first"):
        order_problem(repository, base)


def test_a_copied_template_row_is_not_an_acceptance_row(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan().replace(ROW, "- [ ] [TODO: Observable behavior]"))
    commit(repository, "bare template")
    write(repository, PLAN, plan())
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "rows and code together")
    with pytest.raises(ValueError, match="plan first"):
        order_problem(repository, base)


def test_a_row_added_after_its_test_passes_when_the_plan_came_first(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    write(
        repository,
        TEST,
        "def test_works():\n    pass\n\n\ndef test_more():\n    pass\n",
    )
    commit(repository, "code")
    write(
        repository,
        PLAN,
        plan().replace(ROW, f"{ROW}\n- [ ] More → `{TEST}::test_more`"),
    )
    commit(repository, "review finding row")
    order_problem(repository, base)


def test_a_later_plan_may_name_a_test_that_an_earlier_plan_added(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "first plan")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "code of the first plan")
    write(repository, "features/later/PLAN.md", plan())
    commit(repository, "a later plan reuses the test as proof")
    order_problem(repository, base)


def test_an_edit_to_the_name_line_of_a_test_that_the_base_holds_passes(
    repository: Path,
) -> None:
    write(repository, TEST, "def test_works():\n    assert True\n")
    base = commit(repository, "old test")
    write(repository, TEST, "def test_works() -> None:\n    assert 1 == 1\n")
    commit(repository, "another change edits the test's name line")
    write(repository, PLAN, plan())
    commit(repository, "plan")
    order_problem(repository, base)


def test_code_written_before_the_installed_update_is_not_judged(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    monkeypatch.setenv("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "old code")
    monkeypatch.delenv("GIT_AUTHOR_DATE")
    write(repository, ".hooks/hard-eng-source.json", "{}\n")
    commit(repository, "Hard Eng update")
    write(repository, PLAN, plan())
    commit(repository, "plan")
    order_problem(repository, base)


def test_the_source_repository_judges_only_code_written_after_the_rule_landed(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    monkeypatch.setenv("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
    write(repository, PLAN, plan())
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "old plan and code together")
    monkeypatch.delenv("GIT_AUTHOR_DATE")
    write(repository, ".hooks/plan_order.py", "RULE = 1\n")
    commit(repository, "the rule lands")
    order_problem(repository, base)
    write(
        repository, "features/later/PLAN.md", plan().replace("test_works", "test_new")
    )
    write(
        repository, TEST, "def test_works():\n    pass\n\n\ndef test_new():\n    pass\n"
    )
    commit(repository, "new plan and code together")
    with pytest.raises(ValueError, match="features/later/PLAN.md: plan first"):
        order_problem(repository, base)


def test_a_later_update_does_not_move_the_grace_date(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, ".hooks/plan_order.py", "RULE = 1\n")
    write(repository, ".hooks/hard-eng-source.json", '{"revision": "one"}\n')
    base = commit(repository, "the update that brings the rule")
    monkeypatch.setenv("GIT_AUTHOR_DATE", "2099-01-01T00:00:00Z")
    write(repository, PLAN, plan())
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "plan and code together while the rule is in force")
    monkeypatch.delenv("GIT_AUTHOR_DATE")
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2099-06-01T00:00:00Z")
    write(repository, ".hooks/hard-eng-source.json", '{"revision": "two"}\n')
    commit(repository, "a later update")
    with pytest.raises(ValueError, match="plan first"):
        order_problem(repository, base)


def test_screen_code_before_the_mock_fails(repository: Path) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan())
    commit(repository, "plan without mock")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen")
    write(repository, PLAN, plan(PROPOSED, ASKED))
    commit(repository, "mock after")
    with pytest.raises(ValueError, match=f"mock first .*{SCREEN}") as found:
        order_problem(repository, base)
    for line in (
        "`Proposed: ![Proposed](<image path>)`",
        '`Mock approval: Human-loop — "<the person\'s answer, word for word>" (<place>)`',
        '`Mock approval: Autonomous — "<the user\'s words that grant autonomous work>" (<place>)`',
    ):
        assert line in str(found.value)


def test_screen_code_after_an_approved_mock_passes(repository: Path) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan(PROPOSED, ASKED))
    commit(repository, "plan with mock")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen")
    order_problem(repository, base)


def test_a_mock_with_no_quoted_answer_fails(repository: Path) -> None:
    base = screen_project(repository)
    unquoted = "Mock approval: Human-loop — I will not wait unless they object"
    write(repository, PLAN, plan(PROPOSED, unquoted))
    commit(repository, "plan with unanswered mock")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen")
    with pytest.raises(ValueError, match="mock first"):
        order_problem(repository, base)


@pytest.mark.parametrize(
    ("proposed", "approval"),
    [
        (
            "Proposed: ![Proposed](.hard-eng/mock/orders.png)",
            'Mock approval: Human-loop — "<the person\'s answer, word for word>" (<place>)',
        ),
        (
            "Proposed: ![Proposed]([TODO: image path])",
            'Mock approval: Human-loop — "Looks good, go ahead" (chat) [TODO: check]',
        ),
    ],
    ids=["form-copied-from-the-message", "template-placeholders"],
)
def test_a_mock_line_that_still_holds_a_placeholder_fails(
    repository: Path, proposed: str, approval: str
) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan(proposed, approval))
    commit(repository, "plan with a copied mock form")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen")
    with pytest.raises(ValueError, match="mock first"):
        order_problem(repository, base)


def test_a_plan_with_no_mock_cannot_skip_it(repository: Path) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan())
    commit(repository, "plan with N/A design")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen")
    with pytest.raises(ValueError, match="mock first"):
        order_problem(repository, base)


def test_a_change_that_users_cannot_see_needs_no_mock(repository: Path) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan())
    commit(repository, "plan")
    write(repository, "src/total.ts", "export const total = (a: number) => a + 1;\n")
    commit(repository, "logic in a screen folder")
    order_problem(repository, base)


def test_a_plan_that_proves_the_screen_unchanged_needs_no_mock(
    repository: Path,
) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan())
    commit(repository, "plan")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen code that shows the same pixels")
    unchanged = "N/A — unchanged: ![Before](b.png) ![After](a.png) — `/` at rest"
    done = plan().replace("N/A — fixture commands have no visual interface.", unchanged)
    write(repository, PLAN, done)
    commit(repository, "equal captures")
    order_problem(repository, base)


def autonomous_branch(
    root: Path,
    screen: str = SCREEN,
    code: str = "export const Page = () => <main>Hi</main>;\n",
) -> str:
    base = screen_project(root)
    write(root, "previews/after.png", "png bytes")
    write(root, ".gitignore", "previews/\n.hard-eng/\n")
    write(root, PLAN, plan(PROPOSED, GRANTED))
    commit(root, "plan with autonomous mock")
    write(root, screen, code)
    commit(root, "screen")
    return base


def on_this_machine(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("CI", raising=False)


def looked(root: Path, digest: str, *fails: str) -> None:
    images = [
        {"name": "image-1.png", "sha256": digest, "read": True},
        {"name": "image-2.png", "sha256": "0" * 64, "read": True},
    ]
    record = {"outcome": "findings" if fails else "clean", "images": images}
    looks = root / ".git/hard-eng/look"
    looks.mkdir(parents=True, exist_ok=True)
    (looks / "one.json").write_text(json.dumps({**record, "rules": list(fails)}))


def test_an_autonomous_mock_with_no_records_fails(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    base = autonomous_branch(repository)
    with pytest.raises(ValueError, match="previews/after.png.*`look`"):
        order_problem(repository, base)


def test_an_autonomous_mock_with_look_and_measure_records_passes(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import hashlib

    on_this_machine(monkeypatch)
    base = autonomous_branch(repository)
    digest = hashlib.sha256(b"png bytes").hexdigest()
    looked(repository, digest)
    browser = repository / ".hard-eng/browser"
    browser.mkdir(parents=True)
    (browser / "one.json").write_text(
        json.dumps({"image": "after.png", "sha256": digest, "findings": []})
    )
    order_problem(repository, base)


@pytest.mark.parametrize(
    ("screen", "native"),
    [
        ("src/cart.dart", "Widget build(BuildContext context) => const Text('Hi');\n"),
        ("src/Cart.kt", 'fun Cart() { Text("Hi") }\n'),
    ],
)
def test_an_autonomous_mock_of_a_native_screen_needs_only_its_look_record(
    repository: Path, monkeypatch: pytest.MonkeyPatch, screen: str, native: str
) -> None:
    import hashlib

    on_this_machine(monkeypatch)
    base = autonomous_branch(repository, screen, native)
    with pytest.raises(
        ValueError, match="`previews/after.png` needs a `look` record; run `look`"
    ):
        order_problem(repository, base)
    looked(repository, hashlib.sha256(b"png bytes").hexdigest())
    order_problem(repository, base)


@pytest.mark.parametrize(
    ("fail", "found"),
    [
        ("Contrast: Fail — image-1.png: the label is too light. Fix: darken it", True),
        ("Contrast: Fail — image-2.png: the label is too light. Fix: darken it", False),
    ],
)
def test_an_autonomous_mock_needs_a_look_record_with_no_fail_on_it(
    repository: Path, monkeypatch: pytest.MonkeyPatch, fail: str, found: bool
) -> None:
    import hashlib

    on_this_machine(monkeypatch)
    native = "Widget build(BuildContext context) => const Text('Hi');\n"
    base = autonomous_branch(repository, "src/cart.dart", native)
    looked(repository, hashlib.sha256(b"png bytes").hexdigest(), fail)
    if not found:
        order_problem(repository, base)
        return
    with pytest.raises(ValueError, match="`look` record has findings: Contrast"):
        order_problem(repository, base)


def test_an_autonomous_mock_that_the_branch_point_holds_needs_no_records_here(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    autonomous_branch(repository)
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan(PROPOSED, GRANTED).replace("works", "still works"))
    write(repository, SCREEN, "export const Page = () => <main>Hello</main>;\n")
    commit(repository, "a later branch of the same plan")
    order_problem(repository, base)


def test_a_new_autonomous_mock_on_a_branch_needs_its_own_records(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    autonomous_branch(repository)
    base = git(repository, "rev-parse", "HEAD")
    write(repository, "previews/new.png", "new png bytes")
    redrawn = PROPOSED.replace("previews/after.png", "previews/new.png")
    write(repository, PLAN, plan(redrawn, GRANTED))
    commit(repository, "a new mock")
    write(repository, SCREEN, "export const Page = () => <main>Hello</main>;\n")
    commit(repository, "the new design")
    with pytest.raises(ValueError, match="previews/new.png.*`look`"):
        order_problem(repository, base)


def test_a_plan_that_proves_the_screen_unchanged_needs_no_autonomous_records(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    base = autonomous_branch(repository)
    unchanged = "N/A — unchanged: ![Before](b.png) ![After](a.png) — `/` at rest"
    done = plan().replace("N/A — fixture commands have no visual interface.", unchanged)
    write(repository, PLAN, done)
    commit(repository, "equal captures")
    order_problem(repository, base)


def test_a_plan_that_turns_autonomous_later_needs_the_records(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    base = screen_project(repository)
    write(repository, "previews/after.png", "png bytes")
    write(repository, ".gitignore", "previews/\n.hard-eng/\n")
    write(repository, PLAN, plan(PROPOSED, ASKED))
    commit(repository, "plan with an asked mock")
    write(repository, SCREEN, "export const Page = () => <main>Hi</main>;\n")
    commit(repository, "screen")
    write(repository, PLAN, plan(PROPOSED, GRANTED))
    commit(repository, "autonomous from here")
    with pytest.raises(ValueError, match="previews/after.png.*`look`"):
        order_problem(repository, base)


def test_a_step_with_its_own_autonomous_mock_needs_its_records(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    on_this_machine(monkeypatch)
    autonomous_branch(repository)
    base = git(repository, "rev-parse", "HEAD")
    redrawn = PROPOSED.replace("previews/after.png", "previews/step.png")
    step = plan(redrawn, GRANTED).replace(
        "Status: Ready", "Status: Ready\nParent: features/effort/PLAN.md", 1
    )
    write(repository, "previews/step.png", "step png bytes")
    write(repository, "features/effort/step/PLAN.md", step)
    commit(repository, "a step with its own mock")
    write(repository, SCREEN, "export const Page = () => <main>Hello</main>;\n")
    commit(repository, "the step's screen")
    with pytest.raises(ValueError, match="previews/step.png.*`look`"):
        order_problem(repository, base)


def plan_after_code(repository: Path) -> str:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "code first")
    done = plan().replace("Status: Ready", "Status: Complete").replace("[ ]", "[x]")
    write(repository, PLAN, done)
    commit(repository, "plan after")
    return base


def test_the_quick_check_of_the_hooks_leaves_the_history_to_the_full_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import plan_order

    def unused(*_: object) -> None:
        raise AssertionError("the quick check read the branch history")

    base = plan_after_code(repository)
    monkeypatch.setattr(plan_order, "order_problem", unused)
    assert change_size.judged_stage(repository, base, "Complete") == "Complete"


def test_a_repeat_full_check_at_the_same_state_reads_no_history(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import plan_order

    def unused(*_: object) -> None:
        raise AssertionError("the check read the branch history")

    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, plan())
    commit(repository, "plan first")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "code")
    assert change_size.judged_stage(repository, base, "Ready", quick=False) == "Ready"
    monkeypatch.setattr(plan_order, "order_problem", unused)
    assert change_size.judged_stage(repository, base, "Ready", quick=False) == "Ready"
    write(repository, "src/draft.py", "untracked = True\n")
    with pytest.raises(AssertionError, match="read the branch history"):
        change_size.judged_stage(repository, base, "Ready", quick=False)
    (repository / "src/draft.py").unlink()
    write(repository, "notes.txt", "uncommitted\n")
    git(repository, "add", "notes.txt")
    with pytest.raises(AssertionError, match="read the branch history"):
        change_size.judged_stage(repository, base, "Ready", quick=False)
    commit(repository, "a new state")
    with pytest.raises(AssertionError, match="read the branch history"):
        change_size.judged_stage(repository, base, "Ready", quick=False)


def test_a_failing_full_check_is_not_kept(repository: Path) -> None:
    from change_size import judged_stage

    base = plan_after_code(repository)
    for _ in range(2):
        with pytest.raises(ValueError, match="plan first"):
            judged_stage(repository, base, "Complete", quick=False)
    assert not list((repository / ".git/hard-eng/branch-checks").glob("*"))


def test_the_plan_check_refuses_a_branch_whose_plan_came_after_its_code(
    repository: Path,
) -> None:
    from change_size import judged_stage

    base = plan_after_code(repository)
    with pytest.raises(ValueError, match="plan first"):
        judged_stage(repository, base, "Complete", quick=False)
    git(repository, "reset", "-q", "--soft", base)
    git(repository, "reset", "-q")
    git(repository, "add", PLAN)
    git(repository, "commit", "-qm", "plan first")
    commit(repository, "code")
    assert judged_stage(repository, base, "Complete", quick=False) == "Complete"


def test_an_older_screen_change_does_not_excuse_a_newer_one(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = screen_project(repository)
    write(repository, PLAN, plan())
    monkeypatch.setenv("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
    write(repository, SCREEN, "export const Page = () => <main>Old</main>;\n")
    commit(repository, "an old screen change")
    monkeypatch.delenv("GIT_AUTHOR_DATE")
    write(repository, ".hooks/plan_order.py", "RULE = 1\n")
    commit(repository, "the rule lands")
    write(repository, SCREEN, "export const Page = () => <main>New</main>;\n")
    commit(repository, "a new screen change before the mock")
    write(repository, PLAN, plan(PROPOSED, ASKED))
    commit(repository, "mock after")
    with pytest.raises(ValueError, match="mock first"):
        order_problem(repository, base)


def test_an_older_test_does_not_excuse_a_newer_one(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    monkeypatch.setenv("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
    write(repository, TEST, "def test_works():\n    assert True\n")
    commit(repository, "an old test")
    monkeypatch.delenv("GIT_AUTHOR_DATE")
    write(repository, ".hooks/plan_order.py", "RULE = 1\n")
    commit(repository, "the rule lands")
    write(
        repository,
        TEST,
        "def test_works():\n    pass\n\n\ndef test_more():\n    pass\n",
    )
    commit(repository, "a new test before its row")
    write(
        repository,
        PLAN,
        plan().replace(ROW, f"{ROW}\n- [ ] More → `{TEST}::test_more`"),
    )
    commit(repository, "plan after both")
    with pytest.raises(ValueError, match="plan first .*test_more"):
        order_problem(repository, base)


FIX = "src/app.py"
REGRESSION = f"- [ ] Regression: the total skips tax; `{FIX}` → `{TEST}::test_tax`"
CAUSE = "Same cause: the total skipped tax; no other place sums it."
NO_CAUSE_PLAN = "features/no-cause/PLAN.md"


def fix_plan(row: str = REGRESSION) -> str:
    text = plan().replace(
        "Same cause: N/A — fixture command, not a fix.",
        CAUSE,
    )
    return text.replace(ROW, f"{ROW}\n{row}" if row else ROW)


def test_a_fix_plan_without_a_regression_row_fails(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    for row in ("", f"- [ ] Regression: the total skips tax → `{TEST}::test_tax`"):
        write(repository, PLAN, fix_plan(row))
        commit(repository, "fix plan")
        with pytest.raises(ValueError, match=f"{PLAN}: .*`- \\[ \\] Regression:`"):
            order_problem(repository, base)


def test_a_regression_test_added_with_the_fix_fails(repository: Path) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan())
    commit(repository, "plan first")
    write(repository, FIX, "TOTAL = 1\n")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    together = commit(repository, "test and fix together")
    with pytest.raises(
        ValueError, match=f"regression first — `{TEST}::test_tax`.*{together[:12]}"
    ):
        order_problem(repository, base)
    git(repository, "switch", "-q", "-c", "later", base)
    write(repository, PLAN, fix_plan())
    commit(repository, "plan first")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "fix")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    commit(repository, "test after the fix")
    with pytest.raises(ValueError, match="regression first"):
        order_problem(repository, base)


def _count_history(monkeypatch: pytest.MonkeyPatch) -> list[set[str]]:
    import plan_order

    reads: list[set[str]] = []
    real = plan_order.read_history

    def counted(root: Path, point: str, paths: set[str]) -> list[plan_order.Commit]:
        reads.append(paths)
        return real(root, point, paths)

    monkeypatch.setattr(plan_order, "read_history", counted)
    return reads


def test_a_regression_test_added_before_the_fix_passes(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan())
    commit(repository, "plan first")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    commit(repository, "failing test")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "fix")
    reads = _count_history(monkeypatch)
    order_problem(repository, base)
    assert len(reads) == 1
    assert {PLAN, TEST, FIX} <= reads[0]


def test_a_regression_row_may_name_a_root_file_without_a_dot(
    repository: Path,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan(REGRESSION.replace(f"`{FIX}`", "`Makefile`")))
    commit(repository, "plan first")
    order_problem(repository, base)
    write(repository, TEST, "def test_tax():\n    assert True\n")
    commit(repository, "failing test")
    write(repository, "Makefile", "test:\n\tpytest\n")
    commit(repository, "fix")
    order_problem(repository, base)


def test_a_fix_plan_from_the_base_is_judged_when_the_branch_builds_it(
    repository: Path,
) -> None:
    write(repository, PLAN, fix_plan())
    base = commit(repository, "approved plan")
    write(repository, FIX, "TOTAL = 1\n")
    write(repository, TEST, "def test_tax():\n    assert True\n")
    write(repository, PLAN, fix_plan(REGRESSION.replace("- [ ]", "- [x]")))
    commit(repository, "build the plan with its test")
    with pytest.raises(ValueError, match="regression first"):
        order_problem(repository, base)


def test_a_fix_plan_written_before_the_regression_rule_is_not_judged(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan(""))
    for when in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
        monkeypatch.setenv(when, "2001-01-01T00:00:00Z")
    commit(repository, "an old fix plan")
    for when in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
        monkeypatch.delenv(when)
    write(repository, ".hooks/plan_order.py", 'FORM = "- [ ] Regression:"\n')
    commit(repository, "install the Regression rule")
    order_problem(repository, base)


@pytest.fixture(params=[False, True], ids=["full", "push"])
def regression_rule(
    repository: Path, monkeypatch: pytest.MonkeyPatch, request: pytest.FixtureRequest
) -> str:
    if request.param:
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/work")
    else:
        monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    write(repository, PLAN, fix_plan(""))
    with monkeypatch.context() as dated:
        for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
            dated.setenv(name, "2001-01-01T00:00:00Z")
        write(repository, NO_CAUSE_PLAN, fix_plan("").replace(f"{CAUSE}\n", ""))
        commit(repository, "an old fix plan")
        for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
            dated.setenv(name, "2002-01-01T00:00:00Z")
        write(repository, ".hooks/plan_order.py", 'FORM = "- [ ] Regression:"\n')
        commit(repository, "install the Regression rule")
    write(repository, PLAN, fix_plan("").replace("Status: Ready", "Status: Complete"))
    return commit(repository, "update the old plan after the rule")


def test_an_edit_to_a_fix_plan_written_before_the_rule_is_not_judged(
    repository: Path, regression_rule: str
) -> None:
    old = (repository / PLAN).read_text()
    write(repository, PLAN, old.replace("::test_works", "::test_renamed"))
    commit(repository, "edit the old plan")
    order_problem(repository, regression_rule)


def test_a_fix_plan_added_after_the_rule_needs_a_regression_row(
    repository: Path, regression_rule: str
) -> None:
    new_plan = "features/new-effort/PLAN.md"
    write(repository, new_plan, fix_plan(""))
    commit(repository, "write a new fix plan")
    with pytest.raises(ValueError, match=f"{new_plan}: .*Same cause line names a fix"):
        order_problem(repository, regression_rule)


@pytest.mark.parametrize("path", [NO_CAUSE_PLAN, PLAN], ids=["add", "rewrite"])
def test_a_new_same_cause_line_in_an_old_plan_needs_a_regression_row(
    repository: Path, regression_rule: str, path: str
) -> None:
    write(
        repository,
        path,
        fix_plan("").replace(CAUSE, "Same cause: the total skips fees."),
    )
    commit(repository, "record a new fix in an old plan")
    with pytest.raises(ValueError, match=f"{path}: .*Same cause line names a fix"):
        order_problem(repository, regression_rule)


def test_removing_the_regression_row_for_a_later_fix_is_refused(
    repository: Path, regression_rule: str
) -> None:
    write(repository, NO_CAUSE_PLAN, fix_plan())
    landed_fix = commit(repository, "land a new fix and its regression row")
    order_problem(repository, regression_rule)
    write(repository, NO_CAUSE_PLAN, fix_plan(""))
    commit(repository, "remove the required regression row")
    with pytest.raises(
        ValueError, match=f"{NO_CAUSE_PLAN}: .*Same cause line names a fix"
    ):
        order_problem(repository, landed_fix)


def test_a_rust_test_in_the_fixed_file_may_land_before_the_fix(
    repository: Path,
) -> None:
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n")
    base = commit(repository, "the crate")
    row = "- [ ] Regression: tax → `src/lib.rs` → `src/lib.rs::test_tax`"
    write(repository, PLAN, fix_plan(row))
    commit(repository, "plan first")
    tests = "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_tax() {}\n}\n"
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n" + tests)
    commit(repository, "failing test")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 1;\n" + tests)
    commit(repository, "fix")
    order_problem(repository, base)


def test_the_rule_date_is_read_once_for_all_fix_plans(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_order

    base = git(repository, "rev-parse", "HEAD")
    write(repository, PLAN, fix_plan(""))
    write(repository, "features/other/PLAN.md", fix_plan(""))
    commit(repository, "two fix plans")
    reads: list[Path] = []
    real = plan_order._regression_history

    def counted(root: Path, paths: set[str]) -> object:
        reads.append(root)
        return real(root, paths)

    monkeypatch.setattr(plan_order, "_regression_history", counted)
    with pytest.raises(ValueError, match="features/other/PLAN.md"):
        order_problem(repository, base)
    assert len(reads) == 1


def test_two_rust_tests_in_the_fixed_file_are_not_each_others_fix(
    repository: Path,
) -> None:
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n")
    base = commit(repository, "the crate")
    rows = (
        "- [ ] Regression: tax → `src/lib.rs` → `src/lib.rs::test_tax`\n"
        "- [ ] Regression: fee → `src/lib.rs` → `src/lib.rs::test_fee`"
    )
    write(repository, PLAN, fix_plan(rows))
    commit(repository, "plan first")
    tests = "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_tax() {}\n"
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n" + tests + "}\n")
    commit(repository, "first failing test")
    tests += "    #[test]\n    fn test_fee() {}\n"
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n" + tests + "}\n")
    commit(repository, "second failing test")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 1;\n" + tests + "}\n")
    commit(repository, "fix")
    order_problem(repository, base)


def test_a_test_in_another_file_does_not_hide_an_earlier_fix(
    repository: Path,
) -> None:
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n")
    write(repository, "src/fee.rs", "pub const FEE: u32 = 0;\n")
    base = commit(repository, "the crate")
    rows = (
        "- [ ] Regression: tax → `src/lib.rs` → `src/lib.rs::test_tax`\n"
        "- [ ] Regression: fee → `src/fee.rs` → `tests/fee.rs::test_fee`"
    )
    write(repository, PLAN, fix_plan(rows))
    commit(repository, "plan first")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 1;\n")
    write(repository, "tests/fee.rs", "#[test]\nfn test_fee() {}\n")
    commit(repository, "tax fix with the fee test")
    tests = "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_tax() {}\n}\n"
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 1;\n" + tests)
    commit(repository, "tax test after its fix")
    write(repository, "src/fee.rs", "pub const FEE: u32 = 1;\n")
    commit(repository, "fee fix")
    with pytest.raises(ValueError, match="regression first — `src/lib.rs::test_tax`"):
        order_problem(repository, base)


PIN = f"- [ ] Pin: total keeps its shape; `{FIX}` → `{TEST}::test_tax_pin`"


def pin_plan(row: str = PIN) -> str:
    return plan().replace(ROW, f"{ROW}\n{row}")


def test_a_pin_row_without_a_test_or_file_fails(repository: Path) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    base = commit(repository, "start")
    for row in (
        f"- [ ] Pin: preserve total → `{TEST}::test_tax_pin`",
        f"- [ ] Pin: preserve total in `{FIX}`",
        f"- [ ] Pin: run `uv run pytest` → `{TEST}::test_tax_pin`",
    ):
        write(repository, PLAN, pin_plan(row))
        commit(repository, "pin plan")
        with pytest.raises(ValueError, match=f"{PLAN}: .*`- \\[ \\] Pin:`"):
            order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "pin-deleted-file", base)
    write(repository, PLAN, pin_plan())
    commit(repository, "plan")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    commit(repository, "pin before delete")
    (repository / FIX).unlink()
    commit(repository, "refactor deletes file")
    order_problem(repository, base)


def test_a_pin_test_added_with_or_after_the_refactor_fails(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n")
    base = commit(repository, "start")
    write(repository, PLAN, pin_plan())
    commit(repository, "plan first")
    write(repository, FIX, "TOTAL = 1\n")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    together = commit(repository, "pin and refactor together")
    with pytest.raises(
        ValueError, match=f"pin first — `{TEST}::test_tax_pin`.*{together[:12]}"
    ):
        order_problem(repository, base)
    monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/pin")
    reads = _count_history(monkeypatch)
    order_problem(repository, base)
    assert all(FIX not in read for read in reads)
    monkeypatch.delenv("HARD_ENG_PUSH_REF")

    git(repository, "switch", "-q", "-c", "pin-later", base)
    write(
        repository,
        PLAN,
        pin_plan(f"- [ ] Pin: normalized; `./{FIX}` → `./{TEST}::test_tax_pin`"),
    )
    commit(repository, "plan with dot-slash")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "refactor")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    commit(repository, "pin after the refactor")
    with pytest.raises(ValueError, match="pin first"):
        order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "pin-rust-combined", base)
    rust_pin = "- [ ] Pin: rust total → `src/lib.rs` → `src/lib.rs::test_pin`"
    write(repository, PLAN, pin_plan(rust_pin))
    commit(repository, "plan rust")
    tests = "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_pin() {}\n}\n"
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 1;\n" + tests)
    commit(repository, "refactor and pin in same commit")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 2;\n" + tests)
    commit(repository, "later edit")
    with pytest.raises(ValueError, match="pin first — `src/lib.rs::test_pin`"):
        order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "pin-grouped", base)
    grouped = (
        "- [ ] Pin: grouped; `src/cart.ts` → `tests/cart.test.ts::cart > adds tax`"
    )
    write(repository, "src/cart.ts", "export const x = 0;\n")
    base_ts = commit(repository, "ts base")
    write(repository, PLAN, pin_plan(grouped))
    commit(repository, "ts plan")
    write(repository, "src/cart.ts", "export const x = 1;\n")
    commit(repository, "ts refactor")
    write(
        repository,
        "tests/cart.test.ts",
        'describe("cart", () => {\n  test("adds tax", () => {});\n});\n',
    )
    commit(repository, "grouped pin after refactor")
    with pytest.raises(
        ValueError, match="pin first — `tests/cart.test.ts::cart > adds tax`"
    ):
        order_problem(repository, base_ts)


def test_a_pin_test_added_before_the_refactor_passes(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n")
    base = commit(repository, "crate")
    write(repository, PLAN, pin_plan())
    commit(repository, "plan first")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    commit(repository, "pin test")
    write(repository, FIX, "TOTAL = 1\n")
    commit(repository, "refactor")
    reads = _count_history(monkeypatch)
    order_problem(repository, base)
    assert len(reads) == 1
    assert {PLAN, TEST, FIX} <= reads[0]

    git(repository, "switch", "-q", "-c", "pin-rust", base)
    rust_pin = "- [ ] Pin: rust total → `src/lib.rs` → `src/lib.rs::test_pin`"
    write(repository, PLAN, pin_plan(rust_pin))
    commit(repository, "plan first")
    tests = "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_pin() {}\n}\n"
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 0;\n" + tests)
    commit(repository, "rust pin")
    write(repository, "src/lib.rs", "pub const TOTAL: u32 = 1;\n" + tests)
    commit(repository, "rust refactor")
    order_problem(repository, base)

    git(repository, "switch", "-q", "-c", "pin-base", base)
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    base_with_pin = commit(repository, "existing pin on base")
    write(repository, PLAN, pin_plan())
    commit(repository, "plan first")
    write(repository, FIX, "TOTAL = 2\n")
    commit(repository, "refactor")
    order_problem(repository, base_with_pin)
