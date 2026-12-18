"""A No clutter line with a removed count above 0 names each element it removes."""

from pathlib import Path

import pytest
from conftest import SOURCE
from plans import validate_plan
from test_planning_handoffs import rules_plan


@pytest.mark.parametrize(
    "verdict",
    [
        "Pass — 5 kept, 2 removed (a badge, a hint)",
        "Pass — 5 kept, 0 removed",
    ],
    ids=["named-list", "none-removed"],
)
def test_a_named_or_empty_removed_list_passes(
    tmp_path: Path, visual_plan: str, verdict: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=verdict))
    assert validate_plan(path) == "Complete"


def test_a_bare_removed_count_on_a_page_is_refused(
    tmp_path: Path, visual_plan: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter="Pass — 3 kept, 2 removed"))
    with pytest.raises(ValueError, match="No clutter names no removed element"):
        validate_plan(path)


def test_the_count_message_example_passes_on_a_page(
    tmp_path: Path, visual_plan: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter="Pass — 7 kept"))
    with pytest.raises(
        ValueError, match="write the line like `- No clutter: "
    ) as found:
        validate_plan(path)
    example = str(found.value).split("write the line like `- No clutter: ")[1]
    path.write_text(rules_plan(visual_plan, No_clutter=example.split("`")[0]))
    assert validate_plan(path) == "Complete"


def test_the_rule_text_count_example_passes_on_a_page(
    tmp_path: Path, visual_plan: str
) -> None:
    ux = (SOURCE / ".agents/skills/he-plan/references/ux.md").read_text()
    example = ux.split("`2 clicks`; `")[1].split("`)")[0]
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=f"Pass — {example}"))
    assert validate_plan(path) == "Complete"


@pytest.mark.parametrize(
    "verdict",
    [
        "Pass — 9 kept, 2 removed (the row action buttons, now in a row menu; a badge)",
        "Pass — 9 kept, 1 removed (the New badge, now the theme accent dot)",
        "Pass — 9 kept, 1 removed (the helper line under the table header)",
    ],
)
def test_a_removed_list_that_names_a_page_part_passes(
    tmp_path: Path, visual_plan: str, verdict: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=verdict))
    assert validate_plan(path) == "Complete"
