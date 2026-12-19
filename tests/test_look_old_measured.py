"""An item of a measured kind on a picture that the change did not touch does not count while the base capture holds the same measured value for its key and the design files did not change."""

import re
from pathlib import Path

import look_ends
import look_facts
import look_pictures
import pytest
import ui_measure
from conftest import SOURCE, commit, git
from test_look import (
    PNG,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    next_head,
    prompt_text,
    run_look,
)
from test_look_ends import branch_off, not_counted
from test_look_facts import text_fact, values
from test_look_findings_cover import answer

project = pytest.fixture(look_project)

LEFT = values(texts=[text_fact("Header line", 14, align="start", centred=False)])
RIGHT = values(texts=[text_fact("Header line", 14, align="end", centred=False)])
SMALL = values(texts=[text_fact("Hint", 10.5, under=True)])
NOT_CENTRED = "image-1.png: Header line [align] the header line is not centred"
TOO_SMALL = "image-1.png: Hint [size] the hint is too small"
OLD = (
    "old: the picture is untouched, the base capture has the same measured facts "
    "for the key and any elements named by a [weight] or [line] claim, and DESIGN.md "
    "and UI-LIBRARY.md are unchanged. [colour] always counts. This item counts again "
    "when the picture, those facts, DESIGN.md or UI-LIBRARY.md changes"
)
CHECKS = SOURCE / ".agents/skills/he-ship/references/checks.md"


def pictures(
    project: Path,
    base: dict[str, object] | None,
    head: dict[str, object] | None,
    *,
    changed: bool = False,
    design: str = "",
    base_image: str | None = "before-0.png",
    base_route: str = "/leads",
    base_steps: list[str] | None = None,
    earlier: dict[str, object] | None = None,
    later: bool = False,
) -> list[Path]:
    """With `base_image`, the base branch holds a capture with the head's bytes (or other bytes when `changed`). With `design`, that file is committed on the base and rewritten on the branch. With `earlier`, an earlier commit of the branch holds a third capture of the same bytes with these facts. With `later`, one more commit follows the capture."""
    if design:
        (project / design).write_text("# Design\n\nCards are plain.\n")
    branch_off(project)
    images = make_images(project, 1)
    if base_image is not None:
        before = images[0].with_name(base_image)
        before.write_bytes(images[0].read_bytes())
        ui_measure.write_record(
            project, before, 390, [], base_route, measured=base, steps=base_steps
        )
    if design:
        (project / design).write_text("# Design\n\nCards have a rule above them.\n")
    next_head(project)
    if earlier:
        copy = images[0].with_name("aaa-earlier.png")
        copy.write_bytes(images[0].read_bytes())
        ui_measure.write_record(project, copy, 390, [], "/leads", measured=earlier)
        next_head(project)
    if changed:
        images[0].write_bytes(PNG + b"changed" * 4)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=head)
    if later:
        (project / "README.md").write_text("a later note\n")
        commit(project, "later")
    return images


def read_item(
    tmp_path: Path, project: Path, images: list[Path], item: str
) -> dict[str, object]:
    install_agent(tmp_path, "claude", 1, answer(1, item))
    return run_look(project, "claude", images)


@pytest.mark.parametrize("same", [True, False], ids=["unchanged", "changed"])
def test_an_untouched_rename_uses_the_current_measurements(
    tmp_path: Path, project: Path, same: bool
) -> None:
    [image] = pictures(project, LEFT, RIGHT if same else LEFT)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "claude", [image])["outcome"] == "clean"
    next_head(project)
    renamed = image.rename(image.with_name("renamed.png"))
    ui_measure.write_record(
        project, renamed, 390, [], "/leads", measured=LEFT if same else RIGHT
    )
    judgement = "image-1.png: the card is cramped [judgement]"
    install_agent(tmp_path, "claude", 1, answer(1, f"{judgement}; {NOT_CENTRED}"))
    record = run_look(project, "claude", [renamed], ["--all"])
    [entry] = listed(record, "images")
    assert entry.get("was") == image.name
    assert entry["picture"] == "renamed.png /leads"
    assert record["outcome"] == ("clean" if same else "findings")
    expected = [(judgement, look_ends.UNTOUCHED)]
    if same:
        expected.append((NOT_CENTRED, OLD))
    assert [(item["item"], item["reason"]) for item in not_counted(record)] == expected


def test_a_measured_item_on_an_untouched_picture_with_the_same_base_facts_does_not_count(
    tmp_path: Path, project: Path
) -> None:
    record = read_item(tmp_path, project, pictures(project, LEFT, LEFT), NOT_CENTRED)
    assert record["outcome"] == "clean"
    assert [entry["rule"] for entry in not_counted(record)] == ["Alignment"]


def test_the_old_measured_line_says_why_and_when_it_counts_again(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    read_item(tmp_path, project, pictures(project, LEFT, LEFT), NOT_CENTRED)
    line = rf"^- not counted: Alignment: .*{re.escape(NOT_CENTRED)}.* \({re.escape(OLD)}\)$"
    assert re.search(line, capsys.readouterr().out, re.MULTILINE)


def test_a_code_stamped_item_on_an_untouched_picture_with_the_same_base_facts_does_not_count(
    tmp_path: Path, project: Path
) -> None:
    record = read_item(tmp_path, project, pictures(project, SMALL, SMALL), TOO_SMALL)
    assert record["outcome"] == "clean"
    assert [entry["reason"] for entry in not_counted(record)] == [OLD]


def prior_size_fail(tmp_path: Path, project: Path) -> list[Path]:
    images = pictures(project, SMALL, SMALL, changed=True)
    assert read_item(tmp_path, project, images, TOO_SMALL)["outcome"] == "findings"
    images[0].write_bytes(PNG + bytes([0]) * 20)
    next_head(project)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=SMALL)
    return images


def test_an_earlier_measured_fail_on_an_untouched_picture_is_not_added_back(
    tmp_path: Path, project: Path
) -> None:
    images = prior_size_fail(tmp_path, project)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images, extra=["--all"])
    assert record["outcome"] == "clean"
    assert [entry["reason"] for entry in not_counted(record)] == [OLD]


def test_a_measured_item_on_a_changed_picture_still_counts(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT, changed=True)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


@pytest.mark.parametrize("base_image", ["aaa-0.png", "zzz-0.png"])
@pytest.mark.parametrize("base", [RIGHT, None], ids=["differing", "no facts"])
def test_a_measured_item_whose_base_facts_differ_still_counts(
    tmp_path: Path,
    project: Path,
    base: dict[str, object] | None,
    base_image: str,
) -> None:
    images = pictures(project, base, LEFT, base_image=base_image)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def recapture_base(project: Path, image: Path, name: str, same_bytes: bool) -> None:
    git(project, "switch", "--detach", "origin/main")
    assert not git(project, "status", "--porcelain")
    before = image.with_name(name)
    before.write_bytes(image.read_bytes() if same_bytes else PNG + b"different")
    ui_measure.write_record(project, before, 390, [], "/leads", measured=LEFT)
    git(project, "switch", "-")


@pytest.mark.parametrize("reviewed", [True, False], ids=["rerun", "first-read"])
@pytest.mark.parametrize(
    ("name", "same_bytes", "first_outcome"),
    [
        ("before-0.png", True, "clean"),
        ("second-0.png", True, "findings"),
        ("before-0.png", False, "findings"),
    ],
    ids=["replace", "tie", "changed-bytes"],
)
def test_recapturing_missing_base_facts_before_or_after_the_first_look(
    tmp_path: Path,
    project: Path,
    reviewed: bool,
    name: str,
    same_bytes: bool,
    first_outcome: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    images = pictures(project, values(radii=[{"at": "Button", "px": 6}]), LEFT)
    install_agent(tmp_path, "claude", 1, answer(1, NOT_CENTRED))
    if reviewed:
        assert run_look(project, "claude", images)["outcome"] == "findings"
        assert f"  {NOT_CENTRED}" in capsys.readouterr().out.splitlines()
    recapture_base(project, images[0], name, same_bytes)
    record = run_look(project, "claude", images)
    if reviewed:
        assert "this head already has a findings verdict" in capsys.readouterr().out
        assert record["outcome"] == "findings"
    else:
        assert record["outcome"] == first_outcome
        assert bool(not_counted(record)) == (first_outcome == "clean")


@pytest.mark.parametrize(
    ("base_image", "name", "expected"),
    [
        ("before-0.png", "before-0.png", "clean"),
        ("before-0.png", "second-0.png", "findings"),
        (None, "new-0.png", "clean"),
    ],
    ids=["replace", "tie", "no-base"],
)
def test_recapturing_missing_base_facts_then_committing_an_unrelated_change(
    tmp_path: Path, project: Path, base_image: str | None, name: str, expected: str
) -> None:
    base = values(radii=[{"at": "Button", "px": 6}])
    images = pictures(project, base, LEFT, base_image=base_image)
    first = read_item(tmp_path, project, images, NOT_CENTRED)
    assert first["outcome"] == "findings"
    assert not_counted(first) == []
    recapture_base(project, images[0], name, same_bytes=True)
    (project / "README.md").write_text("another note\n")
    head = commit(project, "update notes")
    recheck = f"Recheck R1: still shown. {NOT_CENTRED}"
    install_agent(tmp_path, "claude", 1, answer(1, NOT_CENTRED, recheck))
    second = run_look(project, "claude", images)
    assert second["head"] == head != first["head"]
    assert listed(first, "images")[0]["inputs"] == listed(second, "images")[0]["inputs"]
    assert second["outcome"] == expected
    assert [item["item"] for item in not_counted(second)] == (
        [NOT_CENTRED] if expected == "clean" else []
    )


def ends_for(
    project: Path,
    base: dict[str, object] | None,
    head: dict[str, object] | None,
    *,
    dirty: bool = False,
) -> "look_ends.Ends":
    """The ends of a run on one picture whose base and head captures have equal bytes and these facts, with no reviewer."""
    from look_pictures import Pictures

    start = branch_off(project)
    next_head(project)
    commit = git(project, "rev-parse", "HEAD").strip()
    digest = "d" * 64
    shared: dict[str, object] = {"sha256": digest, "route": "/leads"}
    captures = [
        {**shared, "image": "before.png", "commit": start, "dirty": dirty}
        | ({"measured": base} if base else {}),
        {**shared, "image": "after.png", "commit": commit, "dirty": False}
        | ({"measured": head} if head else {}),
    ]
    pairs: list[tuple[str, str, str]] = [("image-1.png", "after.png", digest)]
    return look_ends.ends_of(
        project, commit, pairs, [], Pictures(captures), start, set(), {}
    )


def counted(ends: "look_ends.Ends", line: str) -> bool:
    """True when the Fail line stays a Fail line after `without_uncounted`."""
    return look_ends.without_uncounted("findings", [line], ends)[0] == "findings"


@pytest.mark.parametrize("matching", [True, False], ids=["equal", "different"])
@pytest.mark.parametrize("older", [False, True], ids=["update-only", "older-base"])
def test_the_update_capture_decides_the_measured_item_on_an_untouched_picture(
    project: Path, matching: bool, older: bool
) -> None:
    from test_base_capture_counts import SCREEN, save, update

    start = branch_off(project)
    first = update(project)
    head = save(project, SCREEN)
    digest = "d" * 64
    shared = {"sha256": digest, "route": "/leads", "dirty": False, "width": 390}
    facts = LEFT if matching else RIGHT
    captures: list[dict[str, object]] = [
        {**shared, "image": "before.png", "commit": first, "measured": facts},
        {**shared, "image": "after.png", "commit": head, "measured": LEFT},
    ]
    if older:
        captures.append(
            {
                **shared,
                "image": "old.png",
                "commit": start,
                "measured": RIGHT if matching else LEFT,
            }
        )
    frame = "image-1.png"
    ends = look_ends.ends_of(
        project,
        head,
        start,
        [(frame, "after.png", digest)],
        [],
        look_pictures.Pictures(captures),
        start,
    )
    assert ends.untouched == {frame}
    assert ends.measured == {frame: (LEFT, facts)}
    assert (
        counted(ends, f"Alignment: Fail — {NOT_CENTRED} Fix: change it.")
        is not matching
    )


@pytest.mark.parametrize("matching", ["base", "update"])
def test_the_matching_dialog_steps_decide_which_capture_holds_the_old_item(
    tmp_path: Path, project: Path, matching: str
) -> None:
    from test_base_capture_counts import SCREEN, save, update

    branch_off(project)
    images = make_images(project, 1)
    for name in ("base", "update", "head"):
        if name == "update":
            update(project)
        elif name == "head":
            save(project, SCREEN)
        image = images[0] if name == "head" else images[0].with_name(f"{name}.png")
        image.write_bytes(images[0].read_bytes())
        steps = ["click"] if name in (matching, "head") else ["click"] * 3
        ui_measure.write_record(
            project,
            image,
            390,
            [],
            "/dialog",
            measured=LEFT,
            steps=steps,
            image_height=900,
            viewport_height=900,
        )
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "clean"
    assert [item["reason"] for item in not_counted(record)] == [OLD]


def test_a_colour_item_on_an_untouched_picture_still_counts(
    project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(
        look_facts.FACTS,
        "colour",
        lambda measured: [look_facts.Fact("Header line", True, 1, "", "pale")],
    )
    ends = ends_for(project, LEFT, LEFT)
    assert ends.untouched == {"image-1.png"}
    colour = (
        "Alignment: Fail — image-1.png: Header line [colour] too pale Fix: change it."
    )
    assert counted(ends, colour)
    assert not counted(ends, colour.replace("[colour]", "[align]"))


def test_a_base_record_with_facts_for_other_keys_only_still_counts(
    project: Path,
) -> None:
    other = values(texts=[text_fact("Footer", 12, align="start", centred=False)])
    ends = ends_for(project, other, LEFT)
    assert ends.untouched == {"image-1.png"}
    line = f"Alignment: Fail — {NOT_CENTRED} Fix: change it."
    assert counted(ends, line)


def test_a_head_capture_with_no_facts_still_counts(project: Path) -> None:
    ends = ends_for(project, LEFT, None)
    assert ends.untouched == {"image-1.png"}
    assert counted(ends, f"Alignment: Fail — {NOT_CENTRED} Fix: change it.")


def test_a_current_capture_does_not_borrow_missing_inputs(
    project: Path,
) -> None:
    images = pictures(project, LEFT, None)
    digest = look_pictures.capture_records(project)[0]["sha256"]
    assert look_pictures.image_inputs(
        project, ["image-1.png"], [str(digest)], [images[0].name]
    ) == ({}, {}, {})


def test_a_dirty_base_capture_leaves_the_picture_touched(project: Path) -> None:
    assert ends_for(project, LEFT, LEFT, dirty=True).untouched == frozenset()


@pytest.mark.parametrize("design", ["DESIGN.md", "UI-LIBRARY.md"])
def test_a_measured_item_counts_when_the_design_file_changed(
    tmp_path: Path, project: Path, design: str
) -> None:
    images = pictures(project, LEFT, LEFT, design=design)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def test_the_untouched_note_names_both_design_files(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    assert (
        "Code does not count a [judgement] item on them. An item of a measured kind "
        "other than [colour] does not count when a base capture of the same screen "
        "has the same measured value for its key (for a [weight] or [line] item, "
        "also for each element its note names) and DESIGN.md and UI-LIBRARY.md "
        "did not change; else it counts."
    ) in re.sub(r"\s+", " ", prompt_text(log))


def test_the_rule_text_names_the_old_measured_item_rule() -> None:
    assert (
        "A `[judgement]` item on an image that the change did not touch "
        "(a capture from a clean checkout at or before the branch point has the "
        "same bytes) does not count. Nor does an [old measured item]"
        "(look.md#old-measured-items) on it. The image's browser findings are old "
        "when that same-bytes capture has each of them too, as `look` matches them: "
        "they fail nothing in `look` or an `N/A — unchanged:` line."
    ) in CHECKS.read_text()
    rule = CHECKS.with_name("look.md").read_text()
    conditions = (
        "An old measured item does not count.",
        "`look` lists it under `not counted`.",
        "Leave it: it needs no fix, no dispute and no debt record.",
        "An item is old when all of these hold:",
        "Its kind is measured (every kind but `[judgement]`), other than `[colour]`.",
        "Its image is untouched (checks.md defines this).",
        (
            "The capture of its bytes that counts at the head (the head capture) "
            "and a clean capture of the same bytes at or before the branch point "
            "(the base capture) show the same route and state at the same viewport size."
        ),
        "The base capture nearest to the branch point decides.",
        "When several are equally near, all must agree on the required facts.",
        (
            "The head and base captures hold the same facts for the item's element "
            "and, for a `[weight]` or `[line]` item, for each element its note names."
        ),
        "A fact missing on either side makes the item count.",
        (
            "If a measured item counts on an untouched image or one with no base "
            "capture and neither design file changed, take one new clean capture of "
            "the same route, state and viewport size at the branch point. Use the old "
            "base capture's file name when one exists, never the head image's name, "
            "and check that it has the head image's bytes (`sha256` in the two "
            "`.hard-eng/browser` records; command in "
            "[checks.md](checks.md#ui-evidence-in-the-pr)). Then commit a change "
            "that keeps the head capture current, run `look` again and fix the item "
            "if it still counts."
        ),
        "`DESIGN.md` and `UI-LIBRARY.md` have the same content as at the branch point.",
        (
            "This also holds for a measured item whose verdict code wrote "
            "(`— code:`), and for a measured Fail of an earlier read."
        ),
        "Browser findings follow the rule in checks.md.",
        "Every other measured item counts in every read.",
        "You may change the image or either design file.",
        "Then fix each item that now counts.",
    )
    assert [condition for condition in conditions if condition not in rule] == []


@pytest.mark.parametrize("base_image", ["aaa-0.png", "zzz-0.png"])
def test_the_current_capture_of_the_frame_decides_whichever_file_sorts_first(
    tmp_path: Path, project: Path, base_image: str
) -> None:
    centred = values(texts=[text_fact("Header line", 14, align="center", centred=True)])
    images = pictures(project, centred, LEFT, base_image=base_image)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


@pytest.mark.parametrize(
    ("earlier", "head", "outcome"),
    [(LEFT, RIGHT, "findings"), (RIGHT, LEFT, "clean")],
    ids=["earlier equals base", "current equals base"],
)
def test_with_three_captures_of_equal_bytes_the_current_capture_decides(
    tmp_path: Path,
    project: Path,
    earlier: dict[str, object],
    head: dict[str, object],
    outcome: str,
) -> None:
    images = pictures(project, LEFT, head, earlier=earlier)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == outcome


def test_a_base_file_reads_the_current_capture_with_equal_bytes(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, RIGHT)
    log = install_agent(tmp_path, "claude", 1, answer(1, NOT_CENTRED))
    record = run_look(project, "claude", [images[0].with_name("before-0.png")])
    assert record["outcome"] == "findings"
    assert "align end" in prompt_text(log)


def test_an_earlier_branch_file_uses_the_current_capture_with_equal_bytes(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT, earlier=RIGHT)
    result = read_item(
        tmp_path, project, [images[0].with_name("aaa-earlier.png")], NOT_CENTRED
    )
    assert result["outcome"] == "clean"


@pytest.mark.parametrize("other_name", ["aaa.png", "zzz.png"])
@pytest.mark.parametrize(("route", "steps"), [("/orders", None), ("/leads", ["click"])])
def test_a_renamed_copy_with_two_current_screens_cannot_clear_an_item(
    tmp_path: Path, project: Path, other_name: str, route: str, steps: list[str] | None
) -> None:
    original = pictures(project, LEFT, LEFT)[0]
    other = original.with_name(other_name)
    other.write_bytes(original.read_bytes())
    ui_measure.write_record(project, other, 390, [], route, measured=LEFT, steps=steps)
    copy = original.with_name("copy.png")
    copy.write_bytes(other.read_bytes())
    record = read_item(tmp_path, project, [copy], NOT_CENTRED)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def test_the_nearest_capture_wins_when_both_carry_to_the_head(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT)
    newer = images[0].with_name("newer.png")
    newer.write_bytes(images[0].read_bytes())
    (project / "README.md").write_text("more notes\n")
    commit(project, "notes")
    ui_measure.write_record(project, newer, 390, [], "/leads", measured=RIGHT)
    (project / "README.md").write_text("last notes\n")
    commit(project, "last notes")
    assert read_item(tmp_path, project, images, NOT_CENTRED)["outcome"] == "findings"


def test_the_only_current_capture_can_also_be_the_base(
    tmp_path: Path, project: Path
) -> None:
    branch_off(project)
    images = make_images(project, 1)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=LEFT)
    (project / "README.md").write_text("more notes\n")
    commit(project, "notes")
    assert read_item(tmp_path, project, images, NOT_CENTRED)["outcome"] == "clean"


@pytest.mark.parametrize("older_name", ["aaa.png", "zzz.png"])
@pytest.mark.parametrize("matching_base", [True, False], ids=["equal", "different"])
@pytest.mark.parametrize("at_point", [True, False], ids=["at-point", "before-point"])
def test_the_nearest_base_capture_decides_whichever_file_sorts_first(
    tmp_path: Path, project: Path, older_name: str, matching_base: bool, at_point: bool
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "ignore captures")
    images = make_images(project, 1)
    older = images[0].with_name(older_name)
    base = images[0].with_name("before.png")
    for file in (older, base):
        file.write_bytes(images[0].read_bytes())
    ui_measure.write_record(
        project, older, 390, [], "/leads", measured=RIGHT if matching_base else LEFT
    )
    if at_point:
        branch_off(project)
    else:
        next_head(project)
    ui_measure.write_record(
        project, base, 390, [], "/leads", measured=LEFT if matching_base else RIGHT
    )
    if not at_point:
        branch_off(project)
    next_head(project)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=LEFT)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == ("clean" if matching_base else "findings")


def test_tied_base_captures_with_conflicting_facts_cannot_clear_an_item(
    tmp_path: Path, project: Path
) -> None:
    branch_off(project)
    images = make_images(project, 1)
    for name, facts in (("aaa.png", LEFT), ("zzz.png", RIGHT)):
        before = images[0].with_name(name)
        before.write_bytes(images[0].read_bytes())
        ui_measure.write_record(project, before, 390, [], "/leads", measured=facts)
    next_head(project)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=LEFT)
    assert read_item(tmp_path, project, images, NOT_CENTRED)["outcome"] == "findings"


def test_equal_bytes_on_another_route_clear_only_the_judgement_item(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT, base_route="/other")
    judgement = "image-1.png: the card is cramped [judgement]"
    record = read_item(tmp_path, project, images, f"{judgement}; {NOT_CENTRED}")
    assert not_counted(record) == [
        {
            "rule": "Alignment",
            "item": judgement,
            "reason": "picture not touched by this change",
        }
    ]
    assert record["outcome"] == "findings"
    rules = record["rules"]
    assert isinstance(rules, list)
    assert f"Alignment: Fail — {NOT_CENTRED} Fix: change it." in rules


@pytest.mark.parametrize(("route", "steps"), [("/other", None), ("/leads", ["click"])])
def test_equal_bytes_from_another_route_or_state_cannot_clear_a_measured_item(
    tmp_path: Path, project: Path, route: str, steps: list[str] | None
) -> None:
    images = pictures(project, LEFT, LEFT, base_route=route, base_steps=steps)
    assert read_item(tmp_path, project, images, NOT_CENTRED)["outcome"] == "findings"


@pytest.mark.parametrize("design", ["DESIGN.md", "UI-LIBRARY.md"])
def test_restoring_the_base_design_file_keeps_the_item_old(
    tmp_path: Path, project: Path, design: str
) -> None:
    images = pictures(project, LEFT, LEFT, design=design)
    (project / design).write_text("# Design\n\nCards are plain.\n")
    commit(project, "restore design")
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=LEFT)
    assert read_item(tmp_path, project, images, NOT_CENTRED)["outcome"] == "clean"


def test_the_full_closing_prompt_limits_only_judgement_items(
    tmp_path: Path, project: Path
) -> None:
    from test_look_ends import GONE, NEW, closing_read

    prompt = prompt_text(closing_read(tmp_path, project, answer(1, NEW, GONE))[1])
    assert "Report each item of a measured kind that these pictures show." in prompt
    assert "a later read may only keep or drop its points" not in prompt
    assert (
        "For [judgement] only, a later read may keep or drop earlier points." in prompt
    )


def test_a_closing_read_does_not_contradict_the_untouched_picture_rule() -> None:
    ends = look_ends.Ends(
        closing=frozenset({"image-1.png", "image-2.png"}),
        untouched=frozenset({"image-2.png"}),
    )
    note = ends.note()
    assert "an item of a measured kind still counts" not in note
    assert "Report each item of a measured kind that these pictures show." in note
    assert "item of a measured kind other than [colour] does not count" in note


WEIGHT = "image-1.png: Price [weight] bolder than Label"
LINE = "image-1.png: Price [line] higher than Label"


def named_facts(kind: str, label: int, footer: int) -> dict[str, object]:
    if kind == "weight":
        return values(
            texts=[
                text_fact("Price", 14, weight=700),
                text_fact("Label", 14, weight=label),
                text_fact("Footer", 12, weight=footer),
            ]
        )
    rows = [
        {"at": "Price", "base": 20, "top": 10, "bottom": 30},
        {"at": "Label", "base": label, "top": 30, "bottom": 50},
        {"at": "Footer", "base": footer, "top": 60, "bottom": 80},
    ]
    return values(lines=rows)


@pytest.mark.parametrize(
    ("kind", "item", "base", "head", "outcome"),
    [
        ("weight", WEIGHT, (400, 400), (500, 400), "findings"),
        ("weight", WEIGHT, (400, 400), (400, 500), "clean"),
        ("line", LINE, (40, 40), (60, 40), "findings"),
        ("line", LINE, (40, 40), (40, 60), "clean"),
    ],
    ids=["weight named", "weight unrelated", "line named", "line unrelated"],
)
def test_a_changed_element_counts_only_when_the_claim_names_it(
    tmp_path: Path,
    project: Path,
    kind: str,
    item: str,
    base: tuple[int, int],
    head: tuple[int, int],
    outcome: str,
) -> None:
    images = pictures(project, named_facts(kind, *base), named_facts(kind, *head))
    record = read_item(tmp_path, project, images, item)
    assert record["outcome"] == outcome


@pytest.mark.parametrize(
    ("item", "measured"),
    [
        (
            WEIGHT,
            values(texts=[text_fact("Price", weight=700), text_fact("Label", n=2)]),
        ),
        (LINE, values(lines=[{"at": "Price", "base": 20, "top": 10, "bottom": 30}])),
    ],
    ids=["repeated-label", "missing-row"],
)
def test_an_unresolved_comparison_in_both_captures_still_counts(
    tmp_path: Path, project: Path, item: str, measured: dict[str, object]
) -> None:
    images = pictures(project, measured, measured)
    record = read_item(tmp_path, project, images, item)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


@pytest.mark.parametrize(
    ("kind", "item", "rows"),
    [
        ("weight", WEIGHT, "texts"),
        ("line", LINE, "lines"),
    ],
)
def test_a_named_element_missing_from_the_head_still_counts(
    tmp_path: Path, project: Path, kind: str, item: str, rows: str
) -> None:
    base = named_facts(kind, 400, 400)
    facts = base[rows]
    assert isinstance(facts, list)
    images = pictures(project, base, {**base, rows: facts[:1]})
    assert read_item(tmp_path, project, images, item)["outcome"] == "findings"


@pytest.mark.parametrize(
    ("item", "base", "head"),
    [
        (
            "image-1.png: Button [radius] corners are too rounded",
            values(radii=[{"at": "Button", "px": 6}]),
            values(radii=[{"at": "Button", "px": 8}]),
        ),
        (
            "image-1.png: Button to Label [gap] too wide",
            values(gaps=[{"at": "Button", "to": "Label", "px": 6}]),
            values(gaps=[{"at": "Button", "to": "Label", "px": 8}]),
        ),
        (LINE, named_facts("line", 40, 80), named_facts("line", 50, 80)),
    ],
    ids=["radius", "gap", "line"],
)
def test_a_clean_read_is_not_reused_when_only_hidden_facts_change(
    tmp_path: Path,
    project: Path,
    item: str,
    base: dict[str, object],
    head: dict[str, object],
) -> None:
    assert look_facts.measured_text(base) == look_facts.measured_text(head)
    images = pictures(project, base, base)
    assert read_item(tmp_path, project, images, item)["outcome"] == "clean"
    next_head(project)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=head)
    assert read_item(tmp_path, project, images, item)["outcome"] == "findings"


@pytest.mark.parametrize("rerun", [False, True], ids=["changed-key", "saved-findings"])
def test_equal_bytes_with_distinct_keys_preserve_the_verdict_and_reread_changes(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str], rerun: bool
) -> None:
    branch_off(project)
    images = make_images(project, 2)
    images[1].write_bytes(images[0].read_bytes())
    next_head(project)
    first = named_facts("line", 40, 80)
    changed = named_facts("line", 50, 80)
    assert look_facts.measured_text(first) == look_facts.measured_text(changed)
    for image, facts in zip(images, [first, LEFT], strict=True):
        ui_measure.write_record(project, image, 390, [], "/leads", measured=facts)
    install_agent(tmp_path, "claude", 2, answer(2, LINE if rerun else ""))
    initial = run_look(project, "claude", images)
    assert initial["outcome"] == ("findings" if rerun else "clean")
    before = listed(initial, "images")
    assert before[0]["inputs"] != before[1]["inputs"]
    capsys.readouterr()
    if not rerun:
        (project / "README.md").write_text("another note\n")
        commit(project, "update notes")
        ui_measure.write_record(project, images[0], 390, [], "/leads", measured=changed)
        ui_measure.write_record(project, images[1], 390, [], "/leads", measured=LEFT)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    result = run_look(project, "claude", images)
    output = capsys.readouterr().out
    if rerun:
        assert "this head already has a findings verdict" in output
        assert result == initial
    else:
        assert "sent 2 of 2 pictures to the reviewer" in output
        after = listed(result, "images")
        assert after[0]["inputs"] != before[0]["inputs"]
        assert after[1]["inputs"] == before[1]["inputs"]


def test_a_later_head_with_changed_facts_is_read_again(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT)
    install_agent(tmp_path, "claude", 1, answer(1, NOT_CENTRED))
    assert run_look(project, "claude", images)["outcome"] == "clean"
    next_head(project)
    ui_measure.write_record(project, images[0], 390, [], "/leads", measured=RIGHT)
    install_agent(tmp_path, "claude", 1, answer(1, NOT_CENTRED))
    assert run_look(project, "claude", images)["outcome"] == "findings"


def test_a_later_unrelated_commit_keeps_the_item_old(
    tmp_path: Path, project: Path
) -> None:
    images = pictures(project, LEFT, LEFT, later=True)
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "clean"
    assert [entry["reason"] for entry in not_counted(record)] == [OLD]


@pytest.mark.parametrize("change", ["facts", "bytes", "viewport"])
def test_two_widths_follow_their_own_base_capture(
    tmp_path: Path, project: Path, change: str
) -> None:
    branch_off(project)
    images = make_images(project, 2)
    wide = RIGHT if change == "facts" else LEFT
    for image, base, width in zip(images, (LEFT, wide), (390, 768), strict=True):
        before = image.with_name(f"before-{image.name}")
        before.write_bytes(image.read_bytes())
        ui_measure.write_record(project, before, width, [], "/leads", measured=base)
    next_head(project)
    if change == "bytes":
        images[1].write_bytes(PNG + b"changed" * 4)
    widths = (390, 800 if change == "viewport" else 768)
    for image, width in zip(images, widths, strict=True):
        ui_measure.write_record(project, image, width, [], "/leads", measured=LEFT)
    both = f"{NOT_CENTRED}; {NOT_CENTRED.replace('image-1', 'image-2')}"
    install_agent(tmp_path, "claude", 2, answer(2, both))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "findings"
    items = [str(entry["item"]) for entry in not_counted(record)]
    assert len(items) == 1 and "image-1" in items[0]


@pytest.mark.parametrize("case", ["changed-width", "refused", "earlier-fail"])
def test_a_partial_read_keeps_the_old_item_of_the_held_width(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str], case: str
) -> None:
    earlier = case == "earlier-fail"
    images = (
        prior_size_fail(tmp_path, project) if earlier else pictures(project, LEFT, LEFT)
    )
    wide = images[0].with_name("wide.png")
    wide.write_bytes(PNG + b"wide")
    images.append(wide)
    ui_measure.write_record(project, wide, 768, [], "/leads", measured=LEFT)
    invalid = "image-2.png: Bad key [align] not centred"
    items = [] if earlier else [NOT_CENTRED]
    if case != "changed-width":
        items.append(invalid)
    install_agent(tmp_path, "claude", 2, answer(2, "; ".join(items)))
    first = run_look(project, "claude", images)
    if case == "changed-width":
        assert first["outcome"] == "clean"
        assert not_counted(first)[0]["item"] == NOT_CENTRED
        (project / "README.md").write_text("more notes\n")
        commit(project, "notes")
        wide.write_bytes(PNG + b"wider")
        ui_measure.write_record(project, wide, 768, [], "/leads", measured=LEFT)
    else:
        assert str(first["outcome"]).startswith("not done:")
        assert first["kept"] == ["image-1.png"]
    capsys.readouterr()
    fresh = (
        "image-1.png: card is cramped [judgement]" if case == "changed-width" else ""
    )
    install_agent(tmp_path, "claude", 1, answer(1, fresh))
    result = run_look(project, "claude", images)
    output = capsys.readouterr().out
    assert "sent 1 of 2 pictures to the reviewer; held back 1" in output
    assert result["outcome"] == "clean"
    assert listed(result, "images")[0]["carried_from"] == first["head"]
    item = "image-1.png: Hint [size] — code:" if earlier else NOT_CENTRED
    assert [entry["reason"] for entry in not_counted(result)].count(OLD) == 1
    assert f"- not counted: Alignment: {item}" in output
    if fresh:
        assert "- not counted: Alignment: image-2.png: card is cramped" in output


@pytest.mark.parametrize("second", ["skipped", "refused"])
def test_a_space_before_the_colon_keeps_the_old_item_of_the_first_width(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str], second: str
) -> None:
    images = pictures(project, LEFT, LEFT)
    wide = images[0].with_name("wide.png")
    wide.write_bytes(PNG + b"wide")
    images.append(wide)
    item = NOT_CENTRED.replace(":", " :")
    if second == "skipped":
        ui_measure.write_record(
            project, wide, 768, [{"rule": "text-size", "at": "Hint"}], "/leads"
        )
        install_agent(tmp_path, "claude", 1, answer(1, item))
    else:
        ui_measure.write_record(project, wide, 768, [], "/leads", measured=LEFT)
        invalid = "image-2.png: Bad key [align] not centred"
        install_agent(tmp_path, "claude", 2, answer(2, f"{item}; {invalid}"))
    first = run_look(project, "claude", images)
    if second == "skipped":
        assert first["outcome"] == "findings"
        assert listed(first, "images")[1]["skipped"] == "measure findings"
    else:
        assert str(first["outcome"]).startswith("not done:")
        assert first["kept"] == ["image-1.png"]
    assert [entry["reason"] for entry in not_counted(first)] == [OLD]
    capsys.readouterr()

    if second == "skipped":
        (project / "README.md").write_text("more notes\n")
        commit(project, "notes")
        wide.write_bytes(PNG + b"fixed")
        ui_measure.write_record(project, wide, 768, [], "/leads")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    result = run_look(project, "claude", images)
    assert result["outcome"] == "clean"
    assert listed(result, "images")[0]["carried_from"] == first["head"]
    line = f"- not counted: Alignment: {NOT_CENTRED} ({OLD})"
    assert line in capsys.readouterr().out


def test_fixing_a_skipped_first_width_keeps_the_old_item_of_the_second(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    branch_off(project)
    images = make_images(project, 2)
    narrow, wide = images
    before = wide.with_name("before-wide.png")
    before.write_bytes(wide.read_bytes())
    ui_measure.write_record(project, before, 768, [], "/leads", measured=LEFT)
    next_head(project)
    ui_measure.write_record(
        project, narrow, 390, [{"rule": "text-size", "at": "Hint"}], "/leads"
    )
    ui_measure.write_record(project, wide, 768, [], "/leads", measured=LEFT)
    install_agent(tmp_path, "claude", 1, answer(1, NOT_CENTRED))
    first = run_look(project, "claude", images)
    assert first["outcome"] == "findings"
    skipped, reviewed = listed(first, "images")
    assert skipped["skipped"] == "measure findings"
    assert reviewed["name"] == "image-1.png"
    capsys.readouterr()

    (project / "README.md").write_text("more notes\n")
    commit(project, "notes")
    narrow.write_bytes(PNG + b"fixed")
    ui_measure.write_record(project, narrow, 390, [], "/leads")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    result = run_look(project, "claude", images)
    output = capsys.readouterr().out
    assert result["outcome"] == "clean"
    assert "sent 1 of 2 pictures to the reviewer; held back 1" in output
    assert listed(result, "images")[1]["carried_from"] == first["head"]
    item = NOT_CENTRED.replace("image-1", "image-2")
    assert f"- not counted: Alignment: {item} ({OLD})" in output
    expected = [{"rule": "Alignment", "item": item, "reason": OLD}]
    assert not_counted(first) == not_counted(result) == expected


def test_an_earlier_fail_that_the_fresh_answer_repeats_is_listed_once(
    tmp_path: Path, project: Path
) -> None:
    images = prior_size_fail(tmp_path, project)
    install_agent(tmp_path, "claude", 1, answer(1, TOO_SMALL))
    record = run_look(project, "claude", images, extra=["--all"])
    assert record["outcome"] == "clean"
    assert [entry["reason"] for entry in not_counted(record)] == [OLD]


def test_a_refused_answer_keeps_the_frame_of_an_old_earlier_fail(
    project: Path,
) -> None:
    import look_repair

    ends = ends_for(project, SMALL, SMALL)
    earlier = [
        (
            "Alignment",
            "image-1.png: Hint [size] — code: text is 10.5 px, under the 11 px floor",
        )
    ]
    answer_text = answer(2, "image-2.png: Header line [align] not centred")
    refusal = "not done: `image-2.png: Header line [align]` names no key"
    frames: dict[str, dict[str, object] | None] = {
        "image-1.png": SMALL,
        "image-2.png": LEFT,
    }
    names = ["image-1.png", "image-2.png"]
    kept, moved = look_repair.kept_frames(
        refusal, answer_text, names, frames, ends, earlier
    )
    assert kept == ["image-1.png"]
    assert moved == [{"rule": "Alignment", "item": earlier[0][1], "reason": OLD}]
