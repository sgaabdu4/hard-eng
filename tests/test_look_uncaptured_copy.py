"""A picture that never had a capture, beside an equal captured one, is no renamed capture."""

from pathlib import Path

import pytest
from test_look import good_answer, install_agent, look_project, run_look
from test_look_rename import capture, equal_pair
from test_look_renamed_stored import ready

project = pytest.fixture(look_project)


def test_a_copy_with_no_capture_stops_nothing(tmp_path: Path, project: Path) -> None:
    first, copy = equal_pair(project)
    capture(first, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    assert run_look(project, "codex", [first, copy])["outcome"] == "clean"
    assert ready(project, [first, copy]) is None
