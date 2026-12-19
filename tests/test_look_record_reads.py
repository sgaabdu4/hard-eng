"""A look run reads each capture record file two times at most, once before the review and once after it, however many pictures and records the project holds."""

import json
from hashlib import sha256
from pathlib import Path

import look
import look_records
import pytest
import ui_measure
from conftest import commit
from project_files import keeping
from test_look import (
    good_answer,
    install_agent,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_carry import capture_reads

project = pytest.fixture(look_project)


def test_a_look_run_reads_each_capture_record_once_before_the_review_and_once_after_it(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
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


def test_look_carry_reads_captures_once_and_encodes_each_measurement_once(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    head = commit(project, "ignore captures")
    images = make_images(project, 3)
    for index, image in enumerate(images):
        ui_measure.write_record(
            project,
            image,
            390,
            [],
            "/form",
            measured={"radii": [{"at": "Button", "px": index + 1}]},
        )
    hashes = [sha256(image.read_bytes()).hexdigest() for image in images]
    files = [image.name for image in images]
    keys = look_records.image_keys(
        project, "", look.design_hash(project), hashes, False, files=files
    )
    for group in ((0, 1), (0, 2), (1, 2)):
        path = look.record_path(project, head, [hashes[index] for index in group])
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            json.dumps(
                {
                    "head": head,
                    "outcome": "clean",
                    "images": [
                        {"file": files[i], "sha256": hashes[i], "inputs": keys[i]}
                        for i in group
                    ],
                }
            )
        )
    next_head(project)
    new_head = look.git_text(project, "rev-parse", "HEAD").strip()
    reads = capture_reads(monkeypatch, [images[0].parent])
    measurements: list[object] = []
    encode = json.JSONEncoder.encode

    def counted(encoder: json.JSONEncoder, payload: object) -> str:
        raw = payload[-1] if isinstance(payload, list) and payload else payload
        if isinstance(raw, dict) and "radii" in raw:
            measurements.append(raw["radii"])
        return encode(encoder, payload)

    monkeypatch.setattr(json.JSONEncoder, "encode", counted)
    with keeping("records"):
        assert len(look_records.record_files(project, new_head)) == 3
    assert sorted(reads.values()) == [1, 1, 1]
    assert len(measurements) == 3
