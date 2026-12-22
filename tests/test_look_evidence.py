"""A picture is held back only by the evidence of its own newest read on the branch: a dispute under that read must still hold, and pictures with clean reads in several records are held back together, each with the evidence of its own record."""

import json
from pathlib import Path
from typing import cast

import pytest
from conftest import commit, git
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
from test_look_decision_placement import capture_record
from test_look_dispute import dispute, record_file, stored
from test_look_ends import CHOICE, NEW, PLAN
from test_look_facts import values
from test_look_findings_cover import answer, sent_files
from test_look_full_read import head_of, passes_of, unsent_log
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
        if "carried_from" not in item and item["name"] in sent_files(log)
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


def each_read_alone(
    tmp_path: Path, project: Path, count: int, same_head: bool = False
) -> tuple[list[Path], list[str]]:
    """`count` pictures, each with a clean read in a run of its own; returns them and the head of each run."""
    with_decision(project)
    images = make_images(project, count)
    heads = []
    for image in images:
        if heads and not same_head:
            next_head(project)
        assert sent(tmp_path, project, [image])[0] == [image.name]
        heads.append(head_of(project))
    return images, heads


@pytest.mark.parametrize("later", [False, True], ids=["last-head", "later-head"])
@pytest.mark.parametrize("same_head", [False, True], ids=["two-heads", "one-head"])
@pytest.mark.parametrize("count", [2, 3])
def test_pictures_with_clean_reads_in_separate_records_start_no_read_together(
    tmp_path: Path, project: Path, count: int, same_head: bool, later: bool
) -> None:
    images, heads = each_read_alone(tmp_path, project, count, same_head)
    if later:
        next_head(project)
    files, record = sent(tmp_path, project, images)
    assert (files, record["outcome"]) == ([], "clean")
    entries = listed(record, "images")
    assert [item["file"] for item in entries] == [image.name for image in images]
    own = head_of(project)
    earlier = [head if head != own else None for head in heads]
    assert [item.get("carried_from") for item in entries] == earlier
    assert passes_of(record) == [[head] for head in heads]


def test_other_bytes_at_the_same_head_are_read(tmp_path: Path, project: Path) -> None:
    images, heads = each_read_alone(tmp_path, project, 2, same_head=True)
    images[1].write_bytes(PNG + b"other bytes")
    assert sent(tmp_path, project, images)[0] == ["after-1.png"]
    assert heads == [head_of(project)] * 2


def test_a_findings_record_of_the_same_head_covers_only_the_picture_that_no_fail_names(
    tmp_path: Path, project: Path
) -> None:
    with_decision(project)
    good, new = make_images(project, 2)
    bad = good.with_name("bad.png")
    bad.write_bytes(PNG + b"bad")
    text = answer(2, "image-2.png: the card is cramped")
    files, record = sent(tmp_path, project, [good, bad], text)
    assert (files, record["outcome"]) == ([good.name, bad.name], "findings")
    head = head_of(project)
    assert sent(tmp_path, project, [good, new])[0] == [new.name]
    assert sent(tmp_path, project, [new, bad])[0] == [bad.name]
    assert head_of(project) == head


def test_a_new_picture_beside_two_records_is_the_only_one_read(
    tmp_path: Path, project: Path
) -> None:
    images, heads = each_read_alone(tmp_path, project, 2)
    images.append(images[0].with_name("after-9.png"))
    images[2].write_bytes(PNG + b"a third screen")
    next_head(project)
    files, record = sent(tmp_path, project, images)
    assert files == ["after-9.png"]
    assert passes_of(record) == [*([head] for head in heads), [head_of(project)]]


def test_a_newer_fail_is_not_covered_by_an_older_clean_read_in_another_record(
    tmp_path: Path, project: Path
) -> None:
    images, _ = each_read_alone(tmp_path, project, 2)
    next_head(project)
    faint = "Accessibility: Fail — image-1.png: the hint is faint [judgement] Fix: change it."
    text = good_answer(1).replace("Accessibility: Pass — looked at it", faint)
    text = text.replace("VERDICT: clean", "VERDICT: findings")
    record = sent(tmp_path, project, images[:1], text, "--all")[1]
    assert record["outcome"] == "findings"
    next_head(project)
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]


@pytest.mark.parametrize("order", [(0, 1), (1, 0)], ids=["in-order", "reversed"])
def test_joined_records_keep_the_evidence_of_each_entry(
    tmp_path: Path, project: Path, order: tuple[int, int]
) -> None:
    images, line = cleared(tmp_path, project)
    first = head_of(project)
    images.append(images[0].with_name("after-1.png"))
    images[1].write_bytes(PNG + b"another screen")
    next_head(project)
    assert sent(tmp_path, project, images[1:])[0] == ["after-1.png"]
    second = head_of(project)
    next_head(project)
    files, record = sent(tmp_path, project, [images[place] for place in order])
    assert files == []
    assert passes_of(record) == [[[first], [second]][place] for place in order]
    (kept,) = listed(record, "disputes")
    assert (kept["carried_from"], kept["places"], kept["decisions"]) == (
        first,
        [order.index(0) + 1],
        [f"{PLAN}:{line} {CHOICE}"],
    )
    (moved,) = listed(record, "not_counted")
    assert moved["item"] == NEW.replace("image-1", f"image-{order.index(0) + 1}")
    edit(project, "moved")
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]


def beside_a_fail(tmp_path: Path, project: Path, good: Path, name: str) -> None:
    """A run on this picture and a new one, `name`, that fails only the new one."""
    bad = good.with_name(name)
    bad.write_bytes(PNG + name.encode())
    text = answer(2, "image-2.png: the card is cramped")
    files, record = sent(tmp_path, project, [good, bad], text)
    assert (files, record["outcome"]) == ([good.name, name], "findings")
    next_head(project)


def test_findings_records_alone_never_cover_the_whole_set(
    tmp_path: Path, project: Path
) -> None:
    with_decision(project)
    images = make_images(project, 2)
    beside_a_fail(tmp_path, project, images[0], "bad-0.png")
    beside_a_fail(tmp_path, project, images[1], "bad-1.png")
    assert sent(tmp_path, project, images)[0] == ["after-0.png"]


def test_a_clean_record_gives_the_verdict_beside_a_findings_record(
    tmp_path: Path, project: Path
) -> None:
    with_decision(project)
    images = make_images(project, 2)
    assert sent(tmp_path, project, images[:1])[0] == ["after-0.png"]
    next_head(project)
    beside_a_fail(tmp_path, project, images[1], "bad-1.png")
    files, record = sent(tmp_path, project, images)
    assert (files, record["outcome"]) == ([], "clean")
    assert not any(": Fail" in line for line in cast(list[str], record["rules"]))


def test_the_same_set_at_the_same_head_is_read_again_after_one_key_changed(
    tmp_path: Path, project: Path
) -> None:
    with_decision(project)
    images = make_images(project, 2)
    capture(images[0], project, "/leads")
    capture(images[1], project, "/deals")
    names = [image.name for image in images]
    assert sent(tmp_path, project, images)[0] == names
    capture_record(images[1], "/deals", values(), head_of(project))
    assert sent(tmp_path, project, images)[0] == names


def test_the_equal_tree_notice_names_each_record_that_holds_a_picture_back(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    with_decision(project)
    images = make_images(project, 2)
    heads = []
    for image in images:
        assert sent(tmp_path, project, [image])[0] == [image.name]
        heads.append(head_of(project))
        git(project, "commit", "-q", "--allow-empty", "-m", "the same tree")
    capsys.readouterr()
    assert sent(tmp_path, project, images)[0] == []
    out = capsys.readouterr().out
    for head in heads:
        assert f"look: carried across an equal tree from {head}: the code" in out
