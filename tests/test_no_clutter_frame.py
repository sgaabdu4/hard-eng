"""A No clutter line never counts the shared frame as removed, and names each element it removes."""

from pathlib import Path

import pytest
from conftest import SOURCE, ux_rules_block
from plans import validate_plan
from test_planning_handoffs import rules_plan

FRAME_REMOVED = "Pass — 3 kept, 2 removed (removed the site menu and footer)"


def test_no_clutter_line_that_counts_a_frame_part_removed_is_refused(
    tmp_path: Path, visual_plan: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=FRAME_REMOVED))
    with pytest.raises(ValueError, match=r"shared frame as removed \(menu, footer\)"):
        validate_plan(path)


@pytest.mark.parametrize(
    "verdict",
    [
        "Pass — 5 kept, the header and footer among them; 2 removed (a badge, a hint)",
        "Pass — 5 kept, 2 removed (a badge, a hint)",
        "Pass — 3 kept (header, footer, form), 2 removed (a badge, a hint)",
        "Pass — 5 kept, 0 removed (the header and footer stay)",
    ],
    ids=["frame-kept", "no-frame-word", "frame-in-kept-list", "none-removed"],
)
def test_no_clutter_kept_frame_part_passes(
    tmp_path: Path, visual_plan: str, verdict: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=verdict))
    assert validate_plan(path) == "Complete"


@pytest.mark.parametrize(
    ("verdict", "parts"),
    [
        ("Pass — the menu and footer: 2 removed", "menu, footer"),
        ("Pass — 4 kept, 2 removed (the top bar and the sidebar)", "sidebar, top bar"),
        ("Pass — 4 kept, 1 removed (site links)", "site links"),
    ],
    ids=["before-the-count", "other-words", "site-links"],
)
def test_frame_words_outside_the_kept_part_are_refused(
    tmp_path: Path, visual_plan: str, verdict: str, parts: str
) -> None:
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=verdict))
    with pytest.raises(ValueError, match=rf"shared frame as removed \({parts}\)"):
        validate_plan(path)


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


def test_no_clutter_frame_removal_with_an_unrelated_yes_is_refused(
    tmp_path: Path, visual_plan: str
) -> None:
    decided = (
        "Decision: the `/reset` page has no `menu` or `footer` — the user approved "
        'the page with "Yes, ship it (Recommended)" 2026-12-17\n'
    )
    text = rules_plan(visual_plan, No_clutter=FRAME_REMOVED)
    path = tmp_path / "PLAN.md"
    path.write_text(
        text.replace(
            ux_rules_block(No_clutter=FRAME_REMOVED),
            decided + ux_rules_block(No_clutter=FRAME_REMOVED),
        )
    )
    with pytest.raises(ValueError, match=r"shared frame as removed \(menu, footer\)"):
        validate_plan(path)


def test_no_clutter_frame_removal_with_owner_decision_passes(
    tmp_path: Path, visual_plan: str
) -> None:
    decided = (
        'Decision: the `/reset` page has no `menu` or `footer` — the owner said "drop '
        'the menu and footer on the reset page" 2026-12-17\n'
    )
    text = rules_plan(visual_plan, No_clutter=FRAME_REMOVED)
    path = tmp_path / "PLAN.md"
    path.write_text(
        text.replace(
            ux_rules_block(No_clutter=FRAME_REMOVED),
            decided + ux_rules_block(No_clutter=FRAME_REMOVED),
        )
    )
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
