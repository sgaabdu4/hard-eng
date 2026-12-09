"""A reviewer that runs but opens no picture gives no verdict, so the same look run moves on to the next reviewer, and the next run starts with another one."""

import json
from pathlib import Path

import pytest
from test_look import good_answer, install_agent, look_project, make_images, run_look

project = pytest.fixture(look_project)


def delay_of(project: Path, reviewer: str) -> dict[str, object] | None:
    from challenge import common_dir, delay_path

    path = delay_path(common_dir(project))
    saved = json.loads(path.read_text()) if path.is_file() else {}
    return saved.get(reviewer)


def test_a_reviewer_that_opened_no_pictures_is_replaced_in_the_same_run_once(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agent(tmp_path, "codex", 0, good_answer(1))
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "clean"
    assert record["reviewer"] == "claude"
    assert record["skipped"] == ["not done: codex opened no pictures"]
    assert log.exists()
    delay = delay_of(project, "codex")
    assert delay is not None and delay["kind"] == "no pictures"


def test_a_look_run_where_no_reviewer_opens_the_pictures_reports_no_verdict(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agent(tmp_path, "codex", 0, good_answer(1))
    install_agent(tmp_path, "claude", 0, good_answer(1))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "not done: no verdict: no reviewer opened the pictures"
