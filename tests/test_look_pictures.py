"""One owner tells which screen a picture shows: each row of the answer table of the next-wave plan, which the history keeps, with stored entries in the form the released writer wrote, checked through both the carry of earlier findings and the closing read."""

import json
import os
from pathlib import Path

import look
import look_ends
import look_pictures
import pytest
from conftest import commit, git
from test_look import judged_rule_names, look_project, next_head

project = pytest.fixture(look_project)

ITEM = "image-1.png: the card is cramped"


def captured(project: Path, name: str, digest: str, route: str) -> None:
    """The capture record that `browser capture` keeps for one file name; a capture again under the name replaces it."""
    folder = project / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    record = {"image": name, "sha256": digest, "route": route}
    (folder / name).with_suffix(".json").write_text(json.dumps(record))


def entry(
    file: str, digest: str, picture: str | None, name: str = "image-1.png"
) -> dict[str, object]:
    """A stored image entry as the released writer wrote it; `picture` None is a route-less entry of a writer before routes."""
    stored: dict[str, object] = {
        "name": name,
        "file": file,
        "sha256": digest,
        "read": True,
    }
    return stored if picture is None else {**stored, "picture": picture}


def stored(
    project: Path, entries: list[dict[str, object]], fails: bool, age: int
) -> None:
    """A clean or findings record at the head; a higher `age` is an older record."""
    head = git(project, "rev-parse", "HEAD").strip()
    digests = [str(item["sha256"]) for item in entries]
    path = look.record_path(project, head, [*digests, str(age)])
    path.parent.mkdir(parents=True, exist_ok=True)
    rule = judged_rule_names()[0]
    record = {
        "head": head,
        "outcome": "findings" if fails else "clean",
        "images": entries,
        "rules": [f"{rule}: Fail — {ITEM} Fix: give it room."] if fails else [],
    }
    path.write_text(json.dumps(record))
    when = 1_700_000_000 - age * 60
    os.utime(path, (when, when))


def next_read(project: Path, file: str, digest: str) -> tuple[bool, bool]:
    """Whether the next head's review of this picture gets the earlier finding back, and whether it is a closing read."""
    next_head(project)
    head = git(project, "rev-parse", "HEAD").strip()
    pairs = [("image-1.png", file, digest)]
    links = look_ends.rename_links(project, head, "", [(file, digest)])
    found, _, ends = look_ends.earlier_ends(
        project, head, "", pairs, judged_rule_names(), {}, "", links
    )
    return bool(found), "image-1.png" in ends.closing


def test_captures_at_equal_distances_from_a_merge_stay_tied(project: Path) -> None:
    base = git(project, "rev-parse", "HEAD").strip()
    tree = git(project, "rev-parse", "HEAD^{tree}").strip()
    left = git(project, "commit-tree", tree, "-p", base, "-m", "left").strip()
    right = git(project, "commit-tree", tree, "-p", base, "-m", "right").strip()
    merge = git(
        project, "commit-tree", tree, "-p", left, "-p", right, "-m", "merge"
    ).strip()
    captures: look_pictures.Captures = [{"commit": left}, {"commit": right}]
    assert look_pictures.nearest_captures(project, merge, captures) == captures


@pytest.fixture
def ignored(project: Path) -> Path:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "ignore")
    return project


def test_another_route_under_the_same_default_name_gets_no_finding(
    ignored: Path,
) -> None:
    stored(ignored, [entry("capture-390.png", "d1", "capture-390.png /leads")], True, 1)
    captured(ignored, "capture-390.png", "d2", "/deals")
    assert next_read(ignored, "capture-390.png", "d2") == (False, False)


@pytest.mark.parametrize(
    ("name", "expected"),
    [("s.png", (True, True)), ("r.png", (False, True)), ("t.png", (False, False))],
)
def test_develop_records_keep_equal_pictures_under_separate_names(
    ignored: Path, name: str, expected: tuple[bool, bool]
) -> None:
    stored(ignored, [entry("r.png", "same", "r.png /p")], False, 2)
    stored(ignored, [entry("s.png", "same", "s.png /p")], True, 1)
    captured(ignored, name, "same", "/p")
    assert next_read(ignored, name, "same") == expected


def test_an_old_name_read_in_the_linking_run_breaks_the_link(ignored: Path) -> None:
    stored(ignored, [entry("r.png", "same", "r.png /p")], False, 2)
    renamed = {**entry("s.png", "same", "s.png /p"), "was": "r.png"}
    other = entry("r.png", "other", "r.png /p", "image-2.png")
    stored(ignored, [renamed, other], True, 1)
    captured(ignored, "t.png", "same", "/p")
    assert next_read(ignored, "t.png", "same") == (False, False)


def test_a_released_writer_route_gives_way_to_the_capture_of_its_name_and_bytes(
    ignored: Path,
) -> None:
    stored(
        ignored,
        [
            entry("a.png", "same", "a.png /deals"),
            entry("b.png", "same", "b.png /deals", "image-2.png"),
        ],
        True,
        1,
    )
    captured(ignored, "a.png", "same", "/leads")
    captured(ignored, "b.png", "same", "/deals")
    assert next_read(ignored, "a.png", "same") == (True, True)


def test_a_recaptured_name_whose_old_bytes_another_route_holds_falls_back(
    ignored: Path,
) -> None:
    stored(ignored, [entry("a.png", "old", "a.png /deals")], True, 1)
    captured(ignored, "a.png", "new", "/leads")
    captured(ignored, "b.png", "old", "/deals")
    assert next_read(ignored, "a.png", "new") == (True, True)


def test_a_renamed_copy_reused_for_another_route_gets_no_finding(
    ignored: Path,
) -> None:
    stored(ignored, [entry("after.png", "leads", "after.png /leads")], True, 1)
    captured(ignored, "leads.png", "leads", "/leads")
    captured(ignored, "deals.png", "deals", "/deals")
    assert next_read(ignored, "after.png", "deals") == (False, False)


def test_a_renamed_copy_of_bytes_that_two_routes_show_falls_back(
    ignored: Path,
) -> None:
    stored(ignored, [entry("after.png", "empty", "after.png /deals")], True, 1)
    captured(ignored, "leads.png", "empty", "/leads")
    captured(ignored, "deals.png", "empty", "/deals")
    captured(ignored, "other.png", "other", "/leads")
    assert next_read(ignored, "after.png", "other") == (True, True)


@pytest.mark.parametrize("picture", [None, "after-390.png"])
@pytest.mark.parametrize("clean_is_newer", [True, False])
def test_a_routed_finding_wins_over_a_route_less_clean_record_in_any_order(
    ignored: Path, picture: str | None, clean_is_newer: bool
) -> None:
    routed = entry("after-390.png", "first", "after-390.png /leads")
    stored(ignored, [routed], True, 2 if clean_is_newer else 1)
    manual = entry("after-390.png", "manual", picture)
    stored(ignored, [manual], False, 1 if clean_is_newer else 2)
    captured(ignored, "after-390.png", "again", "/leads")
    assert next_read(ignored, "after-390.png", "again") == (True, True)


@pytest.mark.parametrize("picture", [None, "shot.png"])
def test_a_route_less_or_bare_entry_alone_is_a_fallback_match(
    ignored: Path, picture: str | None
) -> None:
    stored(ignored, [entry("shot.png", "manual", picture)], True, 1)
    captured(ignored, "shot.png", "capture", "/leads")
    assert next_read(ignored, "shot.png", "capture") == (True, True)


def test_a_picture_with_no_capture_record_is_a_fallback_match_for_a_routed_entry(
    ignored: Path,
) -> None:
    stored(ignored, [entry("shot.png", "first", "shot.png /leads")], True, 1)
    assert next_read(ignored, "shot.png", "manual") == (True, True)


def test_a_newer_routed_finding_wins_over_an_older_route_less_clean_record_for_a_picture_with_no_route(
    ignored: Path,
) -> None:
    stored(ignored, [entry("after.png", "first", "after.png /leads")], True, 1)
    stored(ignored, [entry("after.png", "manual", None)], False, 2)
    assert next_read(ignored, "after.png", "again") == (True, True)


def _entry(
    file: str, digest: str, route: str = ""
) -> tuple[dict[str, object], tuple[str, str]]:
    return {"file": file, "sha256": digest}, (file, route)


HELD = [
    [_entry("settings.png", "tablet"), _entry("settings.png", "phone")],
    [_entry("settings.png", "phone"), _entry("settings.png", "tablet")],
    [_entry("settings.png", "tablet")],
    [_entry("settings.png", "tablet", "/a"), _entry("settings.png", "phone", "/b")],
    [_entry("settings.png", "tablet"), _entry("settings.png", "tablet")],
]
RUN = [
    ("settings.png", "tablet"),
    ("settings.png", "phone"),
    ("settings.png", "new"),
    ("settings.png", "other new"),
    ("settings.png", "routed"),
    ("list.png", "list"),
    ("settings.png", "tablet"),
    ("reglages.png", "tablet"),
]
ROUTED: list[dict[str, object]] = [
    {"image": "settings.png", "sha256": "routed", "route": "/a"}
]


NAMES = [_entry("settings.png", "tablet"), _entry("list.png", "list")]
LIST = [_entry("list.png", "list")]
ONE, FIRST, SECOND, LISTED = HELD[2][0][0], NAMES[0][0], NAMES[1][0], LIST[0][0]
Owned = dict[int, tuple[int, dict[str, object]] | None]
OWNERS: dict[
    str, tuple[list[list[tuple[dict[str, object], tuple[str, str]]]], Owned]
] = {
    "one-tablet": ([HELD[2]], {0: (0, ONE)}),
    "one-new-bytes": ([HELD[2]], {2: (0, ONE)}),
    "one-routed": ([HELD[2]], {4: (0, ONE)}),
    "one-beside-other-names": ([HELD[2]], {0: (0, ONE), 5: None, 7: None}),
    "one-routed-beside-list": ([HELD[2]], {4: (0, ONE), 5: None}),
    "one-name-twice-in-run": ([HELD[2]], {0: None, 2: None}),
    "one-routed-name-twice-in-run": ([HELD[2]], {0: None, 4: None, 5: None}),
    "names-each-once": ([NAMES], {0: (0, FIRST), 5: (0, SECOND)}),
    "names-new-bytes": ([NAMES], {2: (0, FIRST), 5: (0, SECOND), 7: None}),
    "names-one-twice-in-run": ([NAMES], {0: None, 1: None, 5: (0, SECOND)}),
    "two-records": ([LIST, HELD[2]], {0: (1, ONE), 5: (0, LISTED), 7: None}),
    "record-twice": ([HELD[0]], {0: None}),
    "record-twice-beside-list": ([HELD[0]], {1: None, 5: None}),
    "record-twice-other-order": ([HELD[1]], {0: None, 1: None, 7: None}),
    "two-routes": ([HELD[3]], {4: None}),
    "two-routes-beside-others": ([HELD[3]], {4: None, 5: None, 7: None}),
    "twin-bytes": ([HELD[4]], {0: None}),
}


@pytest.mark.parametrize(("records", "owned"), OWNERS.values(), ids=list(OWNERS))
def test_owners_give_each_picture_its_fixed_entry_in_every_order(
    records: list[list[tuple[dict[str, object], tuple[str, str]]]], owned: Owned
) -> None:
    from itertools import permutations

    known = look_pictures.Pictures(ROUTED)
    for order in permutations(owned):
        run = [RUN[n] for n in order]
        assert known.owners(run, records) == {RUN[n]: owned[n] for n in owned}


def test_a_name_twice_in_the_run_or_in_the_record_gives_no_entry() -> None:
    known = look_pictures.Pictures(ROUTED)
    tablet, new, routed, copy = RUN[0], RUN[2], RUN[4], RUN[7]
    alone = HELD[2][0][0]
    beside = [_entry("settings.png", "routed", "/a"), _entry("settings.png", "tablet")]
    assert known.owners([tablet], [HELD[2]]) == {tablet: (0, alone)}
    assert known.owners([tablet, copy], [HELD[2]]) == {tablet: (0, alone), copy: None}
    assert known.owners([tablet], [HELD[0]]) == {tablet: None}
    assert known.owners([routed], [HELD[3]]) == {routed: None}
    assert known.owners([tablet, new], [HELD[2]]) == {tablet: None, new: None}
    for run in ([routed, tablet], [tablet, routed]):
        assert known.owners(run, [beside]) == {routed: None, tablet: None}
