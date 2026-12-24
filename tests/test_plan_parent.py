"""A step plan names its parent plan; the parent stays open until the last step."""

import re
from pathlib import Path

import pytest
from conftest import commit, git, ready_plan
from plans import plan_files, validate_plans
from test_plan_e2e import JOURNEY
from test_plans import edit, released_branch
from test_ui_quality import UNCHANGED_NOTE, VISIBLE_FILE, ci_problem

PARENT = "features/effort/PLAN.md"
CHILD = "features/effort/step-1/PLAN.md"


def write(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


def with_parent(plan: str, parent: str = PARENT) -> str:
    return re.sub(r"(?m)^(Status: .*)$", rf"\1\nParent: {parent}", plan, count=1)


def step_branch(root: Path, completed_plan: str, parent: str) -> None:
    write(root, PARENT, parent)
    commit(root, "parent plan")
    write(root, CHILD, with_parent(completed_plan))


def check(root: Path) -> str:
    return validate_plans(root, base="HEAD", stage="Complete")


def full_check(root: Path, stage: str = "Complete") -> str:
    from change_size import judged_stage

    return judged_stage(root, "HEAD", stage, quick=False)


def test_a_complete_step_passes_while_its_parent_is_ready(
    repository: Path, completed_plan: str
) -> None:
    step_branch(repository, completed_plan, ready_plan(completed_plan))
    assert check(repository) == "Complete"


def test_a_step_whose_parent_is_missing_fails(
    repository: Path, completed_plan: str
) -> None:
    write(repository, CHILD, with_parent(completed_plan))
    with pytest.raises(ValueError, match=f"{CHILD}: Parent {PARENT} is not a plan"):
        check(repository)


def test_a_step_whose_parent_is_a_draft_fails(
    repository: Path, completed_plan: str
) -> None:
    draft = completed_plan.replace("Status: Complete", "Status: Draft")
    step_branch(repository, completed_plan, draft)
    with pytest.raises(ValueError, match="Parent .* is Draft; it must be Ready"):
        check(repository)


def test_a_parent_in_another_letter_case_is_found(
    repository: Path, completed_plan: str
) -> None:
    step_branch(repository, completed_plan, ready_plan(completed_plan))
    write(repository, CHILD, with_parent(completed_plan, "features/effort/plan.md"))
    assert check(repository) == "Complete"


def test_a_step_outside_its_parents_folder_fails(
    repository: Path, completed_plan: str
) -> None:
    step_branch(repository, completed_plan, ready_plan(completed_plan))
    (repository / CHILD).unlink()
    write(repository, "features/other/PLAN.md", with_parent(completed_plan))
    with pytest.raises(ValueError, match="must sit above"):
        check(repository)


def test_a_parent_that_has_a_parent_fails(
    repository: Path, completed_plan: str
) -> None:
    nested = with_parent(ready_plan(completed_plan), "features/effort/step-1/PLAN.md")
    step_branch(repository, completed_plan, nested)
    with pytest.raises(ValueError, match="has its own Parent"):
        check(repository)


def test_two_parent_lines_fail(repository: Path, completed_plan: str) -> None:
    step_branch(repository, completed_plan, ready_plan(completed_plan))
    write(
        repository,
        CHILD,
        with_parent(with_parent(completed_plan), "features/effort/PLAN.md"),
    )
    with pytest.raises(ValueError, match="one 'Parent:' line"):
        check(repository)


def test_a_parent_cannot_close_while_a_step_is_open(
    repository: Path, completed_plan: str
) -> None:
    step_branch(repository, completed_plan, ready_plan(completed_plan))
    (repository / CHILD).write_text(with_parent(ready_plan(completed_plan)))
    commit(repository, "open step")
    write(repository, PARENT, completed_plan)
    with pytest.raises(ValueError, match="step .*step-1/PLAN.md is Ready"):
        check(repository)
    (repository / CHILD).write_text(with_parent(completed_plan))
    assert check(repository) == "Complete"


def test_separate_sibling_plans_without_a_parent_line_keep_passing(
    repository: Path, completed_plan: str
) -> None:
    for name in ("effort-s1-first", "effort-s2-second"):
        write(repository, f"features/{name}/PLAN.md", completed_plan)
    assert len(plan_files(repository)) == 2
    assert check(repository) == "Complete"


def test_the_first_step_pr_adds_a_ready_parent_beside_its_complete_step(
    repository: Path, completed_plan: str
) -> None:
    released_branch(repository)
    write(repository, PARENT, ready_plan(completed_plan))
    write(repository, CHILD, with_parent(completed_plan))
    edit(repository, "a.py", 2)
    commit(repository, "first step")
    assert validate_plans(repository, stage="Complete") == "Complete"


def test_a_ready_plan_with_no_step_still_blocks_a_complete_check(
    repository: Path, completed_plan: str
) -> None:
    released_branch(repository)
    write(repository, PARENT, ready_plan(completed_plan))
    write(repository, "features/other/PLAN.md", completed_plan)
    edit(repository, "a.py", 2)
    commit(repository, "work")
    with pytest.raises(ValueError, match="plan is Ready; this check requires Complete"):
        validate_plans(repository, stage="Complete")


def test_a_ready_parent_does_not_ride_along_with_a_draft_step(
    repository: Path, completed_plan: str
) -> None:
    released_branch(repository)
    write(repository, PARENT, ready_plan(completed_plan))
    write(
        repository,
        CHILD,
        with_parent(completed_plan.replace("Status: Complete", "Status: Draft")),
    )
    write(repository, "features/other/PLAN.md", completed_plan)
    edit(repository, "a.py", 2)
    commit(repository, "work")
    with pytest.raises(ValueError, match="plan is Ready; this check requires Complete"):
        validate_plans(repository, stage="Complete")


def test_a_parent_with_an_unknown_status_fails(
    repository: Path, completed_plan: str
) -> None:
    step_branch(
        repository,
        completed_plan,
        completed_plan.replace("Status: Complete", "Status: In progress"),
    )
    with pytest.raises(ValueError, match="Parent .* must be Ready or Complete"):
        check(repository)


def test_a_step_cannot_be_open_while_its_parent_is_complete(
    repository: Path, completed_plan: str
) -> None:
    step_branch(repository, completed_plan, completed_plan)
    write(repository, CHILD, with_parent(ready_plan(completed_plan)))
    with pytest.raises(ValueError, match="Parent .* is Complete; .* open"):
        validate_plans(repository, base="HEAD", stage="Ready")


def pr_problem(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, plans: dict[str, str]
) -> str | None:
    from test_pr_text import _VALID

    files: list[dict[str, object]] = [VISIBLE_FILE]
    files += [{"filename": name, "status": "added"} for name in plans]
    body = f"{_VALID}\n{UNCHANGED_NOTE}"
    return ci_problem(tmp_path, monkeypatch, body, files, plans)


MOCK = "N/A — the redesign mock sits in the parent plan"
UNCHANGED = "N/A — unchanged: ![Before](a.png) ![After](a.png) — Home screen"


def pair(parent_line: str = f"Parent: {PARENT}") -> dict[str, str]:
    reference = "\n\n## ux_reference\n{}\n\n## Verification\n"
    return {
        PARENT: "# Effort\nStatus: Ready"
        + reference.format(MOCK)
        + "Owners: src/App.tsx\n",
        CHILD: f"# Step\nStatus: Complete\n{parent_line}" + reference.format(UNCHANGED),
    }


def test_the_pr_text_check_skips_a_parent_plan_beside_its_step(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert pr_problem(tmp_path / "a", monkeypatch, pair()) is None
    assert (
        pr_problem(
            tmp_path / "b", monkeypatch, pair("Parent: ./features/Effort/plan.md")
        )
        is None
    )
    unlinked = pair("Parent: features/other/PLAN.md")
    assert "ux_reference says N/A" in str(
        pr_problem(tmp_path / "c", monkeypatch, unlinked)
    )


def test_a_document_that_names_a_plan_as_its_parent_does_not_skip_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plans = pair()
    plans["docs/rollout/PLAN.md"] = plans.pop(CHILD)
    assert "ux_reference says N/A" in str(
        pr_problem(tmp_path / "a", monkeypatch, plans)
    )


def test_a_parent_path_with_a_dot_segment_is_found(
    repository: Path, completed_plan: str
) -> None:
    step_branch(repository, completed_plan, ready_plan(completed_plan))
    write(repository, CHILD, with_parent(completed_plan, "./features/effort/PLAN.md"))
    assert check(repository) == "Complete"


def test_a_lowercase_step_file_name_is_read_by_the_pr_text_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plans = pair()
    plans[CHILD.replace("PLAN", "plan")] = plans.pop(CHILD)
    assert pr_problem(tmp_path / "a", monkeypatch, plans) is None
    plans = {
        PARENT: plans[PARENT].replace(
            "Status: Ready", "Parent: ./" + PARENT + "\nStatus: Ready"
        )
    }
    assert "ux_reference says N/A" in str(
        pr_problem(tmp_path / "b", monkeypatch, plans)
    )


def test_an_ordinary_document_named_plan_is_not_read_as_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plans = pair()
    plans["docs/rollout/plan.md"] = "# Notes\nStatus: Ready\n"
    assert pr_problem(tmp_path / "a", monkeypatch, plans) is None


NO_SCREEN = "N/A — fixture commands have no visual interface."
IN_REVIEW = "Result: Pending\nEvidence: The boards are in design review."
UI_POLICY = '{"shipping": {"ui_paths": ["src/ui/**"]}}\n'


def design_wait(
    root: Path, completed_plan: str, policy: str | None = UI_POLICY
) -> None:
    """A Draft parent held back by its design proof alone, and a Complete step that claims no screen."""
    if policy is not None:
        write(root, "hard-eng.gates.json", policy)
    parent = completed_plan.replace("Status: Complete", "Status: Draft")
    step_branch(root, completed_plan, parent.replace(NO_SCREEN, IN_REVIEW))
    write(root, "server/prices.py", "rate = 1\n")


def test_a_step_with_no_screen_passes_while_its_parent_waits_only_on_the_design_proof(
    repository: Path, completed_plan: str
) -> None:
    design_wait(repository, completed_plan)
    assert check(repository) == "Complete"


@pytest.mark.parametrize(
    "name", ["src/ui/card.tsx", "src/ui/theme.css", "tailwind.config.ts"]
)
def test_a_step_that_changes_a_screen_file_waits_for_its_parents_design_proof(
    repository: Path, completed_plan: str, name: str
) -> None:
    design_wait(repository, completed_plan)
    write(repository, name, "export const shown = 1;\n")
    with pytest.raises(
        ValueError, match=f"changes what users see \\({re.escape(name)}\\)"
    ):
        check(repository)


@pytest.mark.parametrize("policy", [None, '{"shipping": {"ui_paths": []}}\n'])
def test_a_project_that_names_no_screen_files_keeps_every_step_behind_the_design_proof(
    repository: Path, completed_plan: str, policy: str | None
) -> None:
    design_wait(repository, completed_plan, policy)
    with pytest.raises(ValueError, match=r"shipping\.ui_paths"):
        check(repository)


def test_a_parent_held_back_by_more_than_its_design_proof_holds_every_step(
    repository: Path, completed_plan: str
) -> None:
    design_wait(repository, completed_plan)
    parent = (repository / PARENT).read_text()
    for held in (
        parent.replace(" → N/A — fixture plan has no product test.", ""),
        parent.replace("Blockers: None", "Blockers: Which payment provider?"),
        parent.replace(
            "## Baseline + execution\nResult: Passed",
            "## Baseline + execution\nResult: Pending",
        ),
    ):
        assert held != parent
        write(repository, PARENT, held)
        with pytest.raises(ValueError, match="Parent .* is Draft; it must be Ready"):
            check(repository)


def test_a_screen_step_still_needs_a_ready_parent(
    repository: Path, completed_plan: str
) -> None:
    design_wait(repository, completed_plan)
    step = (repository / CHILD).read_text().replace("Status: Complete", "Status: Draft")
    write(repository, CHILD, step.replace(NO_SCREEN, IN_REVIEW))
    with pytest.raises(ValueError, match="Parent .* is Draft; it must be Ready"):
        check(repository)


def test_a_plan_that_waits_only_on_its_design_proof_says_that_other_steps_can_start(
    repository: Path, completed_plan: str
) -> None:
    from plans import planning_feedback

    draft = completed_plan.replace("Status: Complete", "Status: Draft")
    write(repository, PARENT, draft.replace(NO_SCREEN, IN_REVIEW))
    notice, unfinished = planning_feedback(repository, {PARENT})
    assert unfinished and "steps that show no screen need not wait" in notice
    held = draft.replace(NO_SCREEN, IN_REVIEW).replace(
        "## Baseline + execution\nResult: Passed",
        "## Baseline + execution\nResult: Pending",
    )
    write(repository, PARENT, held)
    notice, unfinished = planning_feedback(repository, {PARENT})
    assert unfinished and "need not wait" not in notice


def test_a_change_to_the_list_of_screen_files_cannot_hide_a_screen_file(
    repository: Path, completed_plan: str
) -> None:
    """The step deletes a screen and drops its pattern in the same change; the base still names it."""
    write(repository, "hard-eng.gates.json", '{"shipping": {"ui_paths": ["old/**"]}}\n')
    write(repository, "old/screen.tsx", "export const shown = 1;\n")
    released_branch(repository)
    design_wait(repository, completed_plan)
    (repository / "old/screen.tsx").unlink()
    with pytest.raises(ValueError, match=r"changes what users see \(old/screen\.tsx\)"):
        validate_plans(repository, stage="Complete")


def test_a_screen_file_that_the_session_base_names_cannot_be_hidden_either(
    repository: Path, completed_plan: str
) -> None:
    """The screen and its pattern came after the branch point; the session deletes both."""
    released_branch(repository)
    both = '{"shipping": {"ui_paths": ["src/ui/**", "old/**"]}}\n'
    design_wait(repository, completed_plan, both)
    write(repository, "old/screen.tsx", "export const shown = 1;\n")
    commit(repository, "a screen after the branch point")
    write(repository, "hard-eng.gates.json", UI_POLICY)
    (repository / "old/screen.tsx").unlink()
    write(repository, "server/rates.py", "rate = 2\n")
    with pytest.raises(ValueError, match=r"changes what users see \(old/screen\.tsx\)"):
        validate_plans(repository, base="HEAD", stage="Complete")


def test_a_list_of_screen_files_that_cannot_be_read_at_the_base_holds_the_step(
    repository: Path, completed_plan: str
) -> None:
    write(repository, "hard-eng.gates.json", "{broken\n")
    released_branch(repository)
    design_wait(repository, completed_plan)
    with pytest.raises(ValueError, match="screen files at the base cannot be read"):
        validate_plans(repository, stage="Complete")


def test_a_parent_whose_delivery_target_does_not_fit_the_project_holds_every_step(
    repository: Path, completed_plan: str
) -> None:
    design_wait(repository, completed_plan)
    parent = (repository / PARENT).read_text()
    write(repository, PARENT, parent + "Delivery target: Deploy\n")
    with pytest.raises(ValueError, match="Parent .* is Draft; it must be Ready"):
        check(repository)


def mid_build(root: Path, completed_plan: str) -> tuple[str, str]:
    """A parent that waits on design; gives a Ready step in the middle of its build, and its Draft form."""
    design_wait(root, completed_plan)
    step = with_parent(ready_plan(completed_plan))
    head, last = step.rsplit("Result: Passed", 1)
    return f"{head}Result: Pending{last}", step.replace(
        "Status: Ready", "Status: Draft"
    )


@pytest.mark.parametrize(
    "session_files",
    [{PARENT, CHILD, "server/prices.py"}, {PARENT, "server/prices.py"}],
)
def test_a_ready_step_under_a_parent_that_waits_on_design_is_a_build_in_progress(
    repository: Path, completed_plan: str, session_files: set[str]
) -> None:
    from plans import build_in_progress

    building, draft = mid_build(repository, completed_plan)
    write(repository, CHILD, building)
    assert build_in_progress(repository, session_files)
    write(repository, CHILD, draft)
    assert not build_in_progress(repository, session_files)


def test_a_draft_step_beside_the_build_hides_it_only_when_the_session_edits_it(
    repository: Path, completed_plan: str
) -> None:
    from plans import build_in_progress

    building, draft = mid_build(repository, completed_plan)
    other = "features/effort/step-2/PLAN.md"
    write(repository, CHILD, building)
    write(repository, other, draft)
    assert build_in_progress(repository, {PARENT, CHILD, "server/prices.py"})
    assert build_in_progress(repository, {PARENT, "server/prices.py"})
    assert not build_in_progress(repository, {PARENT, other, "server/prices.py"})


def test_a_parent_that_waits_only_on_its_design_proof_holds_no_turn_once_a_step_is_open(
    repository: Path, completed_plan: str
) -> None:
    from plans import planning_feedback

    design_wait(repository, completed_plan)
    notice, unfinished = planning_feedback(repository, {PARENT, CHILD})
    assert not unfinished and "its steps that show no screen go on" in notice
    write(
        repository,
        CHILD,
        (repository / CHILD).read_text().replace("Status: Complete", "Status: Draft"),
    )
    notice, unfinished = planning_feedback(repository, {PARENT})
    assert unfinished and "need not wait" in notice


PROVEN = "- [x] The app works → `tests/test_app.py::test_works`"
LATER = "- [ ] The app exports → `tests/test_app.py::test_exports`"
FIXTURE_ROW = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."


def progress_branch(root: Path, completed_plan: str, parent_rows: str) -> None:
    write(root, "tests/test_app.py", "def test_works():\n    pass\n")
    parent = ready_plan(completed_plan).replace(
        FIXTURE_ROW.replace("[x]", "[ ]"), parent_rows
    )
    step_branch(root, completed_plan, parent)
    write(root, CHILD, with_parent(completed_plan.replace(FIXTURE_ROW, PROVEN)))


@pytest.mark.parametrize("tick", ["none", "added", "removed", "moved"])
@pytest.mark.parametrize("ready", [False, True], ids=["no-ready", "ready"])
@pytest.mark.parametrize("complete", [False, True], ids=["unchanged", "complete"])
@pytest.mark.parametrize("fault", [False, True], ids=["clean", "fault"])
def test_changed_parent_progress(
    repository: Path,
    completed_plan: str,
    tick: str,
    ready: bool,
    complete: bool,
    fault: bool,
) -> None:
    from change_size import deferred_stage

    second = LATER.replace("[ ]", "[x]")
    later = "- [ ] Future work → N/A — manual check."
    before = LATER if tick in {"none", "added"} else second
    progress_branch(repository, completed_plan, f"{PROVEN}\n{before}\n{later}")
    write(
        repository,
        "tests/test_app.py",
        "def test_works(): pass\ndef test_exports(): pass\n",
    )
    step = with_parent(completed_plan.replace(FIXTURE_ROW, f"{PROVEN}\n{second}"))
    write(repository, CHILD, step)
    base = commit(repository, "existing step proves two rows")
    parent = (repository / PARENT).read_text()
    if tick == "added":
        write(repository, PARENT, parent.replace(LATER, second))
    elif tick in {"removed", "moved"}:
        parent = parent.replace(second, LATER)
        if tick == "moved":
            parent = parent.replace(later, later.replace("[ ]", "[x]"))
        write(repository, PARENT, parent)
    if ready:
        write(
            repository,
            "features/effort/step-2/PLAN.md",
            with_parent(ready_plan(completed_plan)),
        )
    if complete:
        write(repository, CHILD, step.replace("One test actor.", "Two test actors."))
    if fault:
        write(
            repository,
            "features/other/PLAN.md",
            ready_plan(completed_plan).replace("## Risks + recovery", ""),
        )
    stage, faults = deferred_stage(repository, base, "Ready", False, True)
    expected = []
    if fault:
        expected.append(
            "features/other/PLAN.md: plan needs one filled '## Risks + recovery' section"
        )
    if tick in {"removed", "moved"} or (tick == "none" and (complete or ready)):
        expected.append(
            f"Parent {PARENT} line 17: rows proven by Complete steps; "
            "tick them in the change that completes the step"
        )
    assert (stage, faults) == ("Ready", expected)


def test_a_complete_step_with_its_parent_row_unticked_fails(
    repository: Path, completed_plan: str
) -> None:
    progress_branch(
        repository, completed_plan, f"{PROVEN.replace('[x]', '[ ]')}\n{LATER}"
    )
    with pytest.raises(
        ValueError, match=f"Parent {PARENT} line .*proven by Complete steps; tick"
    ):
        full_check(repository)


def test_the_quick_check_of_the_hooks_leaves_parent_progress_to_the_full_check(
    repository: Path, completed_plan: str
) -> None:
    progress_branch(
        repository, completed_plan, f"{PROVEN.replace('[x]', '[ ]')}\n{LATER}"
    )
    assert check(repository) == "Complete"


def test_a_complete_step_with_its_parent_row_ticked_passes(
    repository: Path, completed_plan: str
) -> None:
    progress_branch(repository, completed_plan, f"{PROVEN}\n{LATER}")
    assert full_check(repository) == "Complete"


def test_a_parent_row_that_only_an_open_step_names_stays_open(
    repository: Path, completed_plan: str
) -> None:
    progress_branch(
        repository, completed_plan, f"{PROVEN.replace('[x]', '[ ]')}\n{LATER}"
    )
    open_step = with_parent(ready_plan(completed_plan.replace(FIXTURE_ROW, PROVEN)))
    write(repository, CHILD, open_step)
    assert full_check(repository, "Ready") == "Ready"


def test_a_ready_parent_judged_alone_fails_with_an_unticked_proven_row(
    repository: Path, completed_plan: str
) -> None:
    progress_branch(repository, completed_plan, f"{PROVEN}\n{LATER}")
    commit(repository, "step done, parent ticked")
    stale = (
        (repository / PARENT).read_text().replace(PROVEN, PROVEN.replace("[x]", "[ ]"))
    )
    write(repository, PARENT, stale)
    with pytest.raises(ValueError, match="proven by Complete steps; tick"):
        full_check(repository, "Ready")


def test_a_parent_row_that_asks_for_more_than_the_step_proves_stays_open(
    repository: Path, completed_plan: str
) -> None:
    staging = PROVEN.replace("[x]", "[ ]") + " run on the staging site"
    progress_branch(repository, completed_plan, f"{staging}\n{LATER}")
    assert full_check(repository) == "Complete"


DB_ROW = "- [ ] A saved note keeps its owner → `supabase/tests/notes_test.sql::a saved note keeps its owner`"
STEP_JOURNEYS = "Journeys: N/A — the step changes only how a note is saved.\n"


def stack_effort(
    root: Path, plan: str, journeys: str, *, craft: bool, touched: str = "web/notes.tsx"
) -> str:
    """An app with a local stack and a Ready parent whose old rows name unit and database tests; the branch makes the parent's step Complete and changes a screen. Returns the parent's text with its proven row ticked."""
    from conftest import install_ux_reference

    install_ux_reference(root)
    write(root, "scripts/local-stack.sh", "#!/bin/sh\n")
    write(root, "hard-eng.gates.json", '{"shipping": {"ui_paths": ["web/**"]}}')
    write(root, "tests/test_app.py", "def test_works():\n    pass\n")
    design = plan if craft else re.sub(r"(?m)^- Craft:.*\n", "", plan)
    rows = f"{PROVEN.replace('[x]', '[ ]')}\n{LATER}\n{DB_ROW}"
    parent = ready_plan(design).replace(FIXTURE_ROW.replace("[x]", "[ ]"), rows)
    parent = parent.replace(
        "| Observe the configured command exit |", "| The app works |"
    )
    write(root, PARENT, parent.replace("Status: Ready\n", f"Status: Ready\n{journeys}"))
    done = done_step()
    write(root, CHILD, ready_plan(done))
    commit(root, "parent plan and its open step")
    write(root, CHILD, done)
    write(root, touched, "export const notes = 1;\n")
    return (root / PARENT).read_text().replace(PROVEN.replace("[x]", "[ ]"), PROVEN)


def done_step(row: str = PROVEN, parent: str = PARENT) -> str:
    from conftest import plan_document

    step = with_parent(plan_document().replace(FIXTURE_ROW, row), parent)
    return step.replace("Status: Complete\n", f"Status: Complete\n{STEP_JOURNEYS}", 1)


@pytest.mark.parametrize(
    ("journeys", "craft", "finding"),
    [
        ("", True, "plan needs a `Journeys:` line"),
        (f"{JOURNEY}\n", True, "names no E2E test"),
        ("", False, "no line: Craft"),
    ],
    ids=["no-journeys-line", "real-journey", "old-design-rules"],
)
def test_a_parent_changed_only_by_its_required_ticks_counts_as_unchanged(
    repository: Path, visual_plan: str, journeys: str, craft: bool, finding: str
) -> None:
    ticked = stack_effort(repository, visual_plan, journeys, craft=craft)
    write(repository, PARENT, ticked)
    assert full_check(repository) == "Complete"
    assert check(repository) == "Complete"
    for near_miss in (
        ticked.replace(LATER, f"{LATER} as a file"),
        ticked.replace(LATER, LATER.replace("[ ]", "[x]")),
    ):
        write(repository, PARENT, near_miss)
        with pytest.raises(ValueError, match=re.escape(finding)):
            full_check(repository)


def test_the_tick_rule_still_fires_on_a_stack_parent_that_is_not_ticked(
    repository: Path, visual_plan: str
) -> None:
    stack_effort(repository, visual_plan, f"{JOURNEY}\n", craft=False)
    with pytest.raises(ValueError, match="proven by Complete steps; tick"):
        full_check(repository)


@pytest.mark.parametrize("craft", [True, False], ids=["current-design", "old-design"])
def test_a_parent_that_ticks_and_adds_a_reasoned_n_a_journeys_line_gets_every_rule(
    repository: Path, visual_plan: str, craft: bool
) -> None:
    ticked = stack_effort(repository, visual_plan, "", craft=craft)
    reasoned = "Journeys: N/A — the effort's steps hold its journeys.\n"
    write(
        repository,
        PARENT,
        ticked.replace("Status: Ready\n", f"Status: Ready\n{reasoned}"),
    )
    if craft:
        assert full_check(repository) == "Complete"
        return
    with pytest.raises(ValueError, match="no line: Craft") as error:
        full_check(repository)
    assert "Journeys" not in str(error.value)
    assert "names no E2E test" not in str(error.value)


def staging_effort(root: Path, completed_plan: str) -> str:
    """A Ready parent whose Real service line is a user skip of a service with a test project; the branch makes its step Complete. Returns the parent with its proven row ticked."""
    skip = 'Real service: N/A — user, this session: supabase is not needed, "skip supabase"'
    plan = completed_plan.replace(
        "Real service: N/A — the fixture command calls no outside service.", skip
    )
    write(root, "tests/test_app.py", "def test_works():\n    pass\n")
    write(
        root,
        "environments/staging.json",
        '{"supabase": {"url": "https://staging.example.test"}}',
    )
    unticked = PROVEN.replace("[x]", "[ ]")
    parent = ready_plan(plan).replace(
        FIXTURE_ROW.replace("[x]", "[ ]"), f"{unticked}\n{LATER}"
    )
    step_branch(root, completed_plan, parent)
    write(root, CHILD, with_parent(completed_plan.replace(FIXTURE_ROW, PROVEN)))
    return parent.replace(unticked, PROVEN)


def test_the_real_service_skip_rule_skips_a_parent_changed_only_by_its_required_ticks(
    repository: Path, completed_plan: str
) -> None:
    from plan_runs import staging_skip_check

    ticked = staging_effort(repository, completed_plan)
    write(repository, PARENT, ticked)
    staging_skip_check(repository, {PARENT, CHILD})
    write(repository, PARENT, ticked.replace(LATER, f"{LATER} as a file"))
    with pytest.raises(ValueError, match="names a test project"):
        staging_skip_check(repository, {PARENT, CHILD})


def test_the_real_service_skip_rule_skips_a_committed_tick_only_parent_on_a_pull_request_pipeline(
    repository: Path, completed_plan: str
) -> None:
    from plan_runs import staging_skip_check

    released_branch(repository)
    git(repository, "switch", "-q", "main")
    ticked = staging_effort(repository, completed_plan)
    git(repository, "push", "-q", "origin", "main")
    git(repository, "fetch", "-q", "origin")
    git(repository, "switch", "-qc", "ticks")
    write(repository, PARENT, ticked)
    commit(repository, "step done, parent ticked")
    staging_skip_check(repository, {PARENT, CHILD})
    write(repository, PARENT, ticked.replace(LATER, f"{LATER} as a file"))
    commit(repository, "one more parent edit")
    with pytest.raises(ValueError, match="names a test project"):
        staging_skip_check(repository, {PARENT, CHILD})


MIGRATION = "supabase/migrations/1_notes.sql"


def test_the_ci_check_passes_a_parent_committed_with_only_its_required_ticks(
    repository: Path, visual_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    from change_size import judged_stage

    write(repository, MIGRATION, "create table notes ();\n")
    ticked = stack_effort(repository, visual_plan, "", craft=False, touched=MIGRATION)
    base = git(repository, "rev-parse", "HEAD")
    write(repository, PARENT, ticked)
    commit(repository, "step done, parent ticked")
    monkeypatch.setenv("CI", "true")
    monkeypatch.setenv("GITLAB_CI", "true")
    assert judged_stage(repository, base, None, quick=False) == "Complete"
    assert validate_plans(repository, base) == "Complete"
    write(repository, PARENT, ticked.replace(LATER, f"{LATER} as a file"))
    commit(repository, "one more parent edit")
    with pytest.raises(ValueError, match="no line: Craft"):
        judged_stage(repository, base, None, quick=False)


def test_the_real_service_skip_rule_judges_a_committed_parent_with_one_more_edit_on_a_base_branch_pipeline(
    repository: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_runner

    ticked = staging_effort(repository, completed_plan)
    write(repository, PARENT, ticked.replace(LATER, f"{LATER} as a file"))
    commit(repository, "step done, parent ticked and edited")
    monkeypatch.setattr(gate_runner, "ROOT", repository)
    with pytest.raises(ValueError, match="names a test project"):
        gate_runner.changed_file_rules({PARENT, CHILD}, quick=False, verify_plan=True)


ROOT_PLAN = "PLAN.md"
ROOT_STEP = "features/first-step/PLAN.md"
GROUNDWORK = "features/groundwork/PLAN.md"
GROUNDWORK_STEP = "features/groundwork/stack/PLAN.md"
STACK_ROW = "- [x] The local stack starts → `tests/test_app.py::test_starts`"


def test_the_clients_root_plan_with_only_its_ticks_and_a_reworded_parent_below_it_pass_the_ci_check(
    repository: Path,
    visual_plan: str,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from change_size import judged_stage
    from conftest import install_ux_reference

    install_ux_reference(repository)
    write(repository, "scripts/local-stack.sh", "#!/bin/sh\n")
    write(repository, "hard-eng.gates.json", '{"shipping": {"ui_paths": ["web/**"]}}')
    write(
        repository,
        "tests/test_app.py",
        "def test_works():\n    pass\n\n\ndef test_starts():\n    pass\n",
    )
    write(repository, MIGRATION, "create table notes ();\n")
    open_row = FIXTURE_ROW.replace("[x]", "[ ]")
    unticked, stack = PROVEN.replace("[x]", "[ ]"), STACK_ROW.replace("[x]", "[ ]")
    old_design = re.sub(r"(?m)^- Craft:.*\n", "", visual_plan)
    root_plan = ready_plan(old_design).replace(
        open_row, f"{unticked}\n{LATER}\n{DB_ROW}"
    )
    groundwork = (
        ready_plan(completed_plan)
        .replace(open_row, f"{stack}\n{DB_ROW}")
        .replace(
            "N/A — fixture commands have no visual interface.",
            "N/A — no screen changes",
        )
    )
    write(repository, ROOT_PLAN, root_plan)
    write(repository, GROUNDWORK, groundwork)
    write(repository, ROOT_STEP, ready_plan(done_step(PROVEN, ROOT_PLAN)))
    write(repository, GROUNDWORK_STEP, ready_plan(done_step(STACK_ROW, GROUNDWORK)))
    base = commit(repository, "root plan, groundwork plan and their open steps")
    write(repository, ROOT_STEP, done_step(PROVEN, ROOT_PLAN))
    write(repository, GROUNDWORK_STEP, done_step(STACK_ROW, GROUNDWORK))
    write(repository, MIGRATION, "create table notes (id int);\n")
    write(repository, ROOT_PLAN, root_plan.replace(unticked, PROVEN))
    reworded = (
        groundwork.replace(stack, STACK_ROW)
        .replace(
            "Single source: N/A — fixture command owns no rule.",
            "Single source: N/A — the local stack owns no rule.",
        )
        .replace(
            "Status: Ready\n",
            "Status: Ready\nJourneys: N/A — the groundwork adds no user journey.\n",
            1,
        )
    )
    write(repository, GROUNDWORK, reworded)
    commit(repository, "steps done, root ticked, groundwork ticked and reworded")
    monkeypatch.setenv("CI", "true")
    monkeypatch.setenv("GITLAB_CI", "true")
    from change_size import judged_plans
    from gate_config import changed_files
    from plans import plan_stage

    changed, _, judged = judged_plans(
        repository, base, changed_files(repository, base) or set()
    )
    assert ROOT_PLAN not in changed
    assert repository / GROUNDWORK in judged
    assert plan_stage(repository, repository / GROUNDWORK, changed, base) == "Ready"
    assert judged_stage(repository, base, None, quick=False) == "Complete"
    assert validate_plans(repository, base) == "Complete"
    write(
        repository,
        ROOT_PLAN,
        root_plan.replace(unticked, PROVEN).replace(LATER, f"{LATER} as a file"),
    )
    commit(repository, "one more root plan edit")
    with pytest.raises(ValueError, match="no line: Craft"):
        judged_stage(repository, base, None, quick=False)
