"""The readers of a plan agree on what a plan says, and name what they refuse."""

from pathlib import Path

import change_size
import pytest
from conftest import commit, git, plan_document, ready_plan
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
    assert change_size.plan_tests(repository, base, late=True) == set()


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
    f"- [x] Logic: a → N/A — none.\n{F3}\n- [x] a - [ ] b → N/A — an example.\n{F3}",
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
        f"judged; put each row on its own line: {rows[:80]}"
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
