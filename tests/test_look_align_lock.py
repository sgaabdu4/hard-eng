"""Code disproves a false alignment claim and never fails a text for how it is aligned: whether a text must be centred is the reviewer's reading of DESIGN.md."""

import hashlib
import json
from pathlib import Path
from typing import cast

import look
import look_dispute
import look_facts
import look_records
import pytest
import ui_measure
from challenge import git_text
from conftest import commit
from test_look import (
    good_answer,
    install_agent,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_cite import judged
from test_look_facts import DESIGN, control, text_fact, values

project = pytest.fixture(look_project)

LEFT = values(texts=[text_fact("Header line", 14, align="start", centred=False)])
MIDDLE = values(texts=[text_fact("Header line", 14, align="center", centred=True)])
BARE = "image-1.png: Header line [align] Fix: centre it"
QUOTED = (
    'image-1.png: Header line [align] breaks "Header line: text is centred above the list" '
    "Fix: centre it"
)
STAMPED = "image-1.png: Header line [align] — code: text-align start, not centred in its parent"
OLD_LINE = f"Design system: Fail — {STAMPED} Fix: bring each item to its measured limit"
FIX_ITEMS = {
    "size": (
        "Hint",
        values(texts=[text_fact("Hint", 10.5, under=True)]),
        "text is 10.5 px, under the 11 px floor",
    ),
    "tap": (
        "Save",
        values(sizes={"controls": [control("Save", 60, 30)]}),
        "control is 60x30 px, under its 44 px floor",
    ),
    "far": (
        "Call tenant",
        values(reach=[{"at": "Call tenant", "to": "412", "gap": 500, "row": 900}]),
        "control is 500 px from its text in a 900 px row, far: far means a row over 768 px and a gap over 50% of it",
    ),
}


def test_a_no_claim_align_item_on_a_left_text_is_no_code_fail() -> None:
    assert look_facts.verdict("align", "Header line", LEFT) is None
    assert look_facts.verdict("align", "Header line", LEFT, "not centred") is None
    assert look_facts.decided_by_code("align") is False
    line = f"Design system: Fail — {QUOTED}."
    assert look_records.decide_line(line, {"image-1.png": LEFT}) == line


def test_a_no_claim_align_design_fail_needs_a_quote_and_then_stands() -> None:
    bare = judged(BARE, measured=LEFT)[0]
    assert bare.startswith("not done: ")
    assert "cites no source" in bare
    outcome, rules = judged(QUOTED, measured=LEFT)
    assert outcome == "findings", outcome
    decided = look_records.decide_line(
        next(line for line in rules if line.startswith("Design system: Fail")),
        {"image-1.png": LEFT},
    )
    assert " — code:" not in decided
    record: dict[str, object] = {"outcome": "findings", "rules": [decided]}
    item = QUOTED.partition(" Fix:")[0]
    assert [found.label for found in look_dispute.locate(record, item)[0]] == [
        "Design system"
    ]


def test_a_no_claim_align_item_on_a_centred_text_is_a_code_pass() -> None:
    found = look_facts.verdict("align", "Header line", MIDDLE)
    assert found == (True, "text-align center, centred in its parent")
    line = f"Design system: Fail — {BARE}."
    assert look_records.decide_line(line, {"image-1.png": MIDDLE}).startswith(
        "Design system: Pass — code checked: image-1.png: Header line [align]"
    )


def test_a_centred_claim_is_still_disproved_by_a_text_that_is_not_centred() -> None:
    assert look_facts.verdict("align", "Header line", LEFT, "centred") == (
        True,
        "text-align start, not centred in its parent",
    )
    assert look_facts.verdict("align", "Header line", MIDDLE, "centred") is None


@pytest.mark.parametrize("kind", sorted(FIX_ITEMS))
def test_size_tap_and_far_stay_decided_by_code_and_refused_by_the_dispute(
    kind: str,
) -> None:
    element, measured, why = FIX_ITEMS[kind]
    assert look_facts.decided_by_code(kind) is True
    found = look_facts.verdict(kind, element, measured)
    assert found == (False, why)
    line = f"Design system: Fail — image-1.png: {element} [{kind}] Fix: change it."
    decided = look_records.decide_line(line, {"image-1.png": measured})
    assert f"image-1.png: {element} [{kind}] — code: {why}" in decided
    record: dict[str, object] = {"outcome": "findings", "rules": [decided]}
    item = f"image-1.png: {element} [{kind}] — code: {why}"
    with pytest.raises(ValueError, match="code decides this item"):
        look_dispute.locate(record, item)


def test_no_other_kind_gives_a_code_fail_without_a_fixed_limit() -> None:
    limited = set(look_facts.NOTES)
    assert limited == {"size", "tap", "far"}
    for kind in look_facts.FACTS:
        assert look_facts.decided_by_code(kind) is (kind in limited), kind


def test_a_stored_align_code_fail_no_longer_blocks_a_dispute() -> None:
    record: dict[str, object] = {"outcome": "findings", "rules": [OLD_LINE]}
    found, _ = look_dispute.locate(record, STAMPED)
    assert [item.label for item in found] == ["Design system"]


@pytest.mark.parametrize("measured", [LEFT, MIDDLE], ids=["left", "centred"])
def test_a_stored_align_code_fail_is_not_listed_or_carried(
    measured: dict[str, object],
) -> None:
    frames: dict[str, dict[str, object] | None] = {"image-1.png": measured}
    assert look_records.earlier_split(OLD_LINE, frames) == ("", [])


def test_the_next_look_run_does_not_carry_a_stored_align_code_fail(
    tmp_path: Path, project: Path
) -> None:
    (project / "DESIGN.md").write_text(DESIGN)
    commit(project, "design")
    (image,) = make_images(project, 1)
    ui_measure.write_record(project, image, 1280, [], "/kpi", measured=LEFT)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    first = run_look(project, "codex", [image])
    assert first["outcome"] == "clean"
    head = git_text(project, "rev-parse", "HEAD")
    digest = hashlib.sha256(image.read_bytes()).hexdigest()
    stored = look.record_path(project, head, [digest])
    rules = cast(list[str], first["rules"])
    first["rules"] = [OLD_LINE if r.startswith("Design system:") else r for r in rules]
    first["outcome"] = "findings"
    stored.write_text(json.dumps(first))
    next_head(project)
    ui_measure.write_record(project, image, 1280, [], "/kpi", measured=LEFT)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    second = run_look(project, "codex", [image])
    assert second["outcome"] == "clean", second["rules"]
    assert not any("[align]" in line for line in cast(list[str], second["rules"]))
