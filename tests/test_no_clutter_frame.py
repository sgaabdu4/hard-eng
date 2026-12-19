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


REAL_SHAPES = (
    (
        "12 kept, 1 removed; each new line answers a question the person has and "
        "the old sign-in hint is gone."
    ),
    (
        "3 kept, 1 removed; the box, the title and the Book button stay on each "
        "card, and the one repeated helper line is gone."
    ),
    (
        "5 kept, 1 removed; removed the helper line under `Sign in` per "
        "`DESIGN.md`, kept button, heading, label, input."
    ),
    (
        "8 kept, 1 removed; each new line answers a question shown here, and the "
        "old link-and-sign-in line is gone."
    ),
    (
        "10 kept, 4 removed. Kept: name, list, row, button. Removed (Before "
        'picture): the "1 of 1" counter, the price on each row, and the status line.'
    ),
)


@pytest.mark.parametrize(
    ("line", "flagged"),
    [
        ("2 removed: the tip box and its hint on New page", False),
        ("1 removed (the old helper line).", False),
        ("1 removed (the status box), 4 added (four number tiles)", False),
        ("2 removed, 30 kept on the list page: the list page drops the banner", True),
        ("3 removed. Kept: the title row, the header, the table", True),
        ("1 removed. Kept: the row. Removed: the note box and its link", False),
        ("2 removed on the settings screen (kept: heading, input)", True),
        ("0 removed, 0 added on Today; 1 removed on Orders and Staff", True),
        ("removed 1 row header in favour of a label", True),
        ("the settings page shows only task parts: 3 kept, 2 removed", True),
        ("3 kept, 2 removed", True),
        ("kept 34 removed 0", False),
        ("2/0/1 removed (a badge, a hint); 4 kept", False),
        ("the list keeps its rows: 2/0/1 removed; 4 kept", True),
        ("2 removed; the badge and the hint", True),
        *((line, True) for line in REAL_SHAPES[:4]),
        (REAL_SHAPES[4], False),
    ],
    ids=[
        "colon-list",
        "bracket-list",
        "added-ends",
        "words-bound-to-kept",
        "kept-label-only",
        "removed-label",
        "words-before-kept-label",
        "per-screen",
        "count-after-word",
        "words-before-counts",
        "bare",
        "nothing-removed",
        "screen-list-named",
        "screen-list-bare",
        "semicolon-list",
        "semicolon-sentence",
        "semicolon-stay",
        "semicolon-removed-word",
        "semicolon-gone",
        "removed-label-with-note",
    ],
)
def test_removal_names_come_only_from_text_bound_to_a_removed_count(
    line: str, flagged: bool
) -> None:
    from no_clutter import names_no_removal

    assert names_no_removal(line) is flagged


def test_words_before_the_counts_do_not_name_a_removal_on_a_page(
    tmp_path: Path, visual_plan: str
) -> None:
    verdict = "Pass — the settings page shows only task parts: 3 kept, 2 removed"
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(visual_plan, No_clutter=verdict))
    with pytest.raises(ValueError, match="No clutter names no removed element"):
        validate_plan(path)


def test_a_bare_removed_count_on_a_backticked_route_is_refused(
    tmp_path: Path, visual_plan: str
) -> None:
    page = visual_plan.replace("Existing — /account,", "Existing — `/settings`,")
    path = tmp_path / "PLAN.md"
    path.write_text(rules_plan(page, No_clutter="Pass — 3 kept, 1 removed"))
    with pytest.raises(ValueError, match="No clutter names no removed element"):
        validate_plan(path)


@pytest.mark.parametrize(
    ("line", "counts", "flagged"),
    [
        (
            "Desktop: 4 kept, 1 removed; **/settings/billing:** 3 kept, 0 removed",
            [1, 0],
            True,
        ),
        (
            "Desktop: 4 kept, 1 removed; **Mobile (375–430px):** kept 3, removed 0",
            [1, 0],
            True,
        ),
        ("Desktop: 4 kept, 1 removed; mobile: kept 3, removed 0", [1, 0], True),
        ("1 removed. Mobile: removed the search hint", [1], True),
        ("2 removed badge and hint mobile: kept 3", [2], True),
        (
            "Desktop: kept 3, removed 0; mobile: 4 kept, 1 removed (a badge)",
            [0, 1],
            False,
        ),
        ("1 removed (a badge); Mobile 375×812: kept 3, removed 0", [1, 0], False),
        ("1 removed (**a badge**); **Mobile:** kept 3, removed 0", [1, 0], False),
        (
            "Desktop: 4 kept, 1 removed; Removed: the badge; mobile: kept 3, removed 0",
            [1, 0],
            False,
        ),
        ("kept 34 removed 0", [0], False),
    ],
    ids=[
        "route-label",
        "width-range-label",
        "screen-label",
        "words-after-a-sentence-end",
        "words-without-brackets",
        "brackets-after-the-count",
        "brackets-then-size-label",
        "bold-brackets",
        "removed-label",
        "nothing-removed",
    ],
)
def test_a_removal_name_counts_only_in_brackets_after_its_count_or_after_a_removed_label(
    line: str, counts: list[int], flagged: bool
) -> None:
    from no_clutter import names_no_removal, removed_counts

    assert removed_counts(line) == counts
    assert names_no_removal(line) is flagged
