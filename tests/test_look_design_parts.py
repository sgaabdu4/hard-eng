"""The look prompt holds DESIGN.md whole, front matter too; the UI library index, which the full check owns, stays out of the prompt and the folder."""

import json
from pathlib import Path

import pytest
from conftest import commit
from plans import usability_rules
from test_look import install_agent, look_project, make_images, run_look

project = pytest.fixture(look_project)
DESIGN = (
    '---\ncolors:\n  accent: "#0b57d0"\n  surface-raised: "#fafafa"\n---\n'
    "# Design\n\n## Components\n- Button: one filled button for each group.\n"
)
LIBRARY = "# UI Library\n\n- `ActionButton` — Text action button.\n"


def answer(design_line: str, verdict: str = "findings") -> str:
    rules = [
        design_line if name == "Design system" else f"- {name}: Pass — looked at it"
        for name, _ in usability_rules()
    ]
    return "\n".join([*rules, "Image image-1.png: a card", f"VERDICT: {verdict}"])


def designed(project: Path) -> list[Path]:
    (project / "DESIGN.md").write_text(DESIGN)
    (project / "UI-LIBRARY.md").write_text(LIBRARY)
    commit(project, "design docs")
    return make_images(project, 1)


def test_the_prompt_holds_the_design_prose_and_the_folder_holds_only_the_images(
    tmp_path: Path, project: Path
) -> None:
    images = designed(project)
    log = install_agent(tmp_path, "claude", 1, answer("- Design system: Pass — ok"))
    run_look(project, "codex", images)
    sent = json.loads(log.read_text())
    assert "one filled button for each group" in sent["stdin"]
    assert '"#0b57d0"' in sent["stdin"]
    assert "ActionButton" not in sent["stdin"]
    assert sent["files"] == ["image-1.png"]


def test_a_design_system_fail_that_quotes_the_front_matter_counts(
    tmp_path: Path, project: Path
) -> None:
    images = designed(project)
    line = '- Design system: Fail — image-1.png: Card [judgement] has no "surface-raised" fill. Fix: use it.'
    install_agent(tmp_path, "claude", 1, answer(line))
    record = run_look(project, "codex", images)
    assert record["outcome"] == "findings"


def test_a_project_with_only_a_ui_library_gets_no_design_document_section() -> None:
    import look
    import look_answer

    library_only = look.prompt_for(["image-1.png"], look_answer.LIBRARY_HEAD + LIBRARY)
    both = look.prompt_for(
        ["image-1.png"],
        f"### DESIGN.md\n{DESIGN}\n\n{look_answer.LIBRARY_HEAD}{LIBRARY}",
    )
    assert "Project design document" not in library_only
    assert "Project design document" in both
    assert "one filled button for each group" in both


def test_a_project_with_only_a_ui_library_may_answer_design_system_n_a(
    tmp_path: Path, project: Path
) -> None:
    import local_ui_proof
    import look
    import ui_proof

    (project / "UI-LIBRARY.md").write_text(LIBRARY)
    commit(project, "ui library index")
    images = make_images(project, 1)
    install_agent(
        tmp_path, "claude", 1, answer("- Design system: N/A — no DESIGN.md", "clean")
    )
    record = run_look(project, "codex", images)
    assert record["outcome"] == "clean"
    head = str(record["head"])
    after = [images[0].read_bytes()]
    assert ui_proof.look_problem(project, head, look.block_text(record), after) is None
    hashes = [{look.sha256(after[0])}]
    assert (
        local_ui_proof._local_look_problem(
            project, project, head, hashes, False, 0, lambda _: None
        )
        is None
    )
