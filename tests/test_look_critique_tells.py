"""`look --critique` takes the tells that computed styles show from the measure record: a tell that DESIGN.md bans stops it before the model; any other tell goes to the reviewer with the whole Craft checklist."""

import json
from pathlib import Path

import look
import look_facts
import pytest
import ui_measure
from test_look import install_agent, look_project, make_images
from test_look_critique import GOOD_CRITIQUE, make_refs

project = pytest.fixture(look_project)
GLOW = [{"tell": "button-glow", "at": "Start free"}]
BANS = (
    "# Design\n\n## Do's and Don'ts\n- Do not use `Inter` font.\n"
    "- Do not use purple gradients or glowing buttons.\n"
)


def critique(project: Path, images: list[Path]) -> int:
    refs = make_refs(project, 1)
    return look.look_command(
        project,
        [
            "--host",
            "codex",
            "--critique",
            "--refs",
            str(refs[0]),
            "--",
            *map(str, images),
        ],
    )


def measured(project: Path, images: list[Path], tells: list[dict[str, str]]) -> None:
    for image in images:
        ui_measure.write_record(
            project, image, 1280, [], "/", measured={"tells": tells}
        )


def test_a_recorded_tell_stops_the_critique_before_the_model(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    (project / "DESIGN.md").write_text(BANS)
    images = make_images(project, 2)
    measured(project, images[:1], GLOW)
    measured(project, images[1:], [])
    log = install_agent(tmp_path, "claude", 0, GOOD_CRITIQUE)
    assert critique(project, images) == 1
    assert not log.exists()
    shown = capsys.readouterr().out
    assert "after-0.png: a button with a coloured glow (Start free)" in shown


def test_a_tell_that_design_md_allows_goes_to_the_reviewer_with_every_tell(
    tmp_path: Path, project: Path
) -> None:
    (project / "DESIGN.md").write_text(
        "# Design\n\n## Do's and Don'ts\n- Use the brand glow.\n"
    )
    images = make_images(project, 1)
    measured(project, images, GLOW)
    log = install_agent(
        tmp_path, "claude", 0, GOOD_CRITIQUE, read_names=["ref-1.png", "image-1.png"]
    )
    assert critique(project, images) == 0
    assert "glowing buttons" in json.loads(log.read_text())["stdin"]


def test_the_tells_field_leaves_the_measured_facts_of_the_reviewer_unchanged() -> None:
    values: dict[str, object] = {
        "texts": [{"at": "Body", "px": 16, "weight": 400, "under": False}],
        "root_px": 16,
    }
    told = {**values, "tells": GLOW}
    assert look_facts.measured_text(told) == look_facts.measured_text(values)
    assert look_facts.item_keys(told) == look_facts.item_keys(values)


@pytest.mark.parametrize(
    ("line", "banned"),
    [
        ("- Do not use `Inter` font.", {"named-font"}),
        (
            "- Do not use purple gradients or glowing buttons.",
            {"purple-gradient", "button-glow"},
        ),
        (
            "- Do not use a serif headline with one italic word.",
            {"italic-serif-headline"},
        ),
        ("- Do not place four equal stat cards in a row.", {"four-card-row"}),
        (
            "no `Inter` font, no purple gradients and never a glowing button.",
            {"named-font", "purple-gradient", "button-glow"},
        ),
        ("- Headings use the Inter font.", set()),
        ("- Our hero has a purple gradient and a glowing button.", set()),
        ("- The display headline is a serif headline with one italic word.", set()),
        ("- The dashboard shows four equal stat cards in a row.", set()),
    ],
)
def test_only_a_negative_starter_line_bans_a_tell(
    project: Path, line: str, banned: set[str]
) -> None:
    from ui_tells import banned_tells

    (project / "DESIGN.md").write_text(f"# Design\n\n## Do's and Don'ts\n{line}\n")
    assert banned_tells(project) == banned


def test_the_tells_of_several_targets_read_each_capture_file_once(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_critique
    from test_look_carry import capture_reads

    images = make_images(project, 3)
    for image in images:
        ui_measure.write_record(project, image, 1280, [], "/home")
    reads = capture_reads(monkeypatch, [project / ".hard-eng/browser"])
    look_critique.recorded_tells(project, images)
    assert sorted(reads.values()) == [1, 1, 1]
