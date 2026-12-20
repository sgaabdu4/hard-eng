"""Only a unique earlier name with unchanged bytes and route can supply a closing read under a new name."""

import re
from collections.abc import Callable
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
    next_head,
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
Read = tuple[
    str, set[tuple[str, str, str]], set[tuple[str, str, str]], list[str], set[str]
]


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


def rename_keeping_record(
    image: Path, project: Path, name: str, route: str = ROUTE
) -> Path:
    moved = image.rename(image.with_name(name))
    capture(moved, project, route)
    return moved


def new_item(words: str = KEPT.rstrip(".")) -> str:
    return full_answer(
        f'image-1.png: the Email label [judgement] breaks "{words}" Fix: change it.'
    )


def first_read(
    tmp_path: Path,
    project: Path,
    reply: str = "",
    *,
    recorded: bool = True,
    history: list[Read] | None = None,
    name: str = "r-390.png",
) -> Path:
    """An open read of one picture under the name `name`, on one known route."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = make_images(project, 1)[0]
    if recorded:
        image = move(image, project, name)
    log = install_agent(tmp_path, "claude", 1, reply or good_answer(1))
    record = run_look(project, "codex", [image])
    if history is not None:
        history.append(read_result(record, log))
    return image


def equal_pair(project: Path) -> tuple[Path, Path]:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    first, second = make_images(project, 2)
    second.write_bytes(first.read_bytes())
    return first, second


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
    assert (
        entry["reason"]
        == "new in a design-delta read and quotes no added or changed design line"
    )
    [entry] = listed(record, "images")
    assert entry["file"] == "s-390.png"
    assert entry["picture"] == f"s-390.png {ROUTE}"
    assert entry["was"] == "r-390.png"
    design(project, KEPT, OLD, "Cards use borders.")
    again = move(renamed, project, "t-390.png")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [again])
    assert record["outcome"] == "findings"
    [latest] = listed(record, "images")
    assert latest["picture"] == f"t-390.png {ROUTE}"
    assert "was" not in latest
    assert "not_counted" not in record


@pytest.mark.parametrize("rerun", [False, True])
def test_a_second_rename_counts_a_new_item_after_a_same_commit_rename(
    tmp_path: Path, project: Path, rerun: bool
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = move(make_images(project, 1)[0], project, "r.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [image])["outcome"] == "clean"

    renamed = rename_keeping_record(image, project, "s.png")
    record = run_look(project, "codex", [renamed], ["--all"])
    assert record["outcome"] == "clean"
    [entry] = listed(record, "images")
    assert entry["file"] == "s.png" and entry["was"] == "r.png"
    if rerun:
        assert run_look(project, "codex", [renamed], ["--all"])["outcome"] == "clean"

    next_head(project)
    again = rename_keeping_record(renamed, project, "t.png")
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [again], ["--all"])
    assert record["outcome"] == "findings"
    assert "the Email label" in "\n".join(cast(list[str], record["rules"]))
    assert "was" not in listed(record, "images")[0]
    assert "not_counted" not in record


@pytest.mark.parametrize("route", [ROUTE, "/deals"])
def test_repeated_reads_allow_a_rename_only_on_one_stored_route(
    tmp_path: Path, project: Path, route: str
) -> None:
    image = first_read(tmp_path, project)
    next_head(project)
    capture(image, project, route)
    assert run_look(project, "codex", [image], ["--all"])["outcome"] == "clean"
    next_head(project)
    renamed = move(image, project, "s-390.png", route)
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed], ["--all"])
    [entry] = listed(record, "images")
    if route == ROUTE:
        assert record["outcome"] == "clean" and entry["was"] == image.name
        assert listed(record, "not_counted")[0]["reason"] == "new in a closing read"
    else:
        assert record["outcome"] == "findings" and "was" not in entry
        assert "not_counted" not in record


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
        full_answer(
            "image-2.png: the button is clipped. Fix: widen it.", ("Widths",)
        ).replace("VERDICT:", "Image image-2.png: a form\nVERDICT:"),
        False,
        "findings",
        False,
    ),
}


def rechecks(log: Path) -> list[str]:
    return re.findall(r"^R\d+: .+$", prompt_text(log), re.MULTILINE)


def closed_read(
    tmp_path: Path, project: Path, history: list[Read] | None = None
) -> Path:
    image = first_read(tmp_path, project, answer(1, CRAMPED), history=history)
    design(project, KEPT, NEW)
    image.write_bytes(image.read_bytes() + b"v2")
    capture(image, project)
    gone = "Recheck R1: gone. image-1.png: the card has room"
    log = install_agent(tmp_path, "claude", 1, answer(1, recheck=gone))
    record = run_look(project, "codex", [image])
    assert record["outcome"] == "clean"
    assert len(rechecks(log)) == 1
    if history is not None:
        history.append(read_result(record, log))
    return image


def result(
    tmp_path: Path,
    project: Path,
    case: str,
    flow: str,
    rename: Callable[[Path, Path, str], Path],
    *,
    renamed: bool,
) -> list[Read]:
    history: list[Read] = []
    first, second, recorded, _, _ = CASES[case]
    if "change" in flow and first == good_answer(1):
        image = closed_read(tmp_path, project, history)
    else:
        image = first_read(tmp_path, project, first, history=history)
    steps = flow.split()
    alias: str | None = None
    reply = answer(1, CRAMPED, STILL) if first == answer(1, CRAMPED) else first
    for number, step in enumerate(steps, 1):
        design(project, KEPT, NEW, f"Cards use {number} borders.")
        moving = step == "link" or (step == "rename" and renamed)
        alias = image.name if moving and len(history) == 1 else None
        if moving:
            image = rename(image, project, f"capture-{number}.png")
        else:
            if step == "change":
                image.write_bytes(image.read_bytes() + b"changed")
            capture(image, project)
        if number < len(steps):
            log = install_agent(tmp_path, "claude", 1, reply)
            previous = run_look(project, "codex", [image])
            assert previous["outcome"] == ("findings" if CRAMPED in reply else "clean")
            assert listed(previous, "images")[0].get("was") == alias
            history.append(read_result(previous, log))
    images = [image]
    if not recorded:
        manual = image.with_name("manual.png")
        manual.write_bytes(image.read_bytes() + b"manual")
        images.append(manual)
    log = install_agent(tmp_path, "claude", len(images), second)
    record = run_look(project, "codex", images)
    assert listed(record, "images")[0].get("was") == alias
    history.append(read_result(record, log))
    return history


def read_result(record: dict[str, object], log: Path) -> Read:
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
    text = prompt_text(log)
    closing = {
        frame
        for opening in (
            "already had their open read on this branch: ",
            "had their read on this branch: ",
        )
        for frame in re.findall(
            r"image-\d+\.png", text.partition(opening)[2].partition(". This is")[0]
        )
    }
    return (str(record["outcome"]), fails, moved, rechecks(log), closing)


@pytest.mark.parametrize("case", list(CASES))
@pytest.mark.parametrize("rename", [move, rename_keeping_record])
@pytest.mark.parametrize(
    "flow",
    [
        "rename",
        "link rename",
        "rename change",
        "rename change change",
        "rename change rename",
    ],
)
def test_a_renamed_picture_gives_the_items_that_a_kept_name_gives(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    case: str,
    flow: str,
    rename: Callable[[Path, Path, str], Path],
) -> None:
    kept, renamed = tmp_path / "kept", tmp_path / "renamed"
    kept.mkdir()
    renamed.mkdir()
    baseline = result(
        kept, look_project(kept, monkeypatch), case, flow, rename, renamed=False
    )
    actual = result(
        renamed, look_project(renamed, monkeypatch), case, flow, rename, renamed=True
    )
    _, _, _, expected, dropped = CASES[case]
    outcome, fails, moved, earlier, closing = baseline[-1]
    assert closing == {"image-1.png"}
    assert bool(earlier) == (CASES[case][0] == answer(1, CRAMPED))
    assert outcome == expected
    assert bool(moved) == dropped
    assert bool(fails) == (expected == "findings")
    reused = "change" in flow and CASES[case][0] == good_answer(1)
    second_rename = flow in ("link rename", "rename change rename")
    for index, (seen, control) in enumerate(zip(actual, baseline, strict=True)):
        if reused and index == 2:
            assert seen == ("clean", set(), set(), [], set())
        elif second_rename and index == len(actual) - 1:
            counted = fails | {(rule, item, "") for rule, item, _ in moved}
            assert seen == ("findings", counted, set(), [], set())
        else:
            assert seen == control


@pytest.mark.parametrize("rename", [move, rename_keeping_record])
@pytest.mark.parametrize("last", ["W", "Z"])
@pytest.mark.parametrize("copy_first", [False, True], ids=["original", "copy"])
def test_a_copy_of_the_previous_version_does_not_revive_a_closed_fail(
    tmp_path: Path,
    project: Path,
    rename: Callable[[Path, Path, str], Path],
    last: str,
    copy_first: bool,
) -> None:
    image = closed_read(tmp_path, project)
    original = image.read_bytes().removesuffix(b"v2")
    design(project, KEPT, OLD, "Cards use borders.")
    image = rename(image, project, "s.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [image], ["--all"])["outcome"] == "clean"

    design(project, KEPT, NEW, "Cards use borders.")
    image.write_bytes(image.read_bytes() + b"v3")
    capture(image, project)
    assert run_look(project, "codex", [image], ["--all"])["outcome"] == "clean"

    design(project, KEPT, NEW, "Cards use two borders.")
    copy = image.with_name("t.png")
    copy.write_bytes(image.read_bytes())
    image.write_bytes(original if last == "W" else image.read_bytes() + b"v4")
    capture(image, project)
    capture(copy, project)
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    images = [copy, image] if copy_first else [image, copy]
    record = run_look(project, "codex", images, ["--all"])
    assert (record["outcome"], rechecks(log)) == ("clean", [])


@pytest.mark.parametrize(
    ("rename", "deciding_route"), [(move, "/leads"), (rename_keeping_record, "/deals")]
)
@pytest.mark.parametrize("failed", ["/leads", "/deals"])
def test_a_default_name_reused_across_routes_keeps_the_develop_recheck(
    tmp_path: Path,
    project: Path,
    rename: Callable[[Path, Path, str, str], Path],
    deciding_route: str,
    failed: str,
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = move(make_images(project, 1)[0], project, "r.png", "/leads")
    leads = answer(1, CRAMPED, STILL) if failed == "/leads" else good_answer(1)
    install_agent(tmp_path, "claude", 1, leads)
    for version in (b"W", b"X", b""):
        if version:
            image.write_bytes(image.read_bytes() + version)
            capture(image, project, "/leads")
        else:
            image = rename(image, project, "capture-390.png", "/leads")
        record = run_look(project, "codex", [image], ["--all"])
        assert record["outcome"] == ("findings" if failed == "/leads" else "clean")
        next_head(project)

    image.write_bytes(image.read_bytes() + b"Y")
    capture(image, project, "/deals")
    gone = "Recheck R1: gone. image-1.png: the card has room"
    deals = full_answer(MEASURED) if failed == "/deals" else answer(1, recheck=gone)
    install_agent(tmp_path, "claude", 1, deals)
    record = run_look(project, "codex", [image], ["--all"])
    assert record["outcome"] == ("findings" if failed == "/deals" else "clean")

    next_head(project)
    copy = image.with_name("deals-390.png")
    copy.write_bytes(image.read_bytes())
    capture(copy, project, "/deals")
    image.write_bytes(image.read_bytes() + b"Z")
    capture(image, project, "/leads")
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "codex", [image, copy], ["--all"])
    if failed == deciding_route:
        assert record["outcome"] == "not done: the reviewer skipped Recheck R1"
        [point] = rechecks(log)
        assert (CRAMPED if failed == "/leads" else MEASURED) in point
        assert point.endswith("(frames: image-1.png)")
    else:
        assert (record["outcome"], rechecks(log)) == ("clean", [])


def default_capture(project: Path) -> tuple[Path, dict[str, bytes]]:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    image = move(make_images(project, 1)[0], project, "capture-390.png", "/leads")
    original = image.read_bytes()
    return image, {key: original + key.encode() for key in "WXYZ"}


@pytest.mark.parametrize("rename", [move, rename_keeping_record])
@pytest.mark.parametrize("failed", ["W", "X"])
def test_a_rename_after_route_and_byte_reuse_keeps_the_develop_recheck(
    tmp_path: Path,
    project: Path,
    rename: Callable[[Path, Path, str, str], Path],
    failed: str,
) -> None:
    image, data = default_capture(project)
    gone = "Recheck R1: gone. image-1.png: the card has room"
    still = f"Recheck R1: still shown. {MEASURED}"
    for version, route, moved in [
        ("W", "/leads", False),
        ("X", "/leads", False),
        ("W", "/deals", False),
        ("W", "/deals", True),
    ]:
        if moved:
            image = rename(image, project, "r.png", route)
            copy = image.with_name("deals-390.png")
            copy.write_bytes(data["X"])
            capture(copy, project, "/leads")
            images = [image, copy]
        else:
            image.write_bytes(data[version])
            capture(image, project, route)
            images = [image]
        reply = answer(len(images), recheck=gone)
        if version == failed:
            extra = "Image image-2.png: a card\n" if moved else ""
            reply = full_answer(MEASURED).replace(
                "VERDICT:", f"{extra}{still}\nVERDICT:"
            )
        install_agent(tmp_path, "claude", len(images), reply)
        record = run_look(project, "codex", images, ["--all"])
        assert record["outcome"] == ("findings" if version == failed else "clean")
        next_head(project)

    image.write_bytes(data["Y"])
    capture(image, project, "/leads")
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "codex", [image], ["--all"])
    if rename is rename_keeping_record and failed == "W":
        assert record["outcome"] == "not done: the reviewer skipped Recheck R1"
        [point] = rechecks(log)
        assert MEASURED in point
    else:
        assert (record["outcome"], rechecks(log)) == ("clean", [])


@pytest.mark.parametrize("rename", [move, rename_keeping_record])
def test_a_linked_copy_sees_a_capture_of_bytes_the_family_never_read(
    tmp_path: Path, project: Path, rename: Callable[[Path, Path, str], Path]
) -> None:
    original = first_read(tmp_path, project)
    next_head(project)
    moved = rename(original, project, "s.png")
    assert run_look(project, "codex", [moved], ["--all"])["outcome"] == "clean"
    next_head(project)
    original.write_bytes(moved.read_bytes() + b"deals")
    capture(original, project, "/deals")
    moved.with_suffix(".json").unlink()
    moved.write_bytes(original.read_bytes())
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [moved], ["--all"])
    assert record["outcome"] == "findings"
    assert listed(record, "images")[0]["picture"] == "s.png /deals"


@pytest.mark.parametrize("last", ["X", "Y"])
def test_an_unrelated_name_keeps_its_recheck_when_the_linked_copy_is_moved(
    tmp_path: Path, project: Path, last: str
) -> None:
    original = first_read(tmp_path, project)
    next_head(project)
    other = original.with_name("s.png")
    data = original.read_bytes() + b"other"
    other.write_bytes(data)
    capture(other, project)
    install_agent(tmp_path, "claude", 1, answer(1, CRAMPED))
    assert run_look(project, "codex", [other], ["--all"])["outcome"] == "findings"
    next_head(project)
    moved = rename_keeping_record(original, project, "t.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [moved], ["--all"])["outcome"] == "clean"
    next_head(project)
    move(moved, project, other.name)
    gone = "Recheck R1: gone. image-1.png: the card has room"
    install_agent(tmp_path, "claude", 1, answer(1, recheck=gone))
    assert run_look(project, "codex", [other], ["--all"])["outcome"] == "clean"
    next_head(project)
    other.write_bytes(data if last == "X" else data + b"changed")
    capture(other, project)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "codex", [other], ["--all"])
    assert record["outcome"] == "not done: the reviewer skipped Recheck R1"
    assert len(rechecks(log)) == 1 and CRAMPED in rechecks(log)[0]


@pytest.mark.parametrize("rename", [move, rename_keeping_record])
@pytest.mark.parametrize(
    ("before", "after", "final", "route", "expected"),
    [
        ("X", "", "X", "deals", "clean"),
        ("X", "", "X", "leads", "clean"),
        ("X", "", "Y", "deals", "findings"),
        ("WX", "", "X", "deals", "clean"),
        ("WX", "", "X", "leads", "clean"),
        ("WX", "", "Y", "deals", "findings"),
        ("XX", "", "X", "deals", "clean"),
        ("XX", "", "X", "leads", "clean"),
        ("XX", "", "Y", "deals", "findings"),
        ("XY", "", "Y", "deals", "clean"),
        ("XY", "", "Y", "leads", "clean"),
        ("XY", "", "X", "deals", "findings"),
        ("XY", "", "Z", "deals", "findings"),
        ("X", "W", "X", "deals", "findings"),
        ("X", "W", "X", "leads", "findings"),
        ("X", "W", "Y", "deals", "findings"),
        ("X", "W", "Y", "leads", "findings"),
        ("X", "X", "X", "deals", "clean"),
        ("X", "X", "X", "leads", "clean"),
        ("X", "X", "Y", "deals", "findings"),
        ("X", "Y", "Y", "deals", "clean"),
        ("X", "Y", "Y", "leads", "clean"),
        ("X", "Y", "X", "deals", "findings"),
        ("X", "Y", "Z", "deals", "findings"),
    ],
)
def test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name(
    tmp_path: Path,
    project: Path,
    rename: Callable[[Path, Path, str, str], Path],
    before: str,
    after: str,
    final: str,
    route: str,
    expected: str,
) -> None:
    image, data = default_capture(project)
    image.write_bytes(data["W"])
    capture(image, project, "/leads")
    copy = image.with_name("after.png")
    copy.write_bytes(image.read_bytes())
    install_agent(tmp_path, "claude", 1, good_answer(1))
    first = run_look(project, "codex", [copy], ["--all"])
    assert listed(first, "images")[0]["picture"] == "after.png /leads"

    for version in before:
        next_head(project)
        image.write_bytes(data[version])
        capture(image, project, "/dashboard")
        assert run_look(project, "codex", [image], ["--all"])["outcome"] == "clean"
    next_head(project)
    moved = rename(image, project, "dashboard-390.png", "/dashboard")
    assert run_look(project, "codex", [moved], ["--all"])["outcome"] == "clean"
    if after:
        next_head(project)
        moved.write_bytes(data[after])
        capture(moved, project, "/dashboard")
        assert run_look(project, "codex", [moved], ["--all"])["outcome"] == "clean"

    next_head(project)
    image.write_bytes(data[final])
    capture(image, project, f"/{route}")
    copy.write_bytes(image.read_bytes())
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [copy], ["--all"])
    picture = "after.png" if expected == "clean" else f"after.png /{route}"
    assert (record["outcome"], listed(record, "images")[0]["picture"]) == (
        expected,
        picture,
    )
    assert bool(record.get("not_counted")) == (expected == "clean")


def test_a_kept_name_has_no_alias() -> None:
    captures: list[dict[str, object]] = [
        {"image": name, "sha256": "digest", "route": ROUTE}
        for name in ("r-390.png", "s-390.png")
    ]
    read: list[dict[str, object]] = [
        {"file": "s-390.png", "sha256": "other", "picture": f"s-390.png {ROUTE}"},
        {"file": "r-390.png", "sha256": "digest", "picture": f"r-390.png {ROUTE}"},
    ]
    known = Pictures(captures)
    assert known.renames([("s-390.png", "digest")], [read], set()) == {}
    assert known.aliases == {}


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


def test_two_earlier_pictures_with_equal_bytes_move_no_fail_text(
    tmp_path: Path, project: Path
) -> None:
    first, second = equal_pair(project)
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
