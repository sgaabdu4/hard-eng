"""Code checks a claim that one text sits higher or lower, or is taller or shorter, than named texts of its row, against the measured glyph boxes; a true claim stays with the reviewer."""

import look_facts
import look_records
from test_look_facts import values


def entry(name: str, base: float, top: float, bottom: float) -> dict[str, object]:
    return {"at": name, "base": base, "top": top, "bottom": bottom, "group": "Row"}


PAGE = values(
    lines=[
        entry("Static", 312.0, 300.0, 318.0),
        entry("Count", 312.4, 300.0, 318.0),
        entry("Lead", 330.0, 318.0, 336.0),
        entry("Tall", 312.0, 300.0, 340.0),
    ]
)
FRAMES: dict[str, dict[str, object] | None] = {"image-1.png": PAGE}


def line(item: str) -> str:
    return f"Alignment: Fail — image-1.png: {item} Fix: change it."


def test_a_higher_claim_tagged_as_judgement_is_refused_with_the_line_form() -> None:
    import look_answer
    from test_look import judged_rule_names

    lines = [
        "- Alignment: Fail — image-1.png: Static [judgement] higher than Count Fix: align them."
        if name == "Alignment"
        else f"- {name}: Pass — ok"
        for name in judged_rule_names()
    ]
    answer = "\n".join([*lines, "Image image-1.png: a row", "VERDICT: findings"])
    outcome, rules, _ = look_answer.judge(
        answer,
        ["image-1.png"],
        {"image-1.png": True},
        keys={"image-1.png": look_facts.item_keys(PAGE)},
    )
    assert outcome.startswith("not done: ")
    assert "image-1.png: Static [line] <note>" in outcome
    assert rules == []


def test_a_higher_claim_between_texts_on_one_baseline_is_disproved() -> None:
    held = look_facts.verdict("line", "Static", PAGE, "higher than Count")
    assert held is not None and held[0] is True
    assert "312" in held[1] and "Count" in held[1]


def test_a_lower_claim_between_texts_on_one_baseline_is_disproved() -> None:
    held = look_facts.verdict("line", "Count", PAGE, "lower than Static")
    assert held is not None and held[0] is True


def test_a_higher_claim_that_the_baselines_back_stays_with_the_reviewer() -> None:
    assert look_facts.verdict("line", "Static", PAGE, "higher than Lead") is None
    assert look_facts.verdict("line", "Lead", PAGE, "lower than Static") is None


def test_a_taller_claim_between_boxes_of_one_height_is_disproved() -> None:
    held = look_facts.verdict("line", "Static", PAGE, "taller than Count")
    assert held is not None and held[0] is True
    assert look_facts.verdict("line", "Tall", PAGE, "taller than Static") is None
    shorter = look_facts.verdict("line", "Static", PAGE, "shorter than Count")
    assert shorter is not None and shorter[0] is True


def test_a_claim_that_names_no_measured_text_decides_nothing() -> None:
    for note in ("", "higher than Nothing", "higher than", "sits oddly"):
        assert look_facts.verdict("line", "Static", PAGE, note) is None


def test_the_facts_list_names_a_line_key_and_no_difference_to_copy() -> None:
    text = look_facts.measured_text(PAGE)
    assert "line keys: " in text
    assert "Static" in text


def test_a_disproved_higher_claim_becomes_a_pass_and_a_true_one_stays() -> None:
    decided = look_records.decide_line(line("Static [line] higher than Count"), FRAMES)
    assert decided.startswith("Alignment: Pass — code checked: ")
    kept = line("Static [line] higher than Lead")
    assert look_records.decide_line(kept, FRAMES) == kept
