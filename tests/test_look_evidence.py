"""A picture is held back only by the evidence of its own newest read on the branch, and a dispute under that read must still hold."""

import json
from pathlib import Path

import pytest
from conftest import commit
from test_look import (
    PNG,
    full_plan,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    next_head,
    prompt_text,
    run_look,
)
from test_look_dispute import dispute, record_file, stored
from test_look_ends import CHOICE, NEW, PLAN
from test_look_findings_cover import answer, sent_files
from test_look_full_read import unsent_log
from test_look_rename import capture, move

project = pytest.fixture(look_project)

NOTE = "src/note.ts"
CITED = "export const note = true;\n"
DISPROVED = "Premise: the cited rule\nDISPUTE: disproved\nRelies on: cite 1 line 1"


def with_decision(project: Path, choice: str = CHOICE, above: str = "") -> int:
    """Commit a plan with this Decision line, `above` the lines before it, and a cited source file; returns the line number of the Decision line."""
    ux = f"Surface: Existing — /leads, rendered by app\nRules:\n- No clutter: Pass — ok\n\n{above}{choice}"
    text = full_plan("Close a lead with a note.", ux)
    (project / PLAN).parent.mkdir(parents=True, exist_ok=True)
    (project / PLAN).write_text(text)
    (project / ".gitignore").write_text(".hard-eng/\n")
    (project / "src").mkdir(exist_ok=True)
    if not (project / NOTE).exists():
        (project / NOTE).write_text(CITED)
    commit(project, "plan")
    return text.splitlines().index(choice) + 1


def fail_first(
    tmp_path: Path, project: Path, count: int, route: str = ""
) -> list[Path]:
    """A run that fails the first of `count` pictures, captured at `route` when it is given."""
    images = make_images(project, count)
    if route:
        capture(images[0], project, route)
    install_agent(tmp_path, "claude", count, answer(count, NEW))
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert record["outcome"] == "findings"
    return images


def cleared(
    tmp_path: Path, project: Path, count: int = 1, route: str = ""
) -> tuple[list[Path], int]:
    """`count` pictures whose one Fail, on the first, a dispute by a Decision line cleared; the dispute also cites a source line."""
    line = with_decision(project)
    images = fail_first(tmp_path, project, count, route)
    cites = [f"{PLAN}:{line}-{line}", f"{NOTE}:1-1"]
    assert dispute(project, images, NEW, cites) == 0
    return images, line


def edit(project: Path, how: str) -> None:
    """A new head after an edit of the cited source line: moved down, changed, or with an equal line and a new last line."""
    text = {
        "moved": f"// a new first line\n{CITED}",
        "changed": CITED.replace("true", "false"),
        "holds": f"{CITED}// a new last line\n",
    }[how]
    (project / NOTE).write_text(text)
    commit(project, how)


def sent(
    tmp_path: Path, project: Path, images: list[Path], text: str = "", *extra: str
) -> tuple[list[str], dict[str, object]]:
    """The pictures that the next run gives to the reviewer, by file name, and its record."""
    log = unsent_log(tmp_path, len(images), text or good_answer(len(images)))
    record = run_look(project, "claude", images, extra=["--plan", PLAN, *extra])
    if not log.exists():
        return [], record
    fresh = [
        str(item["file"])
        for item in listed(record, "images")
        if "carried_from" not in item
    ]
    assert len(sent_files(log)) == len(fresh)
    return fresh, record


@pytest.mark.parametrize(
    ("how", "read"),
    [("moved", ["after-0.png"]), ("changed", ["after-0.png"]), ("holds", [])],
)
def test_a_dispute_covers_its_picture_only_while_its_cited_lines_hold(
    tmp_path: Path, project: Path, how: str, read: list[str]
) -> None:
    images, _ = cleared(tmp_path, project)
    edit(project, how)
    assert sent(tmp_path, project, images)[0] == read


@pytest.mark.parametrize(
    ("choice", "above"),
    [
        (CHOICE, "A new line above.\n\n"),
        (CHOICE.replace("2026-12-01", "2026-12-02"), ""),
    ],
    ids=["moved", "changed"],
)
def test_a_moved_or_changed_decision_line_covers_nothing(
    tmp_path: Path, project: Path, choice: str, above: str
) -> None:
    images, _ = cleared(tmp_path, project)
    with_decision(project, choice, above)
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]


def test_a_stale_dispute_uncovers_only_the_picture_that_it_names(
    tmp_path: Path, project: Path
) -> None:
    images, _ = cleared(tmp_path, project, 2)
    edit(project, "moved")
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]


def test_a_stale_dispute_of_a_record_from_before_the_passes_field_covers_nothing(
    tmp_path: Path, project: Path
) -> None:
    images, _ = cleared(tmp_path, project)
    path = record_file(project, images)
    record = json.loads(path.read_text())
    for item in record["images"]:
        del item["passes"]
    path.write_text(json.dumps(record))
    edit(project, "moved")
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]


@pytest.mark.parametrize(("how", "read"), [("moved", ["after-0.png"]), ("holds", [])])
def test_a_picture_carried_beside_a_fresh_read_keeps_its_dispute(
    tmp_path: Path, project: Path, how: str, read: list[str]
) -> None:
    images, _ = cleared(tmp_path, project)
    images.append(images[0].with_name("after-1.png"))
    images[1].write_bytes(PNG + b"another screen")
    next_head(project)
    assert sent(tmp_path, project, images)[0] == ["after-1.png"]
    edit(project, how)
    assert sent(tmp_path, project, images)[0] == read


def disproved(tmp_path: Path, project: Path) -> list[Path]:
    """One picture whose Fail a reviewer disproved from a cited source line."""
    with_decision(project)
    images = fail_first(tmp_path, project, 1)
    install_agent(tmp_path, "claude", 1, DISPROVED)
    assert (
        dispute(project, images, NEW, [f"{NOTE}:1-1"], extra=["--host", "codex"]) == 0
    )
    return images


@pytest.mark.parametrize("verdict", ["decision", "disproved"])
@pytest.mark.parametrize(
    ("how", "read"),
    [("moved", ["after-0.png"]), ("changed", ["after-0.png"]), ("holds", [])],
)
def test_an_item_that_code_clears_after_a_dispute_keeps_the_dispute_and_its_cites(
    tmp_path: Path, project: Path, verdict: str, how: str, read: list[str]
) -> None:
    images = (
        cleared(tmp_path, project)[0]
        if verdict == "decision"
        else disproved(tmp_path, project)
    )
    first = stored(project, images)
    images[0].write_bytes(PNG + b"the same screen, drawn again")
    next_head(project)
    files, middle = sent(tmp_path, project, images, answer(1, NEW))
    assert (files, middle["outcome"]) == (["after-0.png"], "clean")
    (kept,) = listed(middle, "disputes")
    (old,) = listed(first, "disputes")
    assert {key: kept[key] for key in old} == old
    edit(project, how)
    assert sent(tmp_path, project, images, answer(1, NEW))[0] == read


def test_a_repeated_item_on_a_renamed_picture_keeps_the_dispute(
    tmp_path: Path, project: Path
) -> None:
    images, _ = cleared(tmp_path, project, route="/leads")
    next_head(project)
    images = [move(images[0], project, "renamed.png", "/leads")]
    files, record = sent(tmp_path, project, images, answer(1, NEW), "--all")
    assert (files, record["outcome"]) == (["renamed.png"], "clean")
    assert len(listed(record, "disputes")) == 1
    edit(project, "moved")
    capture(images[0], project, "/leads")
    assert sent(tmp_path, project, images)[0] == ["renamed.png"]


def test_a_repeated_item_after_a_stale_dispute_covers_no_later_head(
    tmp_path: Path, project: Path
) -> None:
    images, _ = cleared(tmp_path, project)
    edit(project, "moved")
    for text in (answer(1, NEW), good_answer(1)):
        assert sent(tmp_path, project, images, text)[0] == ["after-0.png"]
        next_head(project)
    assert sent(tmp_path, project, images)[0] == []


@pytest.mark.parametrize(("how", "read"), [("moved", ["after-0.png"]), ("holds", [])])
def test_a_dispute_carried_by_an_older_release_is_read_by_its_frame(
    tmp_path: Path, project: Path, how: str, read: list[str]
) -> None:
    images, _ = cleared(tmp_path, project)
    (first,) = listed(stored(project, images), "disputes")
    next_head(project)
    assert sent(tmp_path, project, images)[0] == []
    path = record_file(project, images)
    path.write_text(json.dumps({**stored(project, images), "disputes": [first]}))
    edit(project, how)
    assert sent(tmp_path, project, images)[0] == read


def test_a_clean_read_with_no_repeated_item_rests_on_no_dispute(
    tmp_path: Path, project: Path
) -> None:
    images = disproved(tmp_path, project)
    next_head(project)
    files, record = sent(tmp_path, project, images)
    assert files == ["after-0.png"]
    assert "disputes" not in record
    edit(project, "moved")
    assert sent(tmp_path, project, images)[0] == []


def test_a_stale_dispute_gives_a_full_read_after_a_design_change(
    tmp_path: Path, project: Path
) -> None:
    (project / "DESIGN.md").write_text("# Design\n\nBrand navy on every header bar.\n")
    images, _ = cleared(tmp_path, project)
    (project / "DESIGN.md").write_text(
        "# Design\n\nBrand navy on every header bar.\nRows keep their filler number.\n"
    )
    edit(project, "moved")
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]
    prompt = prompt_text(tmp_path / "claude.log")
    assert "This is a design-delta read" not in prompt
    assert "Brand navy on every header bar." in prompt
