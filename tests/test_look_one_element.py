"""A Fail that compares two values as two parts or two screens is refused when both values belong to the one part that the item names; the refusal lists that part's own values."""

import look_answer
import look_facts
from test_look import judged_rule_names
from test_look_facts import values

CARD = {
    "key": ["card"],
    "at": "Figure 1",
    "padding": [0, 24, 0, 0],
    "gap": 8,
    "radius": 4,
    "offset": 0,
}
PAGE = values(
    parts=[CARD, {**CARD, "at": "Figure 2", "padding": [16, 16, 16, 16]}],
    padding_sides=["top", "right", "bottom", "left"],
)


def judged(item: str) -> tuple[str, list[str]]:
    lines = [
        f"- {name}: Fail — {item}" if name == "Alignment" else f"- {name}: Pass — ok"
        for name in judged_rule_names()
    ]
    answer = "\n".join([*lines, "Image image-1.png: a panel", "VERDICT: findings"])
    outcome, rules, _ = look_answer.judge(
        answer,
        ["image-1.png"],
        {"image-1.png": True},
        keys={"image-1.png": look_facts.item_keys(PAGE)},
    )
    return outcome, rules


def test_a_fail_that_compares_the_sides_of_one_part_is_refused_with_its_values() -> (
    None
):
    outcome, rules = judged(
        "image-1.png: Figure 1 [judgement] draws padding 0 against 24 on two screens Fix: use one part."
    )
    assert outcome.startswith("not done: ")
    assert "Figure 1" in outcome and "one element" in outcome
    assert "top 0, right 24, bottom 0, left 0" in outcome
    assert rules == []


def test_a_comparison_with_a_number_that_the_part_does_not_hold_stands() -> None:
    outcome, _ = judged(
        "image-1.png: Figure 1 [judgement] draws padding 0 against 16 on two screens Fix: use one part."
    )
    assert outcome == "findings"


def test_an_item_that_names_no_measured_part_stands() -> None:
    outcome, _ = judged(
        "image-1.png: Header [judgement] draws padding 0 against 24 on two screens Fix: use one part."
    )
    assert outcome == "findings"


def test_a_comparison_that_names_another_measured_part_stands() -> None:
    outcome, _ = judged(
        "image-1.png: Figure 1 [judgement] draws padding 0 against 24 where Figure 2 draws 24 Fix: use one part."
    )
    assert outcome == "findings"


def test_a_measured_tag_does_not_skip_the_one_part_refusal() -> None:
    from test_look_facts import text_fact

    page = values(
        texts=[text_fact("Figure 1", 14)],
        parts=PAGE["parts"],
        padding_sides=PAGE["padding_sides"],
    )
    lines = [
        "- Alignment: Fail — image-1.png: Figure 1 [size] draws padding 0 against 24 on two screens Fix: use one part."
        if name == "Alignment"
        else f"- {name}: Pass — ok"
        for name in judged_rule_names()
    ]
    answer = "\n".join([*lines, "Image image-1.png: a panel", "VERDICT: findings"])
    outcome, _, _ = look_answer.judge(
        answer,
        ["image-1.png"],
        {"image-1.png": True},
        keys={"image-1.png": look_facts.item_keys(page)},
    )
    assert outcome.startswith("not done: ") and "one element" in outcome


def test_a_note_with_no_comparison_word_stands() -> None:
    outcome, _ = judged(
        "image-1.png: Figure 1 [judgement] has a right padding of 24 and a left padding of 0 Fix: even them."
    )
    assert outcome == "findings"
