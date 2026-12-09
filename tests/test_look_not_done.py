"""A look run says how many pictures it sent and held back, and a not done run keeps the reads of the pictures that no problem names."""

from pathlib import Path

import pytest
from test_look import look_project
from test_look_full_read import one_image_changed

project = pytest.fixture(look_project)


def test_a_look_run_prints_how_many_pictures_it_held_back_and_sent(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    one_image_changed(tmp_path, project)
    lines = capsys.readouterr().out.splitlines()
    assert "Hard Eng: look: sent 2 of 2 pictures to the reviewer; held back 0" in lines
    assert "Hard Eng: look: sent 1 of 2 pictures to the reviewer; held back 1" in lines
