"""A look run judges the cross-page same-part clash before the review, so the reviewer reads no picture when two pages draw one part differently."""

import hashlib
import json
from pathlib import Path
from typing import cast

import pytest
from conftest import commit
from test_look import good_answer, install_agent, look_project, make_images
from test_ui_drift import part

project = pytest.fixture(look_project)


def look_two_pages(
    tmp_path: Path, project: Path, pads: tuple[int, int]
) -> tuple[dict[str, object], bool]:
    """The record of one look run on two captured pages that draw one part with these paddings, and whether the reviewer ran."""
    import look
    import ui_measure

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    for image, pad in zip(images, pads, strict=True):
        ui_measure.write_record(
            project,
            image,
            1280,
            [],
            "/kpi",
            measured={"parts": [part(pad, "/kpi")]},
        )
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    look.look_command(project, ["--host", "claude", *map(str, images)])
    head = look.git_text(project, "rev-parse", "HEAD").strip()
    hashes = [hashlib.sha256(image.read_bytes()).hexdigest() for image in images]
    record: dict[str, object] = json.loads(
        look.record_path(project, head, hashes).read_text()
    )
    return record, log.exists()


def test_a_cross_page_clash_sends_no_picture(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    record, reviewer_ran = look_two_pages(tmp_path, project, (12, 16))
    assert not reviewer_ran
    assert record["outcome"] == "findings"
    pictures = cast(list[dict[str, object]], record["images"])
    assert all(item["read"] is False for item in pictures)
    assert "draw the same part" in capsys.readouterr().out


def test_two_pages_that_draw_one_part_alike_are_sent_to_the_reviewer(
    tmp_path: Path, project: Path
) -> None:
    _, reviewer_ran = look_two_pages(tmp_path, project, (12, 12))
    assert reviewer_ran
