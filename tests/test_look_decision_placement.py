"""A Decision line of the owner also answers a measured item of a placement kind (far, align, gap) when it names the route and the element and holds a date."""

import json
from pathlib import Path
from typing import cast

import look
import look_records
import pytest
from test_look import install_agent, look_project, make_images, run_look
from test_look_dispute import dispute, stored
from test_look_ends import CHOICE, NEW, PLAN, decision_plan, ui_measure_sha
from test_look_facts import values
from test_look_findings_cover import answer
from test_look_full_read import head_of
from test_look_reach import PAGE

project = pytest.fixture(look_project)

ALIGN = "image-1.png: Close button [align] is not centred in its row"
TAP = "image-1.png: Close button [tap] is too small"
OWNER = 'Decision: `Close button` stays at the row end on `/leads` — the owner said "keep the Close button at the row end on /leads" 2026-12-01'


def capture_record(
    image: Path,
    route: str,
    measured: dict[str, object] | None = None,
    commit: str = "",
) -> None:
    """Give the image its browser capture record with this route; a record with measured values is a capture of the commit."""
    record: dict[str, object] = {
        "image": image.name,
        "sha256": ui_measure_sha(image),
        "route": route,
    }
    if measured is not None:
        record.update(measured=measured, commit=commit, width=1280, findings=[])
    image.with_suffix(".json").write_text(json.dumps(record))


TOUCHING = values(gaps=[{"at": "Save", "to": "Cancel", "px": 0, "axis": "y"}])
GAP = "image-1.png: Save to Cancel [gap] chips touch"


def real_gap(tmp_path: Path, project: Path, decision: str) -> tuple[list[Path], str]:
    """A look run whose capture record holds the measured pair Save to Cancel, so that normal look keeps the gap item as a Fail; returns the images and the cite of the Decision line."""
    line = decision_plan(project, decision)
    images = make_images(project, 1)
    capture_record(images[0], "/leads", TOUCHING, head_of(project))
    install_agent(tmp_path, "claude", 1, answer(1, GAP))
    found = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert found["outcome"] == "findings"
    assert GAP in "\n".join(cast(list[str], found["rules"]))
    return images, f"{PLAN}:{line}-{line}"


def failing_item(project: Path, images: list[Path], item: str, route: str) -> None:
    """Replace the judgement item of the stored record with this measured item, and give the image its browser record with this route."""
    path = look.record_path(project, head_of(project), [ui_measure_sha(images[0])])
    record = json.loads(path.read_text())
    rules = cast(list[str], record["rules"])
    rules[:] = [
        rule.replace(NEW, item) if rule.startswith("Alignment") else rule
        for rule in rules
    ]
    path.write_text(json.dumps(record))
    capture_record(images[0], route)


def stamped_far(project: Path, images: list[Path], route: str) -> str:
    """Replace the Alignment line of the stored record with the Fail line that code writes for a far control, and return its item."""
    from look_answer import fail_parts
    from look_ends import held

    path = look.record_path(project, head_of(project), [ui_measure_sha(images[0])])
    record = json.loads(path.read_text())
    line = look_records.decide_line(
        "Alignment: Fail — image-1.png: Pay rent [far] far from its text Fix: move it.",
        {"image-1.png": PAGE},
    )
    rules = cast(list[str], record["rules"])
    rules[:] = [line if rule.startswith("Alignment") else rule for rule in rules]
    path.write_text(json.dumps(record))
    capture_record(images[0], route)
    return held(fail_parts(line)[0][0])


def decided(
    tmp_path: Path, project: Path, decision: str, item: str, route: str = "/leads"
) -> tuple[list[Path], int]:
    line = decision_plan(project, decision)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    found = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert found["outcome"] == "findings"
    failing_item(project, images, item, route)
    return images, line


def test_a_far_item_that_code_stamped_is_answered_by_a_decision_that_names_its_route_and_element(
    tmp_path: Path, project: Path
) -> None:
    decision = OWNER.replace("Close button", "Pay rent")
    line = decision_plan(project, decision)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    run_look(project, "claude", images, extra=["--plan", PLAN])
    item = stamped_far(project, images, "/leads")
    assert " — code:" in item
    assert dispute(project, images, item, [f"{PLAN}:{line}-{line}"]) == 0
    record = stored(project, images)
    assert record["outcome"] == "clean"
    reason = f"answered by owner decision {PLAN}:{line}"
    assert record["not_counted"] == [
        {"rule": "Alignment", "item": item, "reason": reason}
    ]
    block = look.block_text(record)
    assert f"- not counted: Alignment: {item} ({reason})" in block
    assert look.block_problem(block, 1) is None


def test_an_align_item_is_answered_the_same_way(tmp_path: Path, project: Path) -> None:
    images, line = decided(tmp_path, project, OWNER, ALIGN)
    assert dispute(project, images, ALIGN, [f"{PLAN}:{line}-{line}"]) == 0
    assert stored(project, images)["outcome"] == "clean"


def test_a_gap_item_on_a_measured_pair_that_look_kept_is_answered_by_a_decision_naming_both_controls(
    tmp_path: Path, project: Path
) -> None:
    decision = 'Decision: `Save` and `Cancel` may touch on `/leads` — the owner said "Save and Cancel may touch on /leads" 2026-12-01'
    images, cite = real_gap(tmp_path, project, decision)
    assert dispute(project, images, GAP, [cite]) == 0
    assert stored(project, images)["outcome"] == "clean"


@pytest.mark.parametrize("kind", ["tap", "size", "colour", "radius", "weight"])
def test_an_item_of_another_measured_kind_with_a_matching_decision_still_fails(
    tmp_path: Path, project: Path, kind: str
) -> None:
    item = TAP.replace("[tap]", f"[{kind}]")
    images, line = decided(tmp_path, project, OWNER, item)
    with pytest.raises(ValueError, match="only a judgement item"):
        dispute(project, images, item, [f"{PLAN}:{line}-{line}"])
    assert stored(project, images)["outcome"] == "findings"


@pytest.mark.parametrize("rule", ["Accessibility", "Hierarchy"])
def test_an_item_of_an_owner_check_is_never_answered_by_a_decision(
    tmp_path: Path, project: Path, rule: str
) -> None:
    images, line = decided(tmp_path, project, OWNER, ALIGN)
    path = look.record_path(project, head_of(project), [ui_measure_sha(images[0])])
    record = json.loads(path.read_text())
    rules = cast(list[str], record["rules"])
    rules[:] = [
        f"{rule}: Fail — measured: {ALIGN} Fix: change it."
        if text.startswith(rule)
        else text
        for text in rules
    ]
    path.write_text(json.dumps(record))
    with pytest.raises(ValueError, match="an owner check decides this line"):
        dispute(project, images, ALIGN, [f"{PLAN}:{line}-{line}"])


@pytest.mark.parametrize(
    ("decision", "route"),
    [
        (
            'Decision: `Close button` stays at the row end on `/orders` — the owner said "keep the Close button at the row end on /orders" 2026-12-01',
            "/leads",
        ),
        (
            'Decision: `Save link` stays at the row end on `/leads` — the owner said "keep the Save link at the row end on /leads" 2026-12-01',
            "/leads",
        ),
        (
            'Decision: `Close button` stays at the row end on `/leads` — the owner said "keep the Close button at the row end on /leads"',
            "/leads",
        ),
        (OWNER, "/orders"),
        (OWNER, ""),
        (
            'Decision: `Close button` stays at the row end on /orders — the owner said "keep the Close button at the row end on /leads" 2026-12-01',
            "/orders",
        ),
    ],
    ids=[
        "other route",
        "other element",
        "no date",
        "image on another route",
        "no route",
        "bare route",
    ],
)
def test_a_decision_that_misses_the_route_the_element_or_the_date_answers_nothing(
    tmp_path: Path, project: Path, decision: str, route: str
) -> None:
    images, line = decided(tmp_path, project, decision, ALIGN, route)
    with pytest.raises(ValueError, match="no cited Decision line answers"):
        dispute(project, images, ALIGN, [f"{PLAN}:{line}-{line}"])
    assert stored(project, images)["outcome"] == "findings"


ROUTED = 'Decision: `the close dialog asks for a note` stays on `/leads` — the owner said "keep it on /leads: the close dialog asks for a note" 2026-12-01'


@pytest.mark.parametrize(
    ("decision", "route", "cleared"),
    [
        (ROUTED, "/orders", False),
        (ROUTED, "", False),
        (ROUTED, "/leads", True),
        (CHOICE, "/orders", True),
    ],
    ids=["other-route", "unknown-route", "same-route", "no-route-in-the-line"],
)
def test_a_decision_that_names_a_route_answers_a_judgement_item_only_on_that_route(
    tmp_path: Path, project: Path, decision: str, route: str, cleared: bool
) -> None:
    images, line = decided(tmp_path, project, decision, NEW, route)
    cite = [f"{PLAN}:{line}-{line}"]
    if cleared:
        assert dispute(project, images, NEW, cite) == 0
    else:
        with pytest.raises(ValueError, match="no cited Decision line answers"):
            dispute(project, images, NEW, cite)
    assert stored(project, images)["outcome"] == ("clean" if cleared else "findings")
