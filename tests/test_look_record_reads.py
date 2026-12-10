"""A look run reads each capture record file two times at most, once before the review and once after it, however many pictures and records the project holds."""

from pathlib import Path

import pytest
from conftest import commit
from test_look import good_answer, install_agent, look_project, make_images, run_look
from test_look_carry import capture_reads

project = pytest.fixture(look_project)


def test_a_look_run_reads_each_capture_record_once_before_the_review_and_once_after_it(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_measure

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 5)
    others = [project / f".hard-eng/browser/other-{n}.png" for n in range(25)]
    for number, image in enumerate([*images, *others]):
        if image in others:
            image.write_bytes(images[0].read_bytes() + bytes([number]) * 8)
        ui_measure.write_record(
            project,
            image,
            1280,
            [],
            "/kpi",
            measured={"radii": [{"at": "Go", "px": 6}]},
        )
    install_agent(tmp_path, "claude", 5, good_answer(5))
    reads = capture_reads(monkeypatch, [project / ".hard-eng/browser"])
    run_look(project, "claude", images)
    assert len(reads) == 30
    assert max(reads.values()) == 2
