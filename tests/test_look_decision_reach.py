"""A Decision line clears only the items it covers: the exact route of the reviewed image, the exact element or measured pair, and a real date."""

import json
from pathlib import Path
from typing import cast
from unittest.mock import Mock

import look
import look_answer
import pytest
import ui_proof
from test_look import install_agent, look_project, make_images, run_look
from test_look_decision_placement import (
    ALIGN,
    GAP,
    OWNER,
    capture_record,
    decided,
    real_gap,
)
from test_look_dispute import dispute, stored
from test_look_ends import NEW, PLAN, decision_plan, ui_measure_sha
from test_look_findings_cover import answer
from test_look_full_read import head_of

project = pytest.fixture(look_project)

LEADS = "image-1.png: Close button [align] is not centred in its row"
ORDERS = "image-2.png: Close button [align] is not centred in its row"
BULK = 'Decision: `Bulk Edit` stays at the row end on `/leads` — the owner said "keep Bulk Edit at the row end on /leads" 2026-12-01'


def failing_items(
    project: Path, images: list[Path], items: list[str], routes: list[str]
) -> None:
    """Put these items in the Alignment line of the stored record of these images, and give each image its browser record with its route."""
    hashes = [ui_measure_sha(image) for image in images]
    path = look.record_path(project, head_of(project), hashes)
    record = json.loads(path.read_text())
    rules = cast(list[str], record["rules"])
    rules[:] = [
        f"Alignment: Fail — {'; '.join(items)} Fix: change it."
        if rule.startswith("Alignment")
        else rule
        for rule in rules
    ]
    no_passes: list[str] = []
    for entry in cast(list[dict[str, object]], record["images"]):
        entry["passes"] = no_passes
    path.write_text(json.dumps(record))
    for image, route in zip(images, routes, strict=True):
        capture_record(image, route)


def not_counted_items(project: Path, images: list[Path]) -> list[str]:
    record = stored(project, images)
    return [
        entry["item"] for entry in cast(list[dict[str, str]], record["not_counted"])
    ]


def pages(
    tmp_path: Path, project: Path, decision: str, items: list[str], routes: list[str]
) -> tuple[list[Path], str]:
    line = decision_plan(project, decision)
    images = make_images(project, len(items))
    install_agent(tmp_path, "claude", len(items), answer(len(items), NEW))
    run_look(project, "claude", images, extra=["--plan", PLAN])
    failing_items(project, images, items, routes)
    return images, f"{PLAN}:{line}-{line}"


def test_a_decision_clears_only_the_items_of_the_pages_it_names(
    tmp_path: Path, project: Path
) -> None:
    images, cite = pages(
        tmp_path, project, OWNER, [LEADS, ORDERS], ["/leads", "/orders"]
    )
    assert dispute(project, images, LEADS, [cite]) == 1
    assert not_counted_items(project, images) == [LEADS]
    record = stored(project, images)
    assert ORDERS in "\n".join(cast(list[str], record["rules"]))
    assert LEADS not in "\n".join(cast(list[str], record["rules"]))
    assert cast(list[dict[str, object]], record["disputes"])[-1]["items"] == [LEADS]
    head = head_of(project)
    cleared = [
        item["name"]
        for item in cast(list[dict[str, object]], record["images"])
        if head in cast(list[str], item.get("passes", []))
    ]
    assert cleared == ["image-1.png"]


def test_a_decision_for_a_placement_item_leaves_a_judgement_item_of_the_group_open(
    tmp_path: Path, project: Path
) -> None:
    judged = "image-2.png: Close button [judgement] looks heavy"
    images, cite = pages(
        tmp_path, project, OWNER, [LEADS, judged], ["/leads", "/orders"]
    )
    assert dispute(project, images, LEADS, [cite]) == 1
    assert judged in "\n".join(cast(list[str], stored(project, images)["rules"]))


def test_the_route_comes_from_the_capture_record_of_the_reviewed_image(
    tmp_path: Path, project: Path
) -> None:
    images, cite = pages(tmp_path, project, OWNER, [LEADS], ["/orders"])
    twin = images[0].with_name("a-twin.json")
    twin.write_text(
        json.dumps(
            {
                "image": "a-twin.png",
                "sha256": ui_measure_sha(images[0]),
                "route": "/leads",
            }
        )
    )
    with pytest.raises(ValueError, match="names the route and the element"):
        dispute(project, images, LEADS, [cite])


@pytest.mark.parametrize(
    ("routes", "answered"),
    [
        (["/leads"], True),
        (["/leads", "/leads"], True),
        (["/leads", ""], True),
        (["/leads", "/orders"], False),
    ],
)
def test_a_renamed_copy_takes_its_route_from_its_bytes_only_when_they_name_one_route(
    tmp_path: Path, project: Path, routes: list[str], answered: bool
) -> None:
    images, cite = pages(tmp_path, project, OWNER, [LEADS], ["/leads"])
    images[0].with_suffix(".json").unlink()
    for number, route in enumerate(routes):
        images[0].with_name(f"capture-{number}.json").write_text(
            json.dumps(
                {
                    "image": f"capture-{number}-1280.png",
                    "sha256": ui_measure_sha(images[0]),
                    "route": route,
                }
            )
        )
    if answered:
        assert dispute(project, images, LEADS, [cite]) == 0
    else:
        with pytest.raises(ValueError, match="names the route and the element"):
            dispute(project, images, LEADS, [cite])


@pytest.mark.parametrize(
    ("route", "answered"),
    [
        ("/settings", True),
        ("/settings?tab=billing", True),
        ("/settings/billing", False),
    ],
)
def test_a_decision_covers_the_page_it_names_and_no_page_below_it(
    tmp_path: Path, project: Path, route: str, answered: bool
) -> None:
    decision = OWNER.replace("/leads", "/settings")
    images, line = decided(tmp_path, project, decision, ALIGN, route)
    cite = f"{PLAN}:{line}-{line}"
    if answered:
        assert dispute(project, images, ALIGN, [cite]) == 0
    else:
        with pytest.raises(ValueError, match="names the route and the element"):
            dispute(project, images, ALIGN, [cite])


@pytest.mark.parametrize(
    ("decision", "item", "answered"),
    [
        (BULK, "image-1.png: Edit [align] is not centred", False),
        (BULK, "image-1.png: Bulk Edit [align] is not centred", True),
        (OWNER.replace("`Close button`", "Close button"), ALIGN, False),
    ],
    ids=["part of a longer name", "whole name", "no quotes"],
)
def test_a_decision_names_the_element_or_the_measured_pair_exactly(
    tmp_path: Path, project: Path, decision: str, item: str, answered: bool
) -> None:
    images, line = decided(tmp_path, project, decision, item)
    cite = f"{PLAN}:{line}-{line}"
    if answered:
        assert dispute(project, images, item, [cite]) == 0
    else:
        with pytest.raises(ValueError, match="names the route and the element"):
            dispute(project, images, item, [cite])


def test_a_decision_that_names_another_pair_does_not_answer_a_measured_pair(
    tmp_path: Path, project: Path
) -> None:
    decision = 'Decision: `Save` and `Close` may touch on `/leads` — the owner said "Save and Close may touch on /leads" 2026-12-01'
    images, cite = real_gap(tmp_path, project, decision)
    with pytest.raises(ValueError, match="names the route and the element"):
        dispute(project, images, GAP, [cite])


def test_two_captures_of_the_same_pixels_keep_their_own_routes(
    tmp_path: Path, project: Path
) -> None:
    decision = OWNER
    line = decision_plan(project, decision)
    images = make_images(project, 2)
    images[1].write_bytes(images[0].read_bytes())
    install_agent(tmp_path, "claude", 2, answer(2, NEW))
    run_look(project, "claude", images, extra=["--plan", PLAN])
    failing_items(project, images, [LEADS, ORDERS], ["/leads", "/orders"])
    cite = f"{PLAN}:{line}-{line}"
    assert dispute(project, images, LEADS, [cite]) == 1
    assert not_counted_items(project, images) == [LEADS]


def test_a_date_that_is_no_day_of_the_calendar_answers_nothing(
    tmp_path: Path, project: Path
) -> None:
    decision = OWNER.replace("2026-12-01", "2026-02-30")
    images, line = decided(tmp_path, project, decision, ALIGN)
    with pytest.raises(ValueError, match="names the route and the element"):
        dispute(project, images, ALIGN, [f"{PLAN}:{line}-{line}"])


def test_a_dispute_reads_the_rules_the_captures_and_the_images_once(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    decision = OWNER.replace("`/leads`", "`/leads`, `/orders` and `/billing`").replace(
        'on /leads"', 'on /leads, /orders and /billing"'
    )
    items = [LEADS, ORDERS, LEADS.replace("image-1", "image-3")]
    images, cite = pages(
        tmp_path, project, decision, items, ["/leads", "/orders", "/billing"]
    )
    names = Mock(wraps=look_answer.reviewer_measured_names)
    records = Mock(wraps=ui_proof.browser_record_files)
    hashing = Mock(wraps=look.sha256)
    monkeypatch.setattr(look_answer, "reviewer_measured_names", names)
    monkeypatch.setattr(ui_proof, "browser_record_files", records)
    monkeypatch.setattr(look, "sha256", hashing)
    assert dispute(project, images, LEADS, [cite]) == 0
    assert names.call_count == 1
    assert records.call_count == 1
    bytes_of_images = {image.read_bytes() for image in images}
    assert [
        c.args[0] for c in hashing.call_args_list if c.args[0] in bytes_of_images
    ] == [image.read_bytes() for image in images]
