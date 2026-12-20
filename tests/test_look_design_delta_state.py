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
    prompt_text,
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


def two_folders(
    tmp_path: Path, project: Path, first: str
) -> tuple[dict[str, Path], list[Path]]:
    """settings.png in a phone and a tablet folder, other bytes and no capture record, read clean with `first` sent first."""
    designed(project)
    images = {}
    for folder in ("phone", "tablet"):
        (project / folder).mkdir()
        images[folder] = project / folder / "settings.png"
        images[folder].write_bytes(PNG + folder.encode())
    order = [images[first], *(path for name, path in images.items() if name != first)]
    install_agent(tmp_path, "claude", 2, good_answer(2))
    assert run_look(project, "claude", order)["outcome"] == "clean"
    return images, order


@pytest.mark.parametrize("first", ["phone", "tablet"])
def test_one_file_name_in_two_folders_keeps_its_design_delta_read_in_any_order(
    tmp_path: Path, project: Path, first: str
) -> None:
    images = two_folders(tmp_path, project, first)[0]
    add_line(project)
    counted = item(1, "status chip", ADDED)
    record, _ = next_round(
        tmp_path, project, [images["tablet"]], {"Alignment": counted}
    )
    assert record["outcome"] == "findings"
    assert counted in fail_line(record, "Alignment")


def test_a_skipped_picture_beside_a_carried_rename_keeps_the_next_rename_counted(
    tmp_path: Path, project: Path
) -> None:
    import ui_measure
    from test_look_rename import KEPT, NEW, design, first_read, move, new_item

    image = first_read(tmp_path, project)
    design(project, KEPT)
    image = move(image, project, "s-390.png")
    skipped = image.with_name("comp.png")
    skipped.write_bytes(PNG + b"comp")
    findings: list[dict[str, object]] = [{"rule": "text-size", "at": "Hint"}]
    ui_measure.write_record(
        project, skipped, 1280, findings, "/leads", measured=MEASURED
    )
    entries = run_look(project, "codex", [image, skipped])["images"]
    assert isinstance(entries, list) and "carried_from" in entries[0]
    design(project, KEPT, NEW)
    image = move(image, project, "t-390.png")
    install_agent(tmp_path, "claude", 1, new_item(NEW.rstrip(".")))
    record = run_look(project, "codex", [image])
    assert record["outcome"] == "findings"
    assert f'"{NEW.rstrip(".")}"' in fail_line(record, "Design system")


def test_a_first_design_document_gives_a_design_delta_read_of_all_its_lines(
    tmp_path: Path, project: Path
) -> None:
    from conftest import commit
    from test_look_design_delta import DELTA_NOTE

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "start")
    image = make_images(project, 1)[0]
    install_agent(tmp_path, "claude", 1, good_answer(1))
    first = run_look(project, "claude", [image])
    assert first["outcome"] == "clean" and "design_doc" not in first
    (project / "DESIGN.md").write_text(f"# Design\n\n## Overview\n{ADDED}\n")
    commit(project, "design")
    counted = item(1, "status chip", ADDED)
    record, prompt = next_round(tmp_path, project, [image], {"Alignment": counted})
    assert DELTA_NOTE in prompt and ADDED in prompt
    assert counted in fail_line(record, "Alignment")


def tablet_point_again(
    tmp_path: Path, project: Path, first: str, last: str, phone: bytes = b""
) -> None:
    """The tablet's open point counts in a later read with the other first, and new `phone` bytes when given."""
    from test_look_design_delta import answer

    images, order = two_folders(tmp_path, project, first)
    add_line(project)
    point = item(order.index(images["tablet"]) + 1, "status chip", ADDED)
    record, _ = next_round(tmp_path, project, order, {"Alignment": point})
    assert point in fail_line(record, "Alignment")
    add_line(project, line="Rows keep their filler number.")
    if phone:
        images["phone"].write_bytes(PNG + phone)
    order = sorted(images.values(), key=lambda path: path.parent.name != last)
    frame = order.index(images["tablet"]) + 1
    point = item(frame, "status chip", ADDED)
    still = f"Recheck R1: still shown. {point}"
    log = install_agent(tmp_path, "claude", 2, answer(2, {"Alignment": point}, still))
    log.unlink(missing_ok=True)
    record = run_look(project, "claude", order)
    recheck = (
        f"R1: Alignment: Fail — {point} Fix: change it. (frames: image-{frame}.png)"
    )
    assert recheck in prompt_text(log)
    assert record["outcome"] == "findings"
    assert point in fail_line(record, "Alignment")


@pytest.mark.parametrize("first", ["phone", "tablet"])
def test_an_open_point_on_one_of_two_same_named_files_counts_again_in_any_order(
    tmp_path: Path, project: Path, first: str
) -> None:
    tablet_point_again(tmp_path, project, first, first)


@pytest.mark.parametrize("first", ["phone", "tablet"])
@pytest.mark.parametrize("last", ["phone", "tablet"])
def test_a_recaptured_file_never_takes_the_open_point_of_its_same_named_twin(
    tmp_path: Path, project: Path, first: str, last: str
) -> None:
    tablet_point_again(tmp_path, project, first, last, b"recaptured phone")
