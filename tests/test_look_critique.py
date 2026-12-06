"""Fresh-context stranger critique (`look --critique --refs`): validates 1-3 reference screenshots, builds the stranger rubric prompt, proves both ref and target images were opened, and leaves normal `look` untouched."""

import json
from pathlib import Path
from typing import cast

import look
import look_critique
import pytest
from test_look import (
    OTHER,
    PNG,
    good_answer,
    install_agent,
    look_project,
    make_images,
    run_look,
)

project = pytest.fixture(look_project)

GOOD_CRITIQUE = (
    "Score: 7/10\n"
    "AI-made tells (worst first):\n"
    "- image-1.png: four stat cards in a row look boilerplate compared to ref-1.png\n"
    "- image-1.png: default Inter typography lacks the editorial contrast in ref-2.png\n"
    "Top 3 changes:\n"
    "1. Replace the four equal stat cards with one lead metric and compact rows.\n"
    "2. Switch display headings to a distinct typeface from DESIGN.md.\n"
    "3. Tighten section spacing and align secondary labels to the card left edge."
)


def make_refs(root: Path, count: int) -> list[Path]:
    folder = root / ".hard-eng/refs"
    folder.mkdir(parents=True, exist_ok=True)
    refs = []
    for number in range(1, count + 1):
        ref = folder / f"ref-site-{number}.png"
        ref.write_bytes(PNG + bytes([100 + number]) * 20)
        refs.append(ref)
    return refs


def test_refs_requires_critique_and_validates_count_and_files(project: Path) -> None:
    images = make_images(project, 1)
    refs = make_refs(project, 4)

    with pytest.raises(ValueError, match="--refs requires --critique"):
        look.look_command(project, [str(images[0]), "--refs", str(refs[0])])

    with pytest.raises(ValueError, match="0 to 3 reference screenshots"):
        look.look_command(
            project, [str(images[0]), "--critique", "--refs", *map(str, refs)]
        )

    missing = project / "missing-ref.png"
    with pytest.raises(ValueError, match="no such reference image"):
        look.look_command(
            project, [str(images[0]), "--critique", "--refs", str(missing)]
        )

    with pytest.raises(ValueError, match="cannot be combined"):
        look.look_command(
            project,
            [
                str(images[0]),
                "--critique",
                "--refs",
                str(refs[0]),
                "--dispute",
                "image-1.png: item [judgement]",
            ],
        )

    with pytest.raises(ValueError, match="--plan and --all do not apply"):
        look.look_command(
            project,
            [str(images[0]), "--critique", "--refs", str(refs[0]), "--all"],
        )


def test_a_critique_with_no_references_runs(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = make_images(project, 1)
    log = install_agent(
        tmp_path, "claude", 0, GOOD_CRITIQUE, read_names=["image-1.png"]
    )
    code = look.look_command(project, ["--host", "codex", "--critique", str(images[0])])
    assert code == 0
    assert "Look critique by claude: 7/10" in capsys.readouterr().out
    sent = json.loads(log.read_text())
    assert sent["files"] == ["image-1.png"]
    assert "Reference screenshots" not in sent["stdin"]
    assert "Craft line" in sent["stdin"]


def test_a_critique_takes_the_references_that_design_md_names(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    refs = make_refs(project, 3)
    (tmp_path / "outside.png").write_bytes(PNG + b"\x07" * 20)
    (project / "DESIGN.md").write_text(
        "# Design\n\n## References\n\n"
        f"- ![first]({refs[0].relative_to(project)}) layout\n"
        f"- `{refs[1].relative_to(project)}` spacing\n"
        "- `.hard-eng/refs/gone.png` was removed\n"
        "- `../outside.png` is outside the checkout\n\n"
        f"## Colors\n\n`{refs[2].relative_to(project)}` is not a reference.\n"
    )
    log = install_agent(
        tmp_path,
        "claude",
        0,
        GOOD_CRITIQUE,
        read_names=["ref-1.png", "ref-2.png", "image-1.png"],
    )
    code = look.look_command(project, ["--host", "codex", "--critique", str(images[0])])
    assert code == 0
    sent = json.loads(log.read_text())
    assert sent["files"] == ["image-1.png", "ref-1.png", "ref-2.png"]


def test_prompt_includes_refs_targets_and_stranger_rubric() -> None:
    prompt = look_critique.prompt_for(
        ["ref-1.png", "ref-2.png", "ref-3.png"], ["image-1.png", "image-2.png"]
    )
    assert "ref-1.png, ref-2.png, ref-3.png" in prompt
    assert "image-1.png, image-2.png" in prompt
    assert "Score: <1-10>/10" in prompt
    assert "AI-made tells (worst first):" in prompt
    assert "Top 3 changes:" in prompt
    assert "purple gradients" in prompt
    assert "four stat cards in a row" in prompt
    assert "glowing buttons" in prompt


@pytest.mark.parametrize("reviewer", ["claude", "codex"])
def test_critique_proves_both_ref_and_target_images_were_opened(
    tmp_path: Path,
    project: Path,
    reviewer: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    images = make_images(project, 1)
    refs = make_refs(project, 2)

    install_agent(
        tmp_path,
        reviewer,
        0,
        GOOD_CRITIQUE,
        read_names=["ref-1.png", "image-1.png"],
    )
    partial = look_critique.critique_review(images, refs, OTHER[reviewer], project)
    assert str(partial["outcome"]).startswith("not done")
    assert "ref-2.png" in str(partial["outcome"])
    assert [
        entry["read"] for entry in cast(list[dict[str, object]], partial["refs"])
    ] == [True, False]

    install_agent(
        tmp_path,
        reviewer,
        0,
        GOOD_CRITIQUE,
        read_names=["ref-1.png", "ref-2.png"],
    )
    missed_target = look_critique.critique_review(
        images, refs, OTHER[reviewer], project
    )
    assert str(missed_target["outcome"]).startswith("not done")
    assert "image-1.png" in str(missed_target["outcome"])

    log = install_agent(
        tmp_path,
        reviewer,
        0,
        GOOD_CRITIQUE,
        read_names=["ref-1.png", "ref-2.png", "image-1.png"],
    )
    code = look.look_command(
        project,
        [
            "--host",
            OTHER[reviewer],
            "--critique",
            "--refs",
            str(refs[0]),
            str(refs[1]),
            "--",
            str(images[0]),
        ],
    )
    assert code == 0
    output = capsys.readouterr().out
    assert f"Look critique by {reviewer}: 7/10" in output
    assert "Top 3 changes:" in output
    sent = json.loads(log.read_text())
    assert sent["files"] == ["image-1.png", "ref-1.png", "ref-2.png"]
    assert "ref-1.png, ref-2.png" in sent["stdin"]
    assert not list((project / ".git/hard-eng/look").glob("*.json"))


@pytest.mark.parametrize(
    ("bad_answer", "expected_reason"),
    [
        ("Looks mostly fine.", "Score: <1-10>/10"),
        ("Score: 9/10", "AI-made tells"),
        (
            "Score: 8/10\nAI-made tells (worst first):\n\nTop 3 changes:\n1. One\n2. Two\n3. Three",
            "AI-made tells",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n---\nTop 3 changes:\n1. One\n2. Two\n3. Three",
            "AI-made tells",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n**Reference comparison**\n- Note under another heading\nTop 3 changes:\n1. One\n2. Two\n3. Three",
            "AI-made tells",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n- image-1.png: weak contrast\nTop 3 changes:\n1. Fix contrast\n2. Tighten spacing",
            "3 numbered items",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n- image-1.png: weak contrast\nTop 3 changes:\n1. Fix contrast\n2. Tighten spacing\n**Findings**\n3. Unrelated finding",
            "3 numbered items",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n- image-1.png: weak contrast\nTop 3 changes:\n1. Fix contrast\n2. Tighten spacing\n## Notes\n3. Unrelated note",
            "3 numbered items",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n- image-1.png: weak contrast\nTop 3 changes:\n1. Fix contrast\n2. Tighten spacing\n\nExtra notes:\n3. Unrelated note",
            "3 numbered items",
        ),
        (
            "Score: 9/10\nAI-made tells (worst first):\n**Reference comparison:** Both reference sites use a denser layout.\nTop 3 changes:\n1. Fix contrast\n2. Tighten spacing\n3. Replace font",
            "AI-made tells",
        ),
        (
            "Score: 8/10\nAI-made tells (worst first):\n- image-1.png: weak contrast\nTop 3 changes:\n1. Fix contrast\n2. Tighten spacing\n3. ---",
            "3 numbered items",
        ),
    ],
)
def test_critique_refuses_incomplete_answers(
    tmp_path: Path, project: Path, bad_answer: str, expected_reason: str
) -> None:
    images = make_images(project, 1)
    refs = make_refs(project, 1)
    install_agent(
        tmp_path,
        "claude",
        0,
        bad_answer,
        read_names=["ref-1.png", "image-1.png"],
    )
    record = look_critique.critique_review(images, refs, "codex", project)
    assert str(record["outcome"]).startswith("not done")
    assert expected_reason in str(record["outcome"])
    code = look.look_command(
        project,
        [str(images[0]), "--host", "codex", "--critique", "--refs", str(refs[0])],
    )
    assert code == 1


def test_normal_look_remains_unchanged(tmp_path: Path, project: Path) -> None:
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "codex", images)
    assert record["outcome"] == "clean"
    block = look.block_text(record)
    assert look.block_problem(block, 1) is None
