"""Two equal pictures that leave their names with no look run: the stored read backs neither."""

from pathlib import Path

import pytest
from test_look import PNG, look_project, next_head
from test_look_renamed_stored import ready, two_read
from test_look_rename import capture, move

project = pytest.fixture(look_project)

GONE = (
    "Look review: the record names the picture {}, but no capture has that name now; "
    "run `python3 .hooks/hard-eng.py look <After images>` again at this commit"
)
REUSED = (
    "Look review: the record names the picture after-0.png, but the capture with that "
    "name now shows another picture; "
    "run `python3 .hooks/hard-eng.py look <After images>` again at this commit"
)


def test_both_renamed_stops(tmp_path: Path, project: Path) -> None:
    first, second = two_read(tmp_path, project)
    first = move(first, project, "x.png")
    second = move(second, project, "y.png")
    next_head(project)
    capture(first, project)
    capture(second, project)
    assert ready(project, [first, second]) == GONE.format("after-0.png")


def test_a_reused_old_name_stops(tmp_path: Path, project: Path) -> None:
    old, second = two_read(tmp_path, project)
    renamed = move(old, project, "renamed.png")
    old.write_bytes(PNG + b"other" * 4)
    next_head(project)
    for image in (old, renamed, second):
        capture(image, project)
    assert ready(project, [renamed, second]) == REUSED
