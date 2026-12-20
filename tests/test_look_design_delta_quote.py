"""In a design-delta read, a quote of an added or changed line in the opening words of a Fail line is the design's words, never the reviewer's own claim, under every rule; the item text is checked in full, as on develop."""

from pathlib import Path

import pytest
from test_look import good_answer, install_agent, look_project, make_images, run_look
from test_look_design_delta import (
    DELTA,
    PLACE,
    add_line,
    captured,
    clean_round,
    designed,
    fail_line,
    item,
    next_round,
    not_counted,
)

project = pytest.fixture(look_project)


def opening(quote: str, element: str, note: str = "looks off", frame: int = 1) -> str:
    return f'"{quote}": image-{frame}.png: {element} [judgement] {note}'


def delta_round(
    tmp_path: Path, project: Path, line: str, rule: str, fail: str
) -> dict[str, object]:
    images = clean_round(tmp_path, project, count=1)
    add_line(project, line=line)
    return next_round(tmp_path, project, images, {rule: fail})[0]


@pytest.mark.parametrize(
    ("line", "quote"),
    [
        ("Use 16px body text.", "Use 16px body text"),
        ("Keep a 4.5:1 contrast on every hint.", "Keep a 4.5:1 contrast on every hint"),
        ("Paint every error text in #d32f2f.", "Paint every error text in #d32f2f"),
    ],
    ids=["size", "ratio", "colour"],
)
def test_a_value_in_a_quote_before_the_item_counts_under_craft(
    tmp_path: Path, project: Path, line: str, quote: str
) -> None:
    counted = opening(quote, "body text")
    record = delta_round(tmp_path, project, line, "Craft", counted)
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Craft")


def aligned_round(
    tmp_path: Path, project: Path, line: str, rule: str, fail: str
) -> dict[str, object]:
    from test_look_facts import text_fact, values

    aligned = values(texts=[text_fact("Save", 14, align="start", centred=False)])
    designed(project)
    image = make_images(project, 1)[0]
    captured(project, image, aligned)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "claude", [image])["outcome"] == "clean"
    add_line(project, line=line)
    captured(project, image, aligned)
    return next_round(tmp_path, project, [image], {rule: fail})[0]


def test_a_claim_word_in_a_quote_before_the_item_counts_about_a_measured_text(
    tmp_path: Path, project: Path
) -> None:
    counted = opening("Keep the centred action bold", "Save", "looks weak")
    record = aligned_round(
        tmp_path, project, "Keep the centred action bold.", "Hierarchy", counted
    )
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Hierarchy")


def test_a_quoted_size_in_the_item_is_refused_with_the_place_of_the_quote(
    tmp_path: Path, project: Path
) -> None:
    inside = item(1, "body text", "Use 16px body text")
    record = delta_round(tmp_path, project, "Use 16px body text.", "Craft", inside)
    outcome = str(record["outcome"])
    assert outcome.startswith("not done: a Fail line states 16px")
    assert PLACE in outcome


def test_a_quoted_claim_word_in_the_item_is_refused_with_the_place_of_the_quote(
    tmp_path: Path, project: Path
) -> None:
    inside = item(1, "Save", "Keep the centred action bold")
    record = aligned_round(
        tmp_path, project, "Keep the centred action bold.", "Hierarchy", inside
    )
    outcome = str(record["outcome"])
    assert outcome.startswith("not done: `image-1.png: Save [judgement]")
    assert PLACE in outcome


def test_a_quoted_size_that_matches_no_changed_line_is_still_refused(
    tmp_path: Path, project: Path
) -> None:
    own = opening("Use 12px caption text", "caption")
    record = delta_round(tmp_path, project, "Use 16px body text.", "Craft", own)
    outcome = str(record["outcome"])
    assert outcome.startswith("not done: a Fail line states 12px")
    assert PLACE not in outcome


def test_a_line_with_double_quotes_counts_a_quote_of_a_part_without_them(
    tmp_path: Path, project: Path
) -> None:
    counted = opening("to keep every change you made", "save row")
    record = delta_round(
        tmp_path,
        project,
        'Press "Save" to keep every change you made.',
        "Alignment",
        counted,
    )
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Alignment")


def test_outer_spaces_of_a_quote_do_not_count_towards_its_length(
    tmp_path: Path, project: Path
) -> None:
    short = opening("Use red ", "error text")
    record = delta_round(
        tmp_path, project, "Use red text for every error.", "Alignment", short
    )
    assert not_counted(record) == [
        {
            "rule": "Alignment",
            "item": "image-1.png: error text [judgement] looks off",
            "reason": DELTA,
        }
    ]


def test_two_quotes_before_the_first_item_count_for_both_items_of_the_line(
    tmp_path: Path, project: Path
) -> None:
    images = clean_round(tmp_path, project, count=2)
    add_line(project, line="Use 16px body text.")
    add_line(project, line="Every card shows its status chip at the top right.")
    first = "image-1.png: body text [judgement] looks too large"
    second = "image-2.png: status chip [judgement] sits low"
    fail = (
        '"Use 16px body text" "Every card shows its status chip at the top right": '
        f"{first}; {second}"
    )
    record, _ = next_round(tmp_path, project, images, {"Craft": fail})
    assert record["outcome"] == "findings"
    assert first in fail_line(record, "Craft")
    assert second in fail_line(record, "Craft")
