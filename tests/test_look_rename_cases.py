from pathlib import Path
from typing import cast

import pytest
from conftest import git
from look_answer import fail_parts
from test_look import (
    PNG,
    good_answer,
    install_agent,
    look_project,
    make_images,
    prompt_text,
    run_look,
)
from test_look_dispute import full_answer
from test_look_findings_cover import answer, sent_files
from test_look_full_read import head_of, write_policy
from test_look_rename import (
    KEPT,
    NEW,
    OLD,
    capture,
    design,
    first_read,
    move,
    new_item,
)

project = pytest.fixture(look_project)

CARD = "the card is cramped"


def counted(record: dict[str, object]) -> list[str]:
    """The Fail lines of the record."""
    return [line for line in cast(list[str], record["rules"]) if ": Fail" in line]


def twins(tmp_path: Path, project: Path, reply: str) -> tuple[Path, Path]:
    """Two pictures with equal bytes on one route, read together."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    first, second = make_images(project, 2)
    second.write_bytes(first.read_bytes())
    first = move(first, project, "a-390.png")
    second = move(second, project, "b-390.png")
    install_agent(tmp_path, "claude", 2, reply)
    run_look(project, "codex", [first, second])
    return first, second


def test_a_copy_of_equal_bytes_does_not_hide_the_repeated_fail_of_the_other_copy(
    tmp_path: Path, project: Path
) -> None:
    _, second = twins(tmp_path, project, answer(2, f"image-2.png: {CARD}"))
    design(project, KEPT, NEW)
    renamed = move(second, project, "c-390.png")
    install_agent(tmp_path, "claude", 1, answer(1, f"image-1.png: {CARD}"))
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "findings"
    assert CARD in "\n".join(counted(record))


def test_a_retry_after_an_unfinished_review_sends_the_renamed_failing_picture_again(
    tmp_path: Path, project: Path
) -> None:
    _, second = twins(tmp_path, project, answer(2, f"image-2.png: {CARD}"))
    design(project, KEPT, NEW)
    renamed = move(second, project, "c-390.png")
    other = renamed.with_name("d-390.png")
    other.write_bytes(PNG + b"another picture")
    capture(other, project)
    refused = answer(2, f"image-1.png: {CARD}").replace(
        "- Design system: Pass — looked at it",
        "- Design system: Fail — image-2.png: Chip [radius] is too round. Fix: x.",
    )
    install_agent(tmp_path, "claude", 2, refused)
    assert str(run_look(project, "codex", [renamed, other])["outcome"]).startswith(
        "not done"
    )
    log = install_agent(tmp_path, "claude", 2, answer(2, f"image-1.png: {CARD}"))
    record = run_look(project, "codex", [renamed, other])
    assert sent_files(log) == ["image-1.png", "image-2.png"]
    assert record["outcome"] == "findings"
    assert CARD in "\n".join(counted(record))


def test_a_renamed_copy_does_not_take_the_earlier_point_of_a_changed_picture(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    original = move(make_images(project, 1)[0], project, "r-390.png")
    install_agent(tmp_path, "claude", 1, answer(1, f"image-1.png: {CARD}"))
    assert run_look(project, "codex", [original])["outcome"] == "findings"
    design(project, KEPT, NEW)
    kept = original.read_bytes()
    original.with_suffix(".json").unlink()
    original.write_bytes(PNG + b"changed picture")
    copy = original.with_name("s-390.png")
    copy.write_bytes(kept)
    capture(copy, project)
    log = install_agent(
        tmp_path,
        "claude",
        2,
        answer(
            2, f"image-1.png: {CARD}", f"Recheck R1: still shown. image-1.png: {CARD}"
        ),
    )
    record = run_look(project, "codex", [original, copy])
    assert record["outcome"] == "findings"
    assert CARD in "\n".join(counted(record))
    assert "\nR1:" in prompt_text(log)


def test_an_older_clean_read_does_not_hide_a_newer_fail_under_a_reused_name(
    tmp_path: Path, project: Path
) -> None:
    clean = first_read(tmp_path, project)
    changed = clean.with_name("s-390.png")
    changed.write_bytes(PNG + b"other picture")
    capture(changed, project)
    install_agent(tmp_path, "claude", 1, answer(1, f"image-1.png: {CARD}"))
    assert run_look(project, "codex", [changed])["outcome"] == "findings"
    design(project, KEPT, NEW)
    moved = move(changed, project, "t-390.png")
    reused = move(clean, project, "s-390.png")
    log = install_agent(
        tmp_path,
        "claude",
        2,
        answer(
            2, f"image-2.png: {CARD}", f"Recheck R1: still shown. image-2.png: {CARD}"
        ),
    )
    record = run_look(project, "codex", [moved, reused])
    assert record["outcome"] == "findings"
    assert CARD in "\n".join(counted(record))
    assert "\nR1:" in prompt_text(log)


def test_a_route_that_only_the_new_capture_knows_gives_no_closing_read(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = make_images(project, 1)[0]
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    design(project, KEPT, NEW)
    renamed = move(image, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "findings"
    assert "the Email label" in "\n".join(counted(record))


def test_equal_bytes_that_the_captures_hold_on_two_routes_give_no_closing_read(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    first, second = make_images(project, 2)
    second.write_bytes(first.read_bytes())
    first = move(first, project, "p-390.png", "/p")
    second = move(second, project, "q-390.png", "/q")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [first])["outcome"] == "clean"
    design(project, KEPT, NEW)
    for old, route in ((first, "/p"), (second, "/q")):
        capture(old, project, route)
    renamed = first.with_name("s-390.png")
    renamed.write_bytes(first.read_bytes())
    capture(renamed, project, "/p")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "findings"
    assert "the Email label" in "\n".join(counted(record))


def test_a_newer_clean_read_of_copies_ends_the_search_for_an_older_fail(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    first = move(make_images(project, 1)[0], project, "a-390.png")
    install_agent(tmp_path, "claude", 1, answer(1, f"image-1.png: {CARD}"))
    assert run_look(project, "codex", [first])["outcome"] == "findings"
    design(project, KEPT, OLD, "Cards use borders.")
    second = move(first, project, "b-390.png")
    copy = second.with_name("c-390.png")
    copy.write_bytes(second.read_bytes())
    capture(copy, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "codex", [second, copy])
    design(project, KEPT, NEW)
    third = move(second, project, "d-390.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "codex", [third])
    assert record["outcome"] == "clean"
    assert not counted(record)


def test_a_read_before_the_branch_point_gives_a_renamed_picture_no_recheck(
    tmp_path: Path, project: Path
) -> None:
    git(project, "branch", "-M", "main")
    (project / ".gitignore").write_text(".hard-eng/\n")
    write_policy(project)
    design(project, KEPT, OLD)
    image = move(make_images(project, 1)[0], project, "r-390.png")
    install_agent(tmp_path, "claude", 1, answer(1, f"image-1.png: {CARD}"))
    assert run_look(project, "codex", [image])["outcome"] == "findings"
    git(project, "update-ref", "refs/remotes/origin/main", "main")
    git(project, "switch", "-qc", "feature")
    design(project, KEPT, NEW)
    renamed = move(image, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "clean"
    assert not counted(record)
    assert head_of(project) != git(project, "rev-parse", "main").strip()


def test_a_name_read_at_the_branch_point_keeps_its_earlier_fail(
    tmp_path: Path, project: Path
) -> None:
    git(project, "branch", "-M", "main")
    (project / ".gitignore").write_text(".hard-eng/\n")
    write_policy(project)
    design(project, KEPT, OLD)
    first, second = make_images(project, 2)
    original = move(first, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, answer(1, f"image-1.png: {CARD}"))
    assert run_look(project, "codex", [original])["outcome"] == "findings"
    git(project, "update-ref", "refs/remotes/origin/main", "main")
    git(project, "switch", "-qc", "feature")
    design(project, KEPT, OLD, "Cards use borders.")
    clean = move(second, project, "r-390.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [clean])["outcome"] == "clean"
    design(project, KEPT, NEW)
    reused = move(clean, project, original.name)
    install_agent(
        tmp_path,
        "claude",
        1,
        answer(
            1, f"image-1.png: {CARD}", f"Recheck R1: still shown. image-1.png: {CARD}"
        ),
    )
    record = run_look(project, "codex", [reused])
    assert record["outcome"] == "findings"
    assert CARD in "\n".join(counted(record))


@pytest.mark.parametrize("renamed", [False, True], ids=["kept", "renamed"])
def test_a_clean_picture_keeps_priority_over_older_bytes_at_its_name(
    tmp_path: Path, project: Path, renamed: bool
) -> None:
    image = first_read(tmp_path, project, answer(1, f"image-1.png: {CARD}"))
    previous = image.read_bytes()
    design(project, KEPT, OLD, "Cards use borders.")
    image.write_bytes(previous + b"updated picture")
    capture(image, project)
    install_agent(
        tmp_path,
        "claude",
        1,
        answer(1, recheck="Recheck R1: gone. image-1.png: the card has room"),
    )
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    design(project, KEPT, NEW)
    current = image
    if renamed:
        current = move(image, project, "s-390.png")
        image.write_bytes(previous)
    capture(image, project)
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [current])
    assert record["outcome"] == "clean"
    assert not counted(record)


def test_a_round_of_thirty_three_renamed_pictures_counts_the_thirteen_changed_ones(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    images = make_images(project, 33)
    named = [
        move(image, project, f"r-{number}.png") for number, image in enumerate(images)
    ]
    install_agent(tmp_path, "claude", 33, good_answer(33))
    assert run_look(project, "codex", named)["outcome"] == "clean"
    design(project, KEPT, NEW)
    moved = []
    for number, image in enumerate(named):
        if number >= 20:
            image.write_bytes(image.read_bytes() + b"changed")
        moved.append(move(image, project, f"s-{number}.png"))
    parts = "; ".join(
        f'image-{number}.png: the Email label [judgement] breaks "{KEPT.rstrip(".")}"'
        for number in range(1, 34)
    )
    reply = full_answer(f"{parts} Fix: change it.").replace(
        "Image image-1.png: a form",
        "\n".join(f"Image image-{number}.png: a form" for number in range(1, 34)),
    )
    log = install_agent(tmp_path, "claude", 33, reply)
    record = run_look(project, "codex", moved)
    assert len(sent_files(log)) == 33
    assert record["outcome"] == "findings"
    [line] = counted(record)
    counted_frames = [item.strip().partition(":")[0] for item in fail_parts(line)[0]]
    assert counted_frames == [f"image-{number}.png" for number in range(21, 34)]
    dropped = cast(list[dict[str, str]], record["not_counted"])
    assert [item["item"].partition(":")[0] for item in dropped] == [
        f"image-{number}.png" for number in range(1, 21)
    ]
    assert {item["reason"] for item in dropped} == {"new in a closing read"}
