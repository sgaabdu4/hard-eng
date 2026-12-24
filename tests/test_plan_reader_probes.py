"""Inputs that an independent reader of the plan readers ran and found read wrong."""

import re
from pathlib import Path

import pytest
from conftest import plan_document

ROW = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."
FIRST = "- [x] Logic: a → N/A — none."
F3 = "`" * 3
HINT = "a mark that is only text goes in backticks"


@pytest.mark.parametrize(
    "rows",
    [
        f"{F3}\n{FIRST} - [ ] Logic: b\n{F3}",
        f"{FIRST} 2. [ ] Logic: b",
        f"{FIRST} -  [ ] Logic: b",
        f"{FIRST} -\t[ ] Logic: b",
        f"{FIRST} - [~] Logic: b",
        f"{FIRST}\n  more text. - [ ] Logic: b",
        f"{FIRST}\nmore text. - [ ] Logic: b",
        '- [x] Logic: the text "- [ ]" is read → N/A — none.',
        "- [x] Logic: a - [x] of b → N/A — none.",
    ],
)
def test_each_form_of_a_row_inside_a_row_is_refused(tmp_path: Path, rows: str) -> None:
    import plans

    path = tmp_path / "PLAN.md"
    path.write_text(plan_document().replace(ROW, f"{ROW}\n{rows}"))
    with pytest.raises(ValueError, match=HINT):
        plans.validate_plan(path)


def test_a_row_after_an_open_block_is_still_read_for_a_second_mark(
    tmp_path: Path,
) -> None:
    import plans

    path = tmp_path / "PLAN.md"
    text = plan_document().replace(ROW, f"{FIRST} - [ ] Logic: b")
    path.write_text(
        text.replace("## Repository context\n", f"## Repository context\n{F3}\n")
    )
    with pytest.raises(ValueError, match=HINT):
        plans.validate_plan(path)


@pytest.mark.parametrize(
    "rows",
    [
        "- [x] Logic: see version 2. [the guide](x.md) → N/A — none.",
        "- [x] Logic: `a` → N/A — none.\n\nA line of prose with - [ ] in it.",
        "- [x] Logic: a → N/A — none.\n- a list item with - [ ] in it",
        "- [x] Logic: a → N/A — none.\n## Notes\nprose - [ ] here",
    ],
)
def test_a_mark_outside_a_row_is_not_a_second_row(tmp_path: Path, rows: str) -> None:
    from plan_tests import joined_row_errors

    assert joined_row_errors(rows) == []


HEAD = "| Role | Job on the screen | Proof row |\n| --- | --- | --- |\n"
PROOF = "Observe the configured command exit"
GOOD = f"{HEAD}| Visitor | Read it | {PROOF} |\n"


def job_errors(table: str) -> list[str]:
    from plan_e2e import screen_job_errors

    return screen_job_errors(table, f"{ROW} It costs a | b euro.")


@pytest.mark.parametrize("proof", ["—", "→", "e", "exit", "serve the conf", "— →"])
def test_a_proof_cell_needs_two_whole_words(proof: str) -> None:
    assert job_errors(f"{HEAD}| Visitor | Read it | {proof} |\n")


def test_each_role_table_is_read() -> None:
    bad = f"{GOOD}\n{HEAD}| Admin | Delete all | nothing proves it |\n"
    assert len(job_errors(bad)) == 1
    assert job_errors(f"{GOOD}\n{GOOD}") == []


@pytest.mark.parametrize(
    "table",
    [
        f"{HEAD}| Visitor | Read a \\| b | {PROOF} |\n",
        f"{HEAD}| Visitor | Read it | It costs a \\| b euro. |\n",
        f'{HEAD}| Visitor | Read it | "{PROOF}" |\n',
        f"{HEAD}| Visitor | Read it | “{PROOF}” |\n",
        GOOD.replace(
            "| Role | Job on the screen | Proof row |",
            "| **Role** | **Job on the screen** | **Proof row** |",
        ),
        f"Role | Job on the screen | Proof row\n--- | --- | ---\nVisitor | Read it | {PROOF}\n\nProse.",
    ],
)
def test_a_correct_role_table_in_another_form_passes(table: str) -> None:
    assert job_errors(table) == []


def test_a_row_without_outer_pipes_is_still_judged() -> None:
    table = "Role | Job on the screen | Proof row\n--- | --- | ---\nA | b | no such\n"
    assert len(job_errors(table)) == 1


def test_the_tick_of_a_parent_is_enough_when_a_step_is_deleted(
    repository: Path, visual_plan: str
) -> None:
    import change_size
    from conftest import commit, git, ready_plan
    from test_plan_parent import with_parent, write

    parent = "features/effort/PLAN.md"
    proof = "The app works → `tests/test_app.py::test_works`"
    bare = re.sub(r"(?ms)^\| Role \|.*?\n\n", "", visual_plan)
    row = ROW.removeprefix("- [x] ")
    old = ready_plan(bare).replace(row, proof)
    assert f"- [ ] {proof}" in old
    step = with_parent(plan_document().replace(row, proof))
    write(repository, "tests/test_app.py", "def test_works():\n    pass\n")
    write(repository, parent, old)
    write(repository, "features/effort/step-1/PLAN.md", step)
    open_step = with_parent(ready_plan(plan_document()))
    write(repository, "features/effort/step-2/PLAN.md", open_step)
    commit(repository, "an old screen parent and its steps")
    base = git(repository, "rev-parse", "HEAD")
    (repository / "features/effort/step-2/PLAN.md").unlink()
    write(repository, parent, old.replace(f"- [ ] {proof}", f"- [x] {proof}"))
    commit(repository, "tick the row and drop a step")
    change_size.judged_stage(repository, base, "Ready", quick=False)


@pytest.mark.parametrize(
    "written",
    [
        "src/components/{Button.tsx,icons},",
        "(src/components/{Button.tsx,icons})",
        "src/components/{Button.tsx,icons};",
    ],
)
def test_a_brace_form_with_punctuation_names_the_missed_file(written: str) -> None:
    from ui_plan_owner import plans_reference_problem

    none = "## ux_reference\n\nN/A — no screen change.\n"
    plans = {
        "features/a/PLAN.md": f"{none}\nOwners: {written}\n",
        "features/b/PLAN.md": f"{none}\nOwners: src/api.py\n",
    }
    files = ["src/components/Button.tsx", "src/components/icons/star.tsx"]
    problem = plans_reference_problem(plans, files)
    assert problem is not None
    assert "does not name the changed file `src/components/icons/star.tsx`" in problem


def test_an_open_code_block_in_a_changed_plan_is_named(tmp_path: Path) -> None:
    import plans

    path = tmp_path / "PLAN.md"
    closed = f"## Repository context\n{F3}\nx\n{F3}\n"
    path.write_text(plan_document().replace("## Repository context\n", closed))
    assert plans.validate_plan(path) == "Complete"
    opened = closed + f"{F3}\n"
    path.write_text(plan_document().replace("## Repository context\n", opened))
    line = path.read_text().split("\n").index("## Repository context") + 5
    with pytest.raises(ValueError) as error:
        plans.validate_plan(path)
    assert str(error.value) == (
        f"line {line} opens a code block with no end, so plan readers disagree on "
        "the lines below it; close the block"
    )
    assert plans.validate_plan(path, changed=False) == "Complete"
