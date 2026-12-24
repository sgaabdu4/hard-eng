"""Inputs that an independent reader of the plan readers ran and found read wrong."""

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
