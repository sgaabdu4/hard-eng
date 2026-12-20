"""The state of a picture for its design-delta read is its newest judged entry: a picture skipped beside it and a second file of the same name never take that state away."""

from pathlib import Path

import pytest
from test_look import (
    PNG,
    good_answer,
    install_agent,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_design_delta import (
    ADDED,
    MEASURED,
    add_line,
    captured,
    designed,
    fail_line,
    item,
    next_round,
)

project = pytest.fixture(look_project)


def test_a_skipped_picture_beside_a_held_one_keeps_its_design_delta_read(
    tmp_path: Path, project: Path
) -> None:
    import ui_measure

    designed(project)
    held, skipped = make_images(project, 2)
    captured(project, held)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "claude", [held])["outcome"] == "clean"
    next_head(project)
    captured(project, held)
    findings: list[dict[str, object]] = [{"rule": "text-size", "at": "Hint"}]
    ui_measure.write_record(
        project, skipped, 1280, findings, "/leads", measured=MEASURED
    )
    assert run_look(project, "claude", [held, skipped])["outcome"] == "findings"
    add_line(project)
    captured(project, held)
    counted = item(1, "status chip", ADDED)
    record, _ = next_round(tmp_path, project, [held], {"Alignment": counted})
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Alignment")


@pytest.mark.parametrize("first", ["phone", "tablet"])
def test_one_file_name_in_two_folders_keeps_its_design_delta_read_in_any_order(
    tmp_path: Path, project: Path, first: str
) -> None:
    designed(project)
    images = {}
    for folder in ("phone", "tablet"):
        (project / folder).mkdir()
        images[folder] = project / folder / "settings.png"
        images[folder].write_bytes(PNG + folder.encode())
    order = [images[first], *(path for name, path in images.items() if name != first)]
    install_agent(tmp_path, "claude", 2, good_answer(2))
    assert run_look(project, "claude", order)["outcome"] == "clean"
    add_line(project)
    counted = item(1, "status chip", ADDED)
    record, _ = next_round(
        tmp_path, project, [images["tablet"]], {"Alignment": counted}
    )
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Alignment")
