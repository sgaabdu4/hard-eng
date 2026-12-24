"""The readers of a plan agree on what a plan says, and name what they refuse."""

import hashlib
import json
import os
import re
from pathlib import Path

import change_size
import pytest
from conftest import commit, draft_plan, git, plan_document, ready_plan
from test_plan_parent import with_parent, write

PLAN = "features/effort/PLAN.md"


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
def test_a_plan_with_a_bad_byte_gives_one_finding_that_names_it(
    repository: Path, stage: str
) -> None:

    base = git(repository, "rev-parse", "HEAD")
    text = ready_plan(plan_document()) if stage == "Ready" else plan_document()
    write(repository, PLAN, text)
    path = repository / PLAN
    path.write_bytes(path.read_bytes().replace(b"release.", b"release \xff."))
    commit(repository, "a plan with a bad byte")
    _, late = change_size.deferred_stage(repository, base, stage, False, True)
    at = path.read_bytes().index(0xFF)
    assert late == [f"{PLAN}: is not valid UTF-8 (byte {at}); save the plan as UTF-8"]
    assert change_size.plan_references(repository, base, late=True) == set()


F3, F4, T3 = "`" * 3, "`" * 4, "~" * 3
FENCE_FORMS = [
    (f"a\n{F3}\nb\n{F3}\nc", "a c"),
    (f"a\n{T3}python\nb\n{T3}\nc", "a c"),
    (f"a\n{F4}\nb\n{F3}\nd\n{F4}\nc", "a c"),
    (f"a\n{F3}\nb\n{F4}\nc", "a c"),
    (f"a\n{F3}\nb\n{T3}\nd\n{F3}\nc", "a c"),
    (f"a\n{F3}\nb\n{F3} d\ne\n{F3}\nc", "a c"),
    (f"a\n   {F3}\nb\n   {F3}\nc", "a c"),
    (f"a\n    {F3}\nb\nc", f"a {F3} b c"),
    (f"a\n\t{F3}\nb\nc", f"a {F3} b c"),
    (f"a\n{F3} x `y`\nb", f"a {F3} x `y` b"),
    (f"a\n{F3}\nb\nc", "a"),
    (f"a\n- step\n\n    {F3}\n    b\n    {F3}\nc", "a - step  c"),
    (f"a\n- {F3}\n  b\n  {F3}\nc", "a c"),
    (f"a\n- step\n\n    {F3}\n    b\nc", "a - step  c"),
    (f"a\r\n{F3}\r\nb\r\n{F3}\r\nc", "a c"),
    (f"a\n{T3} `x`\nb\n{T3}\nc", "a c"),
]


@pytest.mark.parametrize(("text", "outside"), FENCE_FORMS)
def test_each_fence_form_gives_the_lines_outside_code(text: str, outside: str) -> None:
    from plan_parent import outside_code

    assert " ".join(line.strip() for _, line in outside_code(text)) == outside


def test_every_plan_line_reader_skips_code_blocks() -> None:
    from decision_lines import scan_decisions
    from plan_controls import control_entries
    from plan_tests import acceptance_rows
    from plan_texts import answer_line_errors, declined_in
    from plans import plan_sections

    block = f"{F4}\n{F3}\n{F4}"
    decision = "Decision: keep the grey button — the owner said so 2026-12-01"
    plan = plan_document().replace(
        "N/A — fixture commands have no visual interface.",
        f"{block}\n{decision}\n{F3}\nControls: an example\n{F3}\nControls: None — x",
    )
    assert [line for _, line, _ in scan_decisions(plan)] == [decision]
    assert control_entries(plan_sections(plan)["ux_reference"]) == []
    example = f"{F3}\n## Verification\n## Acceptance + steps\n- [x] a\n{F3}"
    shown = plan.replace("## Risks + recovery\n", f"## Risks + recovery\n{example}\n")
    assert plan_sections(shown)["Risks + recovery"].startswith(example)
    assert len(acceptance_rows(shown)) == 1
    declined = f"{block}\nReview declined: a :: b\n"
    assert declined_in([("PLAN.md", declined)]) == ["a :: b"]
    assert answer_line_errors(f"{F3}\nReview declined: a\n{F3}\n") == []


def test_no_other_plan_reader_holds_a_fence_mark() -> None:
    hooks = Path(__file__).resolve().parents[1] / ".hooks"
    readers = [*hooks.glob("plan*.py"), hooks / "decision_lines.py"]
    holders = [
        path.name
        for path in readers
        if any(mark in path.read_text() for mark in (F3, T3))
    ]
    assert holders == ["plan_parent.py"]


JOINED = [
    "- [x] Logic: a → N/A — none. - [ ] Logic: b",
    "- [x] Logic: a → N/A — none.- [ ] Logic: b",
    "- [x] Logic: a → N/A — none. - [x] Logic: b",
    "- [x] Logic: a → N/A — none. * [X] Logic: b",
    "- [x] Logic: `a` → N/A — none. + [] Logic: `b`",
]
NOT_JOINED = [
    "- [x] Logic: a `- [ ]` mark → N/A — none.",
    "- [x] Logic: a ``- [x] ` two`` mark → N/A — none.",
    "- [x] Logic: a [x] in text, a - dash and [y] → N/A — none.",
    "- [x] Logic: a → N/A — none.\n- [x] Logic: b → N/A — none.",
]


@pytest.mark.parametrize("rows", JOINED + NOT_JOINED)
def test_a_row_inside_a_row_is_refused(tmp_path: Path, rows: str) -> None:
    import plans

    path = tmp_path / "PLAN.md"
    path.write_text(
        plan_document().replace(
            "- [x] Observe the configured command exit → N/A — fixture plan has no product test.",
            rows,
        )
    )
    if rows in NOT_JOINED:
        assert plans.validate_plan(path) == "Complete"
        assert plans.validate_plan(path, changed=False) == "Complete"
        return
    with pytest.raises(ValueError) as error:
        plans.validate_plan(path)
    line = path.read_text().split("\n").index(rows) + 1
    assert str(error.value) == (
        f"line {line} holds a second row mark inside a row, so that row is not "
        "judged; put each row on its own line (a mark that is only text goes in "
        f"backticks): {rows[:80]}"
    )
    assert plans.validate_plan(path, changed=False) == "Complete"


ROW = "Observe the configured command exit → N/A — fixture plan has no product test."
APP = "tests/test_app.py"
PROOF = f"The app works → `{APP}::test_works`"
STEP = "features/effort/step-1/PLAN.md"
OTHER_STEP = "features/effort/step-2/PLAN.md"
UNTICKED = (
    f"Parent {PLAN} line {{}}: rows proven by Complete steps; "
    "tick them in the change that completes the step"
)


def steps_with_an_unticked_parent(root: Path, parent_row: str) -> str:
    """A Ready parent, one Complete and one Ready step, and the line of the parent's row."""
    parent = ready_plan(plan_document()).replace(ROW, PROOF)
    write(root, APP, "def test_works():\n    pass\n")
    write(root, PLAN, parent.replace(f"- [ ] {PROOF}", parent_row))
    write(root, STEP, with_parent(plan_document().replace(ROW, PROOF)))
    write(root, OTHER_STEP, with_parent(ready_plan(plan_document())))
    commit(root, "parent and steps")
    return str((root / PLAN).read_text().split("\n").index(parent_row) + 1)


@pytest.mark.parametrize("leaves", ["deleted", "no Parent line", "moved"])
def test_a_parent_is_checked_when_a_step_leaves_it(
    repository: Path, leaves: str
) -> None:
    line = steps_with_an_unticked_parent(repository, f"- [ ] {PROOF}")
    base = git(repository, "rev-parse", "HEAD")
    step = repository / OTHER_STEP
    if leaves == "deleted":
        step.unlink()
    elif leaves == "no Parent line":
        step.write_text(step.read_text().replace(f"Parent: {PLAN}\n", ""))
    else:
        write(repository, "features/other/step/PLAN.md", step.read_text())
        step.unlink()
        other = ready_plan(plan_document())
        write(repository, "features/other/PLAN.md", other)
        moved = repository / "features/other/step/PLAN.md"
        moved.write_text(moved.read_text().replace(PLAN, "features/other/PLAN.md"))
    commit(repository, "a step leaves its parent")
    with pytest.raises(ValueError) as error:
        change_size.judged_stage(repository, base, "Ready", quick=False)
    assert UNTICKED.format(line) in str(error.value)


def test_a_stale_reference_and_a_missing_tick_are_printed_together(
    repository: Path,
) -> None:
    line = steps_with_an_unticked_parent(repository, f"- [x] {PROOF}")
    old = plan_document().replace(ROW, "Old → `tests/test_old.py::test_old`")
    write(repository, "tests/test_old.py", "def test_old():\n    pass\n")
    write(repository, "features/old/PLAN.md", old)
    commit(repository, "an old plan")
    base = git(repository, "rev-parse", "HEAD")
    write(repository, "tests/test_old.py", "def test_new():\n    pass\n")
    parent = repository / PLAN
    parent.write_text(parent.read_text().replace("- [x]", "- [ ]"))
    commit(repository, "rename a test and drop a tick")
    with pytest.raises(ValueError) as error:
        change_size.judged_stage(repository, base, "Ready", quick=False)
    assert "features/old/PLAN.md: acceptance names tests that do not exist" in str(
        error.value
    )
    assert UNTICKED.format(line) in str(error.value)


def surface(tail: str) -> tuple[list[str], str | None]:
    from ui_plan_owner import section_routes

    return section_routes(f"Surface: Existing — {tail}\n")


@pytest.mark.parametrize(
    "tail",
    [
        "/courses/[slug], for example /courses/intro, rendered by the course page",
        "/courses/[slug], rendered by the course page, for example /courses/intro",
    ],
)
def test_an_example_of_a_read_route_says_how_to_write_it(tail: str) -> None:
    hint = (
        "; `/courses/intro` fits the read route `/courses/[slug]`: when it is one "
        "example of that route, write it without the first `/`, as `courses/intro`; "
        "when it is a page of its own, list it as a route"
    )
    assert str(surface(tail)[1]).endswith(hint)
    written = tail.replace("example /courses/intro", "example courses/intro")
    assert surface(written) == (["/courses/[slug]"], None)
    assert "fits the read route" not in str(surface("/a, for /b, rendered by X")[1])


@pytest.mark.parametrize(
    ("tail", "read"),
    [
        ("/a, opens with /a?tab=b, rendered by X", True),
        ("/a (also at /a#top), rendered by X", True),
        ("/a, rendered by X at /a/?tab=b", True),
        ("/a, opens with /a?next=/b, rendered by X", True),
        ("/a, opens with /b?tab=a, rendered by X", False),
        ("/a, opens with /ab?tab=b, rendered by X", False),
        ("/a, opens with /a/b?tab=b, rendered by X", False),
        ("/a, opens with /a#/view, rendered by X", False),
        ("/a, opens with /a?x=1#/view, rendered by X", False),
        ("/a, opens with /a%3Ftab, rendered by X", False),
        ("/a, opens with /a2#top, rendered by X", False),
        ("/a, opens with /A?tab=b, rendered by X", False),
        ("/a, opens with /b#/a, rendered by X", False),
        ("/a, opens with /?tab=a, rendered by X", False),
    ],
)
def test_a_query_or_fragment_of_a_read_page_is_read(tail: str, read: bool) -> None:
    assert (surface(tail)[1] is None) is read


def brace_problem(written: str, files: list[str]) -> str:
    from ui_plan_owner import plans_reference_problem

    na = "## ux_reference\n\nN/A — no screen change.\n"
    plans = {
        "features/a/PLAN.md": f"{na}\nOwners: {written}\n",
        "features/b/PLAN.md": f"{na}\nOwners: src/api.py\n",
    }
    return str(plans_reference_problem(plans, files))


def test_a_mixed_brace_form_names_the_missed_file() -> None:
    files = ["src/components/Button.tsx", "src/components/icons/star.tsx"]
    problem = brace_problem("src/components/{Button.tsx,icons}", files)
    assert (
        "the brace form `src/components/{Button.tsx,icons}` on a scope line in "
        "features/a/PLAN.md does not name the changed file "
        "`src/components/icons/star.tsx`; write each path in full, a file with its "
        "ending and a folder with `/` at its end"
    ) in problem


def test_a_brace_word_that_starts_with_a_group_is_refused() -> None:
    files = ["src/components/Button.tsx"]
    problem = brace_problem("{x}:src/components/", files)
    assert "`{x}:src/components/`" in problem and "names no changed file" in problem
    assert "brace form" not in brace_problem("{x}:src/other/", files)


LISTED = "Blockers: Two decisions wait.\n1. Keep the old name?\n2. Drop the export?"


def draft_plans(root: Path) -> str:
    base = git(root, "rev-parse", "HEAD")
    text = draft_plan(plan_document(), "Clarification", "None")
    write(root, PLAN, text.replace("Blockers: None", LISTED))
    pending = plan_document().replace("Result: Passed", "Result: Pending", 1)
    write(root, "features/second/PLAN.md", draft_plan(pending, "Approval", "None"))
    commit(root, "two draft plans")
    return base


def test_a_draft_check_prints_the_problems_and_passes(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    base = draft_plans(repository)
    assert change_size.judged_stage(repository, base, "Draft", quick=False) == "Draft"
    shown = capsys.readouterr().out
    assert f"{PLAN}: waiting for:" in shown
    assert "features/second/PLAN.md: Baseline + execution: plan Result" in shown


def test_the_draft_notice_shows_each_blocker(repository: Path) -> None:
    import plans

    draft_plans(repository)
    notice = plans.planning_feedback(repository, {PLAN})[0]
    assert (
        f"{PLAN}: waiting for: Two decisions wait. 1. Keep the old name? "
        "2. Drop the export?"
    ) in notice


MOCKUP = b"mockup-image-bytes"
MOCKUP_SHA = hashlib.sha256(MOCKUP).hexdigest()
ENTRY = "Search box — new `src/ui/SearchField.tsx` — mockup ![M](design/search.png)"


def look_record(folder: Path, name: str, outcome: str, *rules: str) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    images = [{"name": "image-1.png", "sha256": MOCKUP_SHA, "read": True}]
    path = folder / name
    path.write_text(
        json.dumps({"images": images, "outcome": outcome, "rules": list(rules)})
    )
    return path


def mockup_problem(root: Path) -> str | None:
    from plan_controls import controls_problem

    (root / "design").mkdir(exist_ok=True)
    (root / "design/search.png").write_bytes(MOCKUP)
    return controls_problem(f"Controls: {ENTRY}\n", root)


@pytest.mark.parametrize(
    ("rules", "refused"),
    [
        (["Spacing: Fail — image-1.png: the gap is 3px"], True),
        (["Spacing: Fail — the gap is 3px"], True),
        (["Spacing: Pass — 4 gaps"], True),
    ],
)
def test_a_mockup_with_a_counted_fail_is_not_looked_at(
    repository: Path, rules: list[str], refused: bool
) -> None:
    folder = repository / ".git/hard-eng/look"
    clean = look_record(folder, "a-1.json", "clean")
    assert mockup_problem(repository) is None
    os.utime(clean, (1, 1))
    later = look_record(folder, "b-2.json", "findings", *rules)
    problem = mockup_problem(repository)
    assert (problem is not None) is refused
    assert problem == (
        "Controls: the newest `look` record of the mockup `design/search.png` holds "
        "a counted item against it, or a Fail that names no image; fix the image or "
        "dispute the item, then run `python3 .hooks/hard-eng.py look "
        "design/search.png` again"
    )
    os.utime(later, (0, 0))
    assert mockup_problem(repository) is None


def test_a_look_record_outlives_its_worktree(repository: Path) -> None:
    from challenge import store

    linked = repository.parent / "linked"
    git(repository, "worktree", "add", "-q", "--detach", str(linked))
    record = store(linked, "a-1", "look").with_suffix(".json")
    look_record(record.parent, record.name, "clean")
    git(repository, "worktree", "remove", str(linked))
    assert mockup_problem(repository) is None


@pytest.mark.parametrize(
    ("start", "logic"),
    [
        ("Regression: Logic:", True),
        ("Regression:Logic:", True),
        ("Regression:   Logic:", True),
        ("Logic:", True),
        ("Logic: Regression:", True),
        ("Regression:", False),
        ("Regression: logic:", False),
        ("Regression Logic:", False),
        ("Regression: the Logic:", False),
        ("Regression: Regression: Logic:", False),
        ("Pin: Logic:", False),
        ("**Regression:** Logic:", False),
        ("regression: Logic:", False),
    ],
)
def test_regression_logic_is_a_logic_row(
    tmp_path: Path, start: str, logic: bool
) -> None:
    from plan_e2e import journey_row_errors
    from plan_order import regressions

    write(tmp_path, "scripts/local-stack.sh", "#!/bin/sh\n")
    path = tmp_path / "PLAN.md"
    rows = f"## Acceptance + steps\n- [ ] {start} tax → `tests/test_tax.py::test_tax`\n"
    content = f"Journeys: a visitor pays.\n{rows}"
    assert (not journey_row_errors(path, content)) is logic
    if start == "Regression: Logic:":
        sections = {
            "Repository context": "Same cause: a fix",
            "Acceptance + steps": rows,
        }
        assert regressions(sections)
    write(tmp_path, "tests/test_tax.py", "from x import WidgetTester\n")
    assert journey_row_errors(path, content)


JOB_HEADER = "| Role | Job on the screen | Proof row |\n| --- | --- | --- |\n"
JOB_PROOF = "Observe the configured command exit"
NEEDS_JOBS = (
    "a plan with a screen change needs a table headed "
    "`| Role | Job on the screen | Proof row |` with one row for each job of each "
    "user role; Proof row holds exact words of the Acceptance + steps line that "
    "proves the job"
)


@pytest.mark.parametrize(
    ("table", "problem"),
    [
        ("", NEEDS_JOBS),
        (JOB_HEADER, NEEDS_JOBS),
        (f"```\n{JOB_HEADER}| A | b | {JOB_PROOF} |\n```\n", NEEDS_JOBS),
        (f"{JOB_HEADER}| Visitor | Read it |  |\n", "Visitor | Read it |"),
        (f"{JOB_HEADER}| Visitor |  | {JOB_PROOF} |\n", "| Visitor |"),
        (f"{JOB_HEADER}|  | Read it | {JOB_PROOF} |\n", "| Read it"),
        (f"{JOB_HEADER}| Visitor | Read it | words of no row |\n", "words of no row"),
        (f"{JOB_HEADER}| Visitor | Read it | {JOB_PROOF} |\n", None),
        (f"{JOB_HEADER}| Visitor | Read it | `{JOB_PROOF}` |\n", None),
    ],
)
def test_a_screen_plan_needs_each_role_job_and_proof_row(
    tmp_path: Path, visual_plan: str, table: str, problem: str | None
) -> None:
    import plans

    path = tmp_path / "PLAN.md"
    bare = re.sub(r"(?ms)^\| Role \|.*?\n\n", "", visual_plan)
    ready = ready_plan(bare).replace(
        "## Sources + coverage", f"{table}## Sources + coverage"
    )
    path.write_text(ready)
    assert plans.validate_plan(path, changed=False) == "Ready"
    path.write_text(ready.replace("Status: Ready", "Status: Draft"))
    assert plans.validate_plan(path) == "Draft"
    path.write_text(ready)
    if problem is None:
        assert plans.validate_plan(path) == "Ready"
        return
    with pytest.raises(ValueError) as error:
        plans.validate_plan(path)
    assert str(error.value) == "ux_reference: " + (
        problem
        if problem == NEEDS_JOBS
        else "a role and job row needs a role, a job and two or more exact words of "
        f"one Acceptance + steps line: {table.splitlines()[-1]}"
    )


def test_the_template_holds_the_role_job_table() -> None:
    template = Path(__file__).resolve().parents[1] / (
        ".agents/skills/he-plan/templates/PLAN.md"
    )
    lines = [" ".join(line.split()) for line in template.read_text().split("\n")]
    assert JOB_HEADER.split("\n")[0] in lines


def test_a_controls_line_in_a_code_block_is_no_controls_line(tmp_path: Path) -> None:
    """Both readers ask for the line when only an example of it stands in a code block."""
    from plan_controls import tracked_problem
    from plan_runs import judged_plan_controls

    example = f"{F3}\nControls: None — an example\n{F3}\n"
    with pytest.raises(ValueError, match="needs one `Controls:` line"):
        judged_plan_controls(example, tmp_path / "PLAN.md", None)
    judged_plan_controls("Controls: None — no control\n", tmp_path / "PLAN.md", None)
    assert tracked_problem(f"{F3}\nControls: new `Button`\n{F3}\n", tmp_path) is None


@pytest.mark.parametrize("cell", ["`{}`", "{}"])
def test_a_whole_test_reference_is_a_proof_row(cell: str) -> None:
    from plan_e2e import screen_job_errors

    test = "tests/test_a.py::test_reads_the_plan_name"
    rows = f"- [ ] Logic: the name is read → `{test}`\n"

    def errors(name: str) -> list[str]:
        table = f"{JOB_HEADER}| Visitor | Read | {cell.format(name)} |\n"
        return screen_job_errors(table, rows)

    assert errors(test) == []
    assert len(errors(test[:-5])) == len(errors("tests/test_a.py")) == 1
