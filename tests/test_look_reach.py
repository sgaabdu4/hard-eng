"""Code decides a claim that a control sits far from its text, from the measured gap and row width, and refuses the same claim as a judgement."""

import look_answer
import look_facts
import look_records
from test_look import judged_rule_names
from test_look_facts import values
from test_look_keys import keyed
from ui_capture import WIDTHS
from ui_measure import LIMITS

STRIP = {"at": "Call tenant", "to": "412 3rd Ave", "gap": 190, "row": 340}
TABLE = {"at": "Pay rent", "to": "Unit 4", "gap": 1050, "row": 1200}
NEXT_TO = {"at": "Open unit", "to": "Unit 4", "gap": 8, "row": 1200}
HALF = {"at": "Edge case", "to": "Unit 4", "gap": 600, "row": 1200}
PAGE = values(reach=[STRIP, TABLE, NEXT_TO, HALF])
MARKS = [{"at": name, "grouped": True} for name in ("Ask", "Notifications", "Logout")]
SAMPLE = "image-1.png: Call tenant [judgement] sits across a wide blank span from the number Fix: put the button at the left"
FAR = "far from its text"


def judged(
    item: str, measured: dict[str, object] | None = PAGE
) -> tuple[str, list[str]]:
    lines = [
        f"- {name}: Fail — {item}" if name == "Alignment" else f"- {name}: Pass — ok"
        for name in judged_rule_names()
    ]
    answer = "\n".join([*lines, "Image image-1.png: a panel", "VERDICT: findings"])
    outcome, rules, _ = look_answer.judge(
        answer,
        ["image-1.png"],
        {"image-1.png": True},
        keys=keyed(measured) if measured is not None else {"image-1.png": {}},
    )
    return outcome, rules


def decided(key: str, note: str = FAR, measured: dict[str, object] = PAGE) -> str:
    line = f"Alignment: Fail — image-1.png: {key} [far] {note} Fix: move it."
    return look_records.decide_line(line, {"image-1.png": measured})


def test_a_control_is_far_from_its_text_only_in_a_wide_row_and_past_half_of_it() -> (
    None
):
    facts = {fact.key: fact for fact in look_facts.reach_facts(PAGE)}
    assert {key: fact.ok for key, fact in facts.items()} == {
        "Call tenant": True,
        "Pay rent": False,
        "Open unit": True,
        "Edge case": True,
    }
    assert (
        "190 px" in facts["Call tenant"].line and "340 px" in facts["Call tenant"].line
    )
    assert f"{LIMITS['wide_row_px']} px" in facts["Pay rent"].why
    narrow = values(reach=[{**TABLE, "row": LIMITS["wide_row_px"]}])
    assert look_facts.reach_facts(narrow)[0].ok is True
    wide = values(reach=[{**TABLE, "row": LIMITS["wide_row_px"] + 1}])
    assert look_facts.reach_facts(wide)[0].ok is False
    assert look_facts.item_keys(PAGE)["far"] >= {"Call tenant", "Pay rent"}


def test_the_wide_row_limit_is_the_middle_capture_width() -> None:
    assert LIMITS["wide_row_px"] == WIDTHS[1]


def test_a_far_claim_is_disproved_in_a_narrow_strip_and_stands_in_a_wide_row() -> None:
    passed = decided("Call tenant")
    assert passed.startswith("Alignment: Pass — code checked: "), passed
    assert "190 px" in passed
    stands = decided("Pay rent")
    assert stands.startswith("Alignment: Fail — image-1.png: Pay rent [far]"), stands
    assert " — code: " in stands and "1050 px" in stands
    assert decided("Open unit").startswith("Alignment: Pass — code checked: ")
    assert decided("Edge case", "pushed to the far side of a wide row").startswith(
        "Alignment: Pass — code checked: "
    )


def test_a_far_claim_written_as_a_judgement_is_refused_with_the_form_to_write() -> None:
    for note in (
        "sits across a wide blank span from the number",
        "is far from its text",
        "is pushed to the far side of a wide row",
        "sits far away from the title",
        "floats over a large gap from the label",
    ):
        outcome, rules = judged(
            f"image-1.png: Call tenant {note} [judgement] Fix: move it"
        )
        assert outcome.startswith("not done: "), note
        assert "states a claim about a measured element" in outcome, note
        assert "image-1.png: Call tenant [far] <note>" in outcome, note
        assert rules == [], note
    outcome, rules = judged(SAMPLE)
    assert outcome.startswith("not done: ")
    assert rules == []
    named = judged(f"image-1.png: Pay rent [far] {FAR} Fix: move it")
    assert named[0] == "findings"
    assert any(line.startswith("Alignment: Fail") for line in named[1])


def test_a_note_that_is_no_distance_claim_stays_a_judgement() -> None:
    for note in (
        "Call tenant is far from clear",
        "Call tenant label wraps to two lines",
        "Call tenant sits at the far end of the table of totals",
        "Call tenant is far from the icon",
        "Call tenant is pushed to the far side of the screen",
        "Call tenant opens a wide dialog",
        "a wide gap between the cards",
        "the far column holds numbers",
    ):
        outcome, _ = judged(f"image-1.png: {note} [judgement] Fix: change it")
        assert not outcome.startswith("not done: "), note


def test_a_far_claim_on_a_control_with_no_reach_fact_cannot_stand() -> None:
    top_bar = values(reach=[*MARKS, STRIP, TABLE])
    for key in ("Ask", "Notifications", "Logout"):
        assert key not in look_facts.item_keys(top_bar)["far"]
        for item in (
            f"image-1.png: {key} [far] {FAR} Fix: move it",
            f"image-1.png: {key} [judgement] is {FAR} Fix: move it",
            f"image-1.png: {key} [judgement] sits across a wide blank span from the brand Fix: move it",
        ):
            outcome, rules = judged(item, top_bar)
            assert outcome.startswith("not done: "), item
            assert "no reach fact" in outcome, item
            assert rules == [], item
        line = f"Alignment: Fail — image-1.png: {key} [far] {FAR} Fix: move it."
        assert " — code: " not in look_records.decide_line(
            line, {"image-1.png": top_bar}
        )
    none_wide = values(reach=MARKS)
    covered = next(
        line
        for line in look_facts.measured_text(none_wide).split("\n")
        if line.startswith("far:")
    )
    assert "no control with text before it" in covered, covered
    assert (
        judged("image-1.png: Ask [judgement] is too dim Fix: darker", top_bar)[0]
        == "findings"
    )


def test_a_far_claim_never_borrows_the_fact_of_a_control_with_the_same_name() -> None:
    both = values(
        reach=[
            {"at": "Edit", "grouped": True},
            {"at": "Edit", "to": "Unit 4", "gap": 1050, "row": 1200},
        ]
    )
    assert look_facts.item_keys(both)["far"] == {"Edit #2"}
    assert look_facts.grouped_names(both) == {"Edit", "Edit #1"}
    for item in (
        f"image-1.png: Edit [far] {FAR} Fix: move it",
        f"image-1.png: Edit [judgement] is {FAR} Fix: move it",
    ):
        outcome, _ = judged(item, both)
        assert outcome.startswith("not done: "), item
    named = judged(f"image-1.png: Edit #2 [far] {FAR} Fix: move it", both)
    assert named[0] == "findings"


def test_a_note_about_where_a_control_sits_in_a_row_is_no_far_claim_on_another_control() -> (
    None
):
    top_bar = values(reach=[*MARKS, STRIP])
    note = "Delete draft at the far end of the row permanently deletes the draft"
    outcome, rules = judged(f"image-1.png: {note} [judgement] Fix: confirm it", top_bar)
    assert outcome == "findings"
    assert any(line.startswith("Alignment: Fail") for line in rules)


def test_an_unnamed_control_or_an_old_record_leaves_the_claim_to_the_reviewer() -> None:
    old = values()
    listed = look_facts.measured_text(old)
    assert "far: no reach facts in this record, so code does not decide far" in listed
    assert "far" not in look_facts.item_keys(old)
    assert look_facts.verdict("far", "Call tenant", old, FAR) is None
    outcome, rules = judged(SAMPLE, old)
    assert outcome == "findings"
    assert any(line.startswith("Alignment: Fail") for line in rules)
    line = f"Alignment: Fail — image-1.png: Call tenant [far] {FAR} Fix: move it."
    assert look_records.decide_line(line, {"image-1.png": old}) == line
    text = look_facts.measured_text(PAGE)
    assert (
        "far: checked for all 4 controls with text before them: 1 far from it" in text
    )
    assert "- Pay rent: " in text
