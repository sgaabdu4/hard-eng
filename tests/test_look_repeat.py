"""A finding that the prompt showed passes the answer checks when the reviewer repeats it word for word, keeps the quote that it was counted for, and a quote leaves with its last item."""

from pathlib import Path

import look_answer
import pytest
from test_look import (
    good_answer,
    install_agent,
    look_project,
    make_images,
    run_look,
)
from test_look_design_delta import (
    add_line,
    answer,
    captured,
    designed,
    fail_line,
)
from test_look_design_delta_quote import (
    LINES,
    POINT,
    repeated,
    with_lines,
)

project = pytest.fixture(look_project)

REMOVED = 'image-1.png: card [judgement] breaks "card padding 12px"'
CENTRED = "image-1.png: Save [judgement] centred on its own"
CORNERS = "image-1.png: Chip [judgement] square corners"
KEYS = {"image-1.png": {"align": frozenset({"Save"}), "radius": frozenset({"Chip"})}}
NAMES = ["image-1.png", "image-2.png"]


def judged(
    rule: str,
    part: str,
    shown: list[tuple[str, str]] | None = None,
    cited: look_answer.Cited | None = None,
) -> str:
    """What the checks say of an answer whose one Fail line under `rule` holds `part`."""
    return look_answer.judge(
        answer(2, {rule: part}),
        NAMES,
        dict.fromkeys(NAMES, True),
        design="### DESIGN.md\nCards are flat.",
        keys=KEYS,
        cited=cited,
        shown=shown or [],
    )[0]


@pytest.mark.parametrize(
    ("rule", "part"),
    [("Design system", REMOVED), ("Craft", CENTRED), ("Craft", CORNERS)],
    ids=["removed-words", "centred", "corners"],
)
def test_a_part_repeated_as_shown_is_accepted(rule: str, part: str) -> None:
    shown = [(rule, f"{rule}: Fail — {part} Fix: change it.")]
    assert judged(rule, part).startswith("not done")
    assert judged(rule, f"  {part}.", shown) == "findings"


NEAR = [
    ("Design system", REMOVED, REMOVED.replace("12px", "16px")),
    ("Design system", REMOVED, REMOVED.replace("card [", "tile [")),
    ("Design system", REMOVED, REMOVED.replace("image-1", "image-2")),
    ("Design system", REMOVED, REMOVED.replace("breaks", "still breaks")),
    ("Design system", REMOVED, REMOVED.replace("judgement", "craft")),
    ("Design system", REMOVED, f"{REMOVED} by 2px"),
    ("Design system", REMOVED, REMOVED.replace("card padding", "Card Padding")),
    ("Craft", CENTRED, CENTRED.replace("centred", "not centred")),
    ("Craft", CENTRED, CENTRED.replace("on its own", "")),
    ("Craft", CORNERS, f"{CORNERS} here"),
    ("Craft", CENTRED, f"{CENTRED}; {CORNERS}"),
    ("Craft", CENTRED, f"Text is 14px: {CENTRED}"),
]


@pytest.mark.parametrize(("rule", "stored", "said"), NEAR)
def test_a_near_repeat_is_still_refused(rule: str, stored: str, said: str) -> None:
    shown = [(rule, f"{rule}: Fail — {stored} Fix: change it.")]
    assert judged(rule, said, shown).startswith("not done")


def test_a_repeat_under_another_rule_is_still_refused() -> None:
    shown = [("Craft", f"Craft: Fail — {REMOVED} Fix: change it.")]
    assert judged("Design system", REMOVED, shown).startswith("not done")


def test_a_refused_quote_of_another_picture_names_that_picture() -> None:
    said = '"Chips are 24px high": image-1.png: chip [judgement] is taller'

    def offered(quote: str) -> bool:
        return quote == "Chips are 24px high"

    def never(quote: str) -> bool:
        return not quote

    cited = {"image-2.png": offered}
    refusal = judged("Craft", said, cited=cited)
    assert refusal.endswith(
        '. `"Chips are 24px high"` quotes a design line that the note offers '
        "for image-2.png, not for image-1.png"
    )
    own = {"image-1.png": never}
    assert "note offers" not in judged("Craft", said, cited=own)


def test_a_repeated_point_keeps_its_quote(tmp_path: Path, project: Path) -> None:
    record = repeated(tmp_path, project, LINES["size"], "closing")[1]
    quoted = f'"{LINES["size"].rstrip(".")}": {POINT}'
    assert quoted in fail_line(record, "Alignment")


def test_a_quote_leaves_with_the_last_item_of_its_line(
    tmp_path: Path, project: Path
) -> None:
    designed(project)
    images = make_images(project, 1)
    captured(project, images[0])
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    for line in ("Every card has a status chip.", "Every card has a title line."):
        add_line(project, line=line)
    captured(project, images[0])
    fails = [
        '- Craft: Fail — "Every card has a status chip": image-1.png: chip [judgement] looks off Fix: change it.',
        '- Craft: Fail — "Every card has a title line": image-1.png: Save to Cancel [gap] chips touch Fix: change it.',
    ]
    install_agent(tmp_path, "claude", 1, with_lines("Craft", fails))
    line = fail_line(run_look(project, "claude", images), "Craft")
    assert '"Every card has a status chip"' in line
    assert "title line" not in line


def test_a_quote_does_not_move_to_one_item_of_two() -> None:
    both = (
        'Craft: Fail — "Chips sit at the top right": image-1.png: chip [judgement] '
        "sits low; image-1.png: Cancel link [judgement] looks odd Fix: a."
    )
    one = "Craft: Fail — image-1.png: Cancel link [judgement] looks odd Fix: a."
    kept = look_answer.settled_quotes([one], [one], None, [("Craft", both)])
    assert kept == [one]


def test_the_offered_note_joins_only_the_line_that_holds_the_quote() -> None:
    lines = [
        "Craft: Fail — image-1.png: Save [judgement] is 14px Fix: a.",
        'Alignment: Fail — "Chips are 24px high": image-1.png: chip [judgement] low Fix: b.',
    ]

    def given(quote: str) -> bool:
        return quote == "Chips are 24px high"

    cited = {"image-2.png": given}
    refusal = look_answer.rule_refusal(
        lines,
        ["image-1.png", "image-2.png"],
        cited=cited,
        design="Chips are 24px high",
    )
    assert refusal and refusal.endswith(lines[0])
