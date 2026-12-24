"""A line-count point under a measured tag counts as judgement: the measure names no fault in a true centred claim."""

from pathlib import Path

import look_ends
import pytest
import ui_measure
from conftest import commit
from test_look import (
    PNG,
    install_agent,
    look_project,
    make_images,
    next_head,
    run_look,
)
from test_look_ends import not_counted
from test_look_facts import DESIGN, text_fact, values
from test_look_findings_cover import answer

project = pytest.fixture(look_project)

CENTRED = values(texts=[text_fact("Header line", align="center", centred=True)])
LEFT = values(texts=[text_fact("Header line", align="start", centred=False)])
TWO_LINES = "image-1.png: Header line [align] centred across two lines"
NOT_CENTRED = "image-1.png: Header line [align] the header line is not centred"


def reviewed(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    measured: dict[str, object] | None,
    text: str,
    outcome: str = "findings",
) -> list[Path]:
    """One picture with these measured values that a first read answered with this text."""
    monkeypatch.setenv("CODEX_THREAD_ID", "thread-1")
    (project / ".gitignore").write_text(".hard-eng/\n")
    (project / "DESIGN.md").write_text(DESIGN)
    commit(project, "design")
    images = make_images(project, 1)
    if measured:
        ui_measure.write_record(project, images[0], 1280, [], "/kpi", measured=measured)
    install_agent(tmp_path, "claude", 1, text)
    assert run_look(project, "codex", images)["outcome"] == outcome
    return images


def read_again(
    tmp_path: Path,
    project: Path,
    images: list[Path],
    measured: dict[str, object],
    item: str,
) -> dict[str, object]:
    """The next read of the same screen, drawn again, whose reviewer reports this item."""
    images[0].write_bytes(PNG + b"drawn again" * 4)
    next_head(project)
    ui_measure.write_record(project, images[0], 1280, [], "/kpi", measured=measured)
    install_agent(tmp_path, "claude", 1, answer(1, item))
    return run_look(project, "codex", images)


@pytest.mark.parametrize(
    ("measured", "item", "counted"),
    [(CENTRED, TWO_LINES, False), (LEFT, NOT_CENTRED, True)],
    ids=["a centred claim that is true", "a not centred claim stays measured"],
)
def test_a_centred_claim_that_the_measure_confirms_counts_as_judgement(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    measured: dict[str, object],
    item: str,
    counted: bool,
) -> None:
    images = reviewed(tmp_path, project, monkeypatch, measured, answer(1), "clean")
    second = read_again(tmp_path, project, images, measured, item)
    assert [(entry["item"], entry["reason"]) for entry in not_counted(second)] == (
        [] if counted else [(item, look_ends.NEW)]
    )
    assert second["outcome"] == ("findings" if counted else "clean")
