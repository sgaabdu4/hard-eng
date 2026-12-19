"""A picture whose bytes equal an earlier read's bytes on the same one known route is the same picture under a new file name, so the closing read of develop applies to it."""

from pathlib import Path
from typing import cast

import pytest
from conftest import commit, git
from look_answer import fail_parts
from look_pictures import Pictures
from plans import split_rule_line
from test_look import (
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    prompt_text,
    run_look,
)
from test_look_decision_placement import capture_record
from test_look_dispute import full_answer
from test_look_facts import values
from test_look_findings_cover import answer
from test_look_full_read import head_of

project = pytest.fixture(look_project)

KEPT = "Fields marked required carry an asterisk."
OLD = "Optional fields carry none."
NEW = "Optional fields carry the word optional."
ROUTE = "/kpi"


def design(project: Path, *lines: str) -> str:
    (project / "DESIGN.md").write_text("# Design\n\n" + "\n".join(lines) + "\n")
    return commit(project, "design")


def capture(image: Path, project: Path, route: str = ROUTE) -> None:
    """The capture record of the picture at the head, with its route."""
    measured = values(
        radii=[{"at": "Chip", "px": 6, "corners": [6, 6, 6, 6], "clamped": False}]
    )
    capture_record(image, route, measured, head_of(project))


def move(image: Path, project: Path, name: str, route: str = ROUTE) -> Path:
    """Move the picture to a new file name with its own capture record at the head, as a new capture run does."""
    moved = image.with_name(name)
    image.rename(moved)
    image.with_suffix(".json").unlink(missing_ok=True)
    capture(moved, project, route)
    return moved


def new_item(words: str = KEPT.rstrip(".")) -> str:
    return full_answer(
        f'image-1.png: the Email label [judgement] breaks "{words}" Fix: change it.'
    )


def first_read(tmp_path: Path, project: Path, reply: str = "") -> Path:
    """An open read of one picture under the name r-390.png, on one known route."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = move(make_images(project, 1)[0], project, "r-390.png")
    install_agent(tmp_path, "claude", 1, reply or good_answer(1))
    run_look(project, "codex", [image])
    return image


def test_a_renamed_picture_on_the_same_route_is_a_closing_read(
    tmp_path: Path, project: Path
) -> None:
    image = first_read(tmp_path, project)
    design(project, KEPT, NEW)
    renamed = move(image, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "clean"
    [entry] = listed(record, "not_counted")
    assert entry["reason"] == "new in a closing read"
    [entry] = listed(record, "images")
    assert entry["file"] == "s-390.png"
    assert Pictures.read(project).entry(entry) == ("r-390.png", ROUTE)
    design(project, KEPT, OLD, "Cards use borders.")
    again = move(renamed, project, "t-390.png")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [again])
    assert record["outcome"] == "clean"
    assert listed(record, "images")[0]["picture"] == entry["picture"]


CRAMPED = "image-1.png: the card is cramped"
STILL = f"Recheck R1: still shown. {CRAMPED}"
MIXED = answer(1, CRAMPED, STILL).replace(
    "- Design system: Pass — looked at it",
    f'- Design system: Fail — image-1.png: the Email label [judgement] breaks "{KEPT.rstrip(".")}" Fix: change it.',
)
MEASURED = (
    'image-1.png: Chip [radius] corners are too round for the card, "'
    + KEPT.rstrip(".")
    + '" Fix: change it.'
)
CASES = {
    "a new judgement item": (good_answer(1), new_item(), True, "clean", True),
    "an earlier point again": (
        answer(1, CRAMPED),
        answer(1, CRAMPED, STILL),
        True,
        "findings",
        False,
    ),
    "a new item and an earlier point": (
        answer(1, CRAMPED),
        MIXED,
        True,
        "findings",
        True,
    ),
    "an item of a measured kind": (
        good_answer(1),
        full_answer(MEASURED),
        True,
        "findings",
        False,
    ),
    "a judgement item under a measured rule, no measure record": (
        good_answer(1),
        full_answer("image-1.png: the button is clipped. Fix: widen it.", ("Widths",)),
        False,
        "findings",
        False,
    ),
}


def result(
    tmp_path: Path, project: Path, case: str, *, renamed: bool
) -> tuple[str, set[tuple[str, str, str]], set[tuple[str, str, str]]]:
    first, second, recorded, _, _ = CASES[case]
    if recorded:
        image = first_read(tmp_path, project, first)
    else:
        (project / ".gitignore").write_text(".hard-eng/\n")
        design(project, KEPT, OLD)
        image = make_images(project, 1)[0]
        install_agent(tmp_path, "claude", 1, first)
        run_look(project, "codex", [image])
    design(project, KEPT, NEW)
    if recorded and renamed:
        image = move(image, project, "s-390.png")
    elif recorded:
        capture(image, project)
    elif renamed:
        image = image.rename(image.with_name("after-9.png"))
    install_agent(tmp_path, "claude", 1, second)
    record = run_look(project, "codex", [image])
    fails = {
        (split_rule_line(line)[0], item.strip(), "")
        for line in cast(list[str], record["rules"])
        if ": Fail" in line
        for item in fail_parts(line)[0]
    }
    moved = {
        (item["rule"], item["item"], item["reason"])
        for item in cast(list[dict[str, str]], record.get("not_counted", []))
    }
    return str(record["outcome"]), fails, moved


@pytest.mark.parametrize("case", list(CASES))
def test_a_renamed_picture_gives_the_items_that_a_kept_name_gives(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> None:
    kept, renamed = tmp_path / "kept", tmp_path / "renamed"
    kept.mkdir()
    renamed.mkdir()
    baseline = result(kept, look_project(kept, monkeypatch), case, renamed=False)
    actual = result(renamed, look_project(renamed, monkeypatch), case, renamed=True)
    _, _, _, expected, dropped = CASES[case]
    outcome, fails, moved = baseline
    assert outcome == expected
    assert bool(moved) == dropped
    assert bool(fails) == (expected == "findings")
    assert actual == baseline


def test_a_kept_name_has_no_alias() -> None:
    captures: list[dict[str, object]] = [
        {"image": name, "sha256": "digest", "route": ROUTE}
        for name in ("r-390.png", "s-390.png")
    ]
    read: list[dict[str, object]] = [
        {"file": "s-390.png", "sha256": "other", "picture": f"s-390.png {ROUTE}"},
        {"file": "r-390.png", "sha256": "digest", "picture": f"r-390.png {ROUTE}"},
    ]
    assert Pictures(captures).renames([("s-390.png", "digest")], read, []) == {}


def test_a_new_name_with_changed_bytes_is_an_open_read(
    tmp_path: Path, project: Path
) -> None:
    image = first_read(tmp_path, project)
    design(project, KEPT, NEW)
    image.write_bytes(image.read_bytes() + b"changed")
    renamed = move(image, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "findings"
    assert "not_counted" not in record


def test_equal_bytes_on_two_known_routes_are_not_the_same_picture(
    tmp_path: Path, project: Path
) -> None:
    image = first_read(tmp_path, project)
    design(project, KEPT, NEW)
    renamed = move(image, project, "s-390.png", "/other")
    install_agent(tmp_path, "claude", 1, new_item())
    assert run_look(project, "codex", [renamed])["outcome"] == "findings"


def test_equal_bytes_with_no_known_route_are_not_the_same_picture(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = make_images(project, 1)[0]
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    design(project, KEPT, NEW)
    renamed = image.rename(image.with_name("after-9.png"))
    install_agent(tmp_path, "claude", 1, new_item())
    assert run_look(project, "codex", [renamed])["outcome"] == "findings"


def test_two_earlier_pictures_with_equal_bytes_move_no_fail_text(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    first, second = make_images(project, 2)
    second.write_bytes(first.read_bytes())
    first, second = (
        move(first, project, "r-390.png"),
        move(second, project, "q-390.png"),
    )
    install_agent(
        tmp_path, "claude", 2, answer(2, "image-2.png: the sidebar is cramped")
    )
    run_look(project, "codex", [first, second])
    design(project, KEPT, NEW)
    renamed = move(first, project, "s-390.png")
    log = install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "findings"
    assert "the Email label" in "\n".join(cast(list[str], record["rules"]))
    assert "\nR1:" not in prompt_text(log)


def test_a_name_that_other_bytes_took_again_keeps_the_develop_result(
    tmp_path: Path, project: Path
) -> None:
    image = first_read(tmp_path, project)
    design(project, KEPT, NEW)
    kept = image.read_bytes()
    image.write_bytes(kept + b"other bytes")
    capture(image, project)
    moved = image.with_name("s-390.png")
    moved.write_bytes(kept)
    capture(moved, project)
    install_agent(
        tmp_path,
        "claude",
        2,
        full_answer(
            f'image-2.png: the Email label [judgement] breaks "{KEPT.rstrip(".")}" Fix: change it.'
        ).replace("VERDICT:", "Image image-2.png: a form\nVERDICT:"),
    )
    assert run_look(project, "codex", [image, moved])["outcome"] == "findings"


def test_an_earlier_read_off_the_branch_does_not_close_a_renamed_picture(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    git(project, "switch", "-qc", "side")
    (project / "side.txt").write_text("a commit of the side branch\n")
    commit(project, "side")
    image = move(make_images(project, 1)[0], project, "r-390.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    git(project, "switch", "-q", "-")
    design(project, KEPT, NEW)
    renamed = move(image, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, new_item())
    assert run_look(project, "codex", [renamed])["outcome"] == "findings"
