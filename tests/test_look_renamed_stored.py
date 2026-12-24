"""A record that names a picture which no capture has any more, beside an equal picture, backs nothing until look runs again."""

from pathlib import Path

import look
import look_records
import pytest
import ui_proof
from test_look import (
    PNG,
    good_answer,
    install_agent,
    listed,
    look_project,
    next_head,
    run_look,
)
from test_look_design_delta import answer
from test_look_full_read import head_of
from test_look_rename import capture, equal_pair, move

project = pytest.fixture(look_project)

STEP = (
    "Look review: the record names the picture after-0.png, but no capture has "
    "that name now; run `python3 .hooks/hard-eng.py look <After images>` again "
    "at this commit"
)


def ready(project: Path, images: list[Path]) -> str | None:
    head = head_of(project)
    after = [image.read_bytes() for image in images]
    record = look_records.records_for(project, head)[0]
    block = look.block_text(record)
    return ui_proof.look_problem(project, head, block, after, "", "", "")


def two_read(tmp_path: Path, project: Path) -> tuple[Path, Path]:
    """A clean read of two equal captured pictures."""
    first, second = equal_pair(project)
    capture(first, project)
    capture(second, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    assert run_look(project, "codex", [first, second])["outcome"] == "clean"
    return first, second


def renamed_after_read(tmp_path: Path, project: Path) -> tuple[Path, Path]:
    """A clean read of two equal pictures, then one of them renamed with no look run."""
    first, second = two_read(tmp_path, project)
    renamed = move(first, project, "renamed.png")
    next_head(project)
    capture(renamed, project)
    capture(second, project)
    return renamed, second


def test_ready_stops_on_a_stored_name_that_no_capture_has(
    tmp_path: Path, project: Path
) -> None:
    renamed, second = renamed_after_read(tmp_path, project)
    assert ready(project, [renamed, second]) == STEP


def test_the_named_step_ends_the_refusal(tmp_path: Path, project: Path) -> None:
    renamed, second = renamed_after_read(tmp_path, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "codex", [renamed, second])
    assert record["outcome"] == "clean"
    assert [item["file"] for item in listed(record, "images")] == [
        "renamed.png",
        "after-1.png",
    ]
    assert ready(project, [renamed, second]) is None


def test_a_changed_picture_under_its_own_name_gets_no_rename_refusal(
    tmp_path: Path, project: Path
) -> None:
    first, second = equal_pair(project)
    capture(first, project)
    capture(second, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "codex", [first, second])
    first.write_bytes(PNG + b"changed" * 4)
    next_head(project)
    capture(first, project)
    capture(second, project)
    problem = ready(project, [second])
    assert problem is None or "has that name" not in problem


def test_a_dispute_stops_on_a_stored_name_that_no_capture_has(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    first, second = equal_pair(project)
    capture(first, project)
    capture(second, project)
    said = "image-2.png: the Email label [judgement] looks off"
    install_agent(tmp_path, "claude", 2, answer(2, {"Craft": said}))
    assert run_look(project, "codex", [first, second])["outcome"] == "findings"
    renamed = move(first, project, "renamed.png")
    next_head(project)
    capture(renamed, project)
    capture(second, project)
    capsys.readouterr()
    code = look.look_main(
        project,
        [
            "--host",
            "codex",
            "--dispute",
            said,
            "--cite",
            "DESIGN.md:1-3",
            str(renamed),
            str(second),
        ],
    )
    assert code == 1
    assert "no capture has that name now" in capsys.readouterr().out
