"""A full read of a picture that was read before counts a new item that quotes a design line added or changed since that read, as a design-delta read does."""

import random
from pathlib import Path

import pytest
from look_answer import QUOTE_PLACE, Item, reviewer_measured_names, rule_refusal
from test_look import PNG, look_project
from test_look_design_delta import (
    ADDED,
    OLD,
    add_line,
    clean_round,
    fail_line,
    item,
    next_round,
    not_counted,
)

project = pytest.fixture(look_project)

NEW = "new in a closing read"
NOTE = "This closing read may also add a new [judgement] item"


@pytest.mark.parametrize("how", ["changed-bytes", "all"])
def test_a_full_read_counts_a_quoted_new_item(
    tmp_path: Path,
    project: Path,
    capsys: pytest.CaptureFixture[str],
    how: str,
) -> None:
    images = clean_round(tmp_path, project, count=1)
    add_line(project)
    extra = ["--all"] if how == "all" else []
    if not extra:
        images[0].write_bytes(PNG + b"changed" * 4)
    counted = item(1, "status chip", ADDED)
    dropped = item(1, "card shadow", OLD)
    capsys.readouterr()
    record, prompt = next_round(
        tmp_path, project, images, {"Alignment": f"{counted}; {dropped}"}, extra
    )
    assert NOTE in prompt and f"DESIGN.md: {ADDED}" in prompt
    assert QUOTE_PLACE in prompt and OLD in prompt
    assert counted in fail_line(record, "Alignment")
    assert not_counted(record) == [
        {"rule": "Alignment", "item": dropped, "reason": NEW}
    ]
    assert "needs no fix only when the result lists it" in capsys.readouterr().out


def test_a_full_read_with_no_design_change_names_no_lines(
    tmp_path: Path, project: Path
) -> None:
    images = clean_round(tmp_path, project, count=1)
    add_line(project)
    next_round(tmp_path, project, images, {})
    images[0].write_bytes(PNG + b"changed" * 4)
    counted = item(1, "status chip", ADDED)
    record, prompt = next_round(tmp_path, project, images, {"Alignment": counted})
    assert NOTE not in prompt
    assert [entry["reason"] for entry in not_counted(record)] == [NEW]


def test_a_quoted_size_in_an_item_of_a_full_read_names_the_place_of_the_quote() -> None:
    line = 'Craft: Fail — image-1.png: chip [judgement] breaks "24px high" Fix: a.'

    def quoted(quote: str) -> bool:
        return quote == "24px high"

    cited = {"image-1.png": quoted}
    refusal = rule_refusal([line], ["image-1.png"], cited=cited)
    assert refusal and f". For a changed design line: {QUOTE_PLACE}" in refusal


def test_a_full_read_never_counts_less_than_a_delta_read() -> None:
    from look_ends import Ends, design_delta

    words = ["Cards use borders.", "Chips are tall.", "All icons have labels.", ""]
    quotes = [f'breaks "{word.rstrip(".")}"' for word in words if word]
    pick = random.Random(1565)
    frame = "image-1.png"
    counted = 0
    for _ in range(2000):
        old, new = ("\n".join(pick.choices(words, k=4)) for _ in range(2))
        delta = design_delta([("DESIGN.md", old)], [("DESIGN.md", new)])
        element = pick.choice(["chip", "card"])
        label = pick.choice(["Alignment", "Craft", *reviewer_measured_names()])
        kind = pick.choice(["judgement", "gap"])
        found = Item("", frame, element, kind, "")
        said = f"{pick.choice(quotes)} {pick.choice(['', 'looks off'])}"
        shared = {
            "closing": frozenset({frame}) if pick.random() < 0.8 else frozenset(),
            "untouched": frozenset({frame}) if pick.random() < 0.2 else frozenset(),
            "points": frozenset({(label, frame, "card")}),
        }
        in_delta = Ends(**shared, delta={frame: delta} if shared["closing"] else {})
        in_full = Ends(**shared, added={frame: delta} if shared["closing"] else {})
        if in_delta.reason(label, found, said) is None:
            counted += 1
            assert in_full.reason(label, found, said) is None
    assert counted > 500
