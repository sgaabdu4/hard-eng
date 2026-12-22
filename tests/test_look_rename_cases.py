import json
from pathlib import Path
from typing import cast

import pytest
from conftest import commit, git, init
from look import record_path
from look_answer import fail_parts
from look_passes import combined
from test_look import (
    PNG,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    prompt_text,
    run_look,
)
from test_look_dispute import (
    DISPROVED,
    FIRST,
    dispute,
    failing_answer,
    full_answer,
    two_images,
)
from test_look_findings_cover import answer, sent_files, sha
from test_look_full_read import head_of, write_policy
from test_look_rename import (
    CRAMPED,
    KEPT,
    NEW,
    OLD,
    STILL,
    capture,
    closed_read,
    design,
    equal_pair,
    first_read,
    move,
    new_item,
    rechecks,
    rename_keeping_record,
)

project = pytest.fixture(look_project)

CARD = "the card is cramped"


def counted(record: dict[str, object]) -> list[str]:
    """The Fail lines of the record."""
    return [line for line in cast(list[str], record["rules"]) if ": Fail" in line]


def save_fail(project: Path, image: Path, record: dict[str, object]) -> None:
    assert record["outcome"] == "clean"
    record.update(
        outcome="findings", rules=[f"Alignment: Fail — {CRAMPED} Fix: change it."]
    )
    record_path(project, head_of(project), [sha(image)]).write_text(json.dumps(record))


def changed_after_rename(
    tmp_path: Path, project: Path, image: Path, renamed: bool, *, failing: bool
) -> Path:
    design(project, KEPT, OLD, "Cards use borders.")
    if renamed:
        image = rename_keeping_record(image, project, "s-390.png")
    else:
        capture(image, project)
    reply = answer(1, CRAMPED, STILL) if failing else answer(1)
    install_agent(tmp_path, "claude", 1, reply)
    record = run_look(project, "codex", [image])
    assert record["outcome"] == ("findings" if failing else "clean")
    design(project, KEPT, NEW, "Cards use borders.")
    image.write_bytes(image.read_bytes() + b"v3")
    capture(image, project)
    return image


@pytest.mark.parametrize("renamed", [False, True], ids=["kept", "renamed"])
def test_lost_recheck(tmp_path: Path, project: Path, renamed: bool) -> None:
    image = first_read(tmp_path, project)
    design(project, KEPT, NEW)
    image.write_bytes(image.read_bytes() + b"v2")
    capture(image, project)
    install_agent(tmp_path, "claude", 1, answer(1))
    save_fail(project, image, run_look(project, "codex", [image]))
    image = changed_after_rename(tmp_path, project, image, renamed, failing=True)
    log = install_agent(tmp_path, "claude", 1, answer(1))
    record = run_look(project, "codex", [image])
    assert record["outcome"] == "not done: the reviewer skipped Recheck R1"
    assert len(rechecks(log)) == 1 and CRAMPED in rechecks(log)[0]


@pytest.mark.parametrize("renamed", [False, True], ids=["kept", "renamed"])
def test_fix_rename_change(tmp_path: Path, project: Path, renamed: bool) -> None:
    image = closed_read(tmp_path, project)
    image = changed_after_rename(tmp_path, project, image, renamed, failing=False)
    log = install_agent(tmp_path, "claude", 1, answer(1, CRAMPED))
    record = run_look(project, "codex", [image])
    assert (record["outcome"], rechecks(log)) == ("clean", [])
    assert listed(record, "not_counted")[0]["reason"] == "new in a closing read"


def carry_chain_repo(tmp_path: Path) -> tuple[Path, str, str, str, Path]:
    """A repository with a web head, a native head and a later head, and its folder of look records."""
    repo = tmp_path / "carry-chain"
    init(repo)
    (repo / "app/web/icons").mkdir(parents=True)
    (repo / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": "app", "language": "dart", "checks": []}]})
    )
    (repo / "app/web/icons/brand.svg").write_text("<svg></svg>\n")
    commit(repo, "web head")
    old_web = git(repo, "rev-parse", "HEAD").strip()

    (repo / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [{"path": ".", "language": "dart", "checks": []}]})
    )
    commit(repo, "middle native head")
    middle = git(repo, "rev-parse", "HEAD").strip()

    (repo / "notes.txt").write_text("docs\n")
    commit(repo, "latest native head")
    head = git(repo, "rev-parse", "HEAD").strip()
    look_dir = repo / ".git/hard-eng/look"
    look_dir.mkdir(parents=True)
    return repo, old_web, middle, head, look_dir


def held_first(
    record: dict[str, object],
) -> dict[int, tuple[dict[str, object], dict[str, object]]]:
    """The first picture of a run, held back by the first entry of this record."""
    return {0: (record, listed(record, "images")[0])}


def test_a_carried_rename_link_only_belongs_to_its_original_file() -> None:
    entry: dict[str, object] = {"file": "s.png", "was": "r.png", "sha256": "X"}
    base: dict[str, object] = {"head": "before", "images": [entry]}
    held = {0: (base, entry), 1: (base, entry)}
    record = combined([Path("t.png"), Path("s.png")], held, base, None)
    moved, kept = listed(record, "images")
    assert moved["file"] == "t.png" and moved["carried_from"] == "before"
    assert "was" not in moved
    assert kept["was"] == entry["was"] == "r.png"


def renamed_read(
    tmp_path: Path, project: Path, *, extra: bool = False, keep_record: bool = False
) -> Path:
    (project / ".gitignore").write_text(".hard-eng/\n")
    design(project, KEPT, OLD)
    images = make_images(project, 2 if extra else 1)
    original = [move(images[0], project, "r.png")]
    if extra:
        original.append(move(images[1], project, "q.png"))
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    assert run_look(project, "codex", original)["outcome"] == "clean"
    design(project, KEPT, OLD, "Cards use borders.")
    rename = rename_keeping_record if keep_record else move
    image = rename(original[0], project, "s.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    save_fail(project, image, run_look(project, "codex", [image]))
    design(project, KEPT, NEW)
    return image


def test_a_closed_fail_stays_closed_when_the_middle_name_returns(
    tmp_path: Path, project: Path
) -> None:
    image = renamed_read(tmp_path, project, keep_record=True)
    image.write_bytes(image.read_bytes() + b"changed")
    capture(image, project)
    gone = "Recheck R1: gone. image-1.png: the card has room"
    log = install_agent(tmp_path, "claude", 1, answer(1, recheck=gone))
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    assert len(rechecks(log)) == 1

    design(project, KEPT, NEW, "Cards use borders.")
    moved = rename_keeping_record(image, project, "t.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [moved])["outcome"] == "clean"

    design(project, KEPT, NEW, "Cards use two borders.")
    image.write_bytes(PNG + b"other")
    capture(image, project)
    capture(moved, project)
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "codex", [image, moved])
    assert (record["outcome"], rechecks(log)) == ("clean", [])


def test_a_clean_answer_must_recheck_the_changed_file_after_a_rename(
    tmp_path: Path, project: Path
) -> None:
    image = renamed_read(tmp_path, project)
    image.write_bytes(PNG + b"changed")
    capture(image, project)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "codex", [image])
    assert record["outcome"] == "not done: the reviewer skipped Recheck R1"


@pytest.mark.parametrize(
    ("files", "recheck", "reported", "counts"),
    [
        (["s:Y"], 1, "image-1.png: the Email label is off", False),
        (["s:X", "u:X"], 1, "image-1.png: the Email label is off", False),
        (["s:Y", "t:X"], 1, "image-2.png: the Email label is off", True),
        (["r:Z", "s:X"], 2, f"image-1.png: {CARD}", False),
        (["s:W"], 1, f"image-1.png: {CARD}", True),
    ],
    ids=[
        "changed",
        "copy",
        "copy of old bytes",
        "old name returns",
        "name beats bytes",
    ],
)
def test_after_a_rename_the_real_name_keeps_its_recheck(
    tmp_path: Path,
    project: Path,
    files: list[str],
    recheck: int,
    reported: str,
    counts: bool,
) -> None:
    image = renamed_read(tmp_path, project, extra=files == ["s:W"])
    data = {"X": image.read_bytes(), "Y": PNG + b"changed", "Z": PNG + b"other"}
    if files == ["s:W"]:
        data["W"] = image.with_name("q.png").read_bytes()
    images = []
    for spec in files:
        name, digest = spec.split(":")
        current = image.with_name(f"{name}.png")
        current.write_bytes(data[digest])
        capture(current, project)
        images.append(current)
    frame = f"image-{recheck}.png"
    reply = answer(
        len(files),
        reported,
        f"Recheck R1: still shown. {reported}"
        if files == ["s:W"]
        else f"Recheck R1: gone. {frame}: the card has room",
    )
    log = install_agent(tmp_path, "claude", len(files), reply)
    record = run_look(project, "codex", images)
    assert rechecks(log) == [
        f"R1: Alignment: Fail — {frame}: {CARD} Fix: change it. (frames: {frame})"
    ]
    assert record["outcome"] == ("findings" if counts else "clean")
    assert counted(record) == (
        [f"Alignment: Fail — {reported} Fix: change it."] if counts else []
    )
    assert all("was" not in item for item in listed(record, "images"))


@pytest.mark.parametrize("name", ["s.png", "r.png"])
def test_changed_family_bytes_or_an_old_name_read_again_prevent_a_later_alias(
    tmp_path: Path, project: Path, name: str
) -> None:
    image = renamed_read(tmp_path, project)
    later = image.with_name("t.png")
    later.write_bytes(image.read_bytes())
    current = image.with_name(name)
    current.write_bytes(PNG + b"changed" if name == "s.png" else image.read_bytes())
    capture(current, project)
    reply = answer(1, recheck="Recheck R1: gone. image-1.png: the card has room")
    install_agent(tmp_path, "claude", 1, reply if name == "s.png" else good_answer(1))
    assert run_look(project, "codex", [current])["outcome"] == "clean"
    design(project, KEPT, NEW, "Cards use borders.")
    capture(later, project)
    log = install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [later])
    assert record["outcome"] == "findings"
    assert "the Email label" in "\n".join(counted(record))
    assert rechecks(log) == []
    assert "was" not in listed(record, "images")[0]


def twins(tmp_path: Path, project: Path, reply: str) -> tuple[Path, Path]:
    """Two pictures with equal bytes on one route, read together."""
    first, second = equal_pair(project)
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


@pytest.mark.parametrize("routed", [False, True], ids=["neither", "only new"])
def test_an_earlier_read_without_a_route_stays_open(
    tmp_path: Path, project: Path, routed: bool
) -> None:
    image = first_read(tmp_path, project, recorded=False)
    design(project, KEPT, NEW)
    renamed = image.rename(image.with_name("s-390.png"))
    if routed:
        capture(renamed, project)
    install_agent(tmp_path, "claude", 1, new_item())
    record = run_look(project, "codex", [renamed])
    assert record["outcome"] == "findings"
    assert "the Email label" in "\n".join(counted(record))


def test_equal_bytes_that_the_captures_hold_on_two_routes_give_no_closing_read(
    tmp_path: Path, project: Path
) -> None:
    first, second = equal_pair(project)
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
def test_a_name_with_two_versions_closes_only_its_own_read(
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
    assert record["outcome"] == ("findings" if renamed else "clean")
    assert bool(counted(record)) == renamed
    assert "was" not in listed(record, "images")[0]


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
    assert {item["reason"] for item in dropped} == {
        "new in a design-delta read and quotes no added or changed design line"
    }


@pytest.mark.parametrize("rerun", [False, True], ids=["no-rerun", "rerun"])
def test_a_rerun_after_a_rename_at_the_same_head_changes_no_later_verdict(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch, rerun: bool
) -> None:
    """Invariant R of the plan of batch 45: the picture keeps its bytes, so the read before the rename still counts as its first read."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    images = two_images(project, monkeypatch)
    for image, route in zip(images, ("/one", "/two"), strict=True):
        capture(image, project, route)
    install_agent(tmp_path, "claude", 2, failing_answer({"Design system": FIRST}))
    run_look(project, "codex", images)
    install_agent(tmp_path, "claude", 1, DISPROVED)
    assert dispute(project, images, FIRST, ["src/form.ts:2-2"]) == 0
    old = images[1].name
    images[1] = move(images[1], project, "moved.png", "/two")
    if rerun:
        install_agent(tmp_path, "claude", 1, good_answer(1))
        run_look(project, "codex", images)
    saved = record_path(project, head_of(project), [sha(image) for image in images])
    held = listed(json.loads(saved.read_text()), "images")[1]
    (project / "README.md").write_text("another note\n")
    commit(project, "notes")
    capture(images[0], project, "/one")
    capture(images[1], project, "/two")
    fail = "image-2.png: the footer card is cramped [judgement]"
    install_agent(tmp_path, "claude", 2, answer(2, fail))
    later = run_look(project, "codex", images, ["--all"])
    uncounted = cast(list[dict[str, str]], later.get("not_counted", []))
    moved = [entry["reason"] for entry in uncounted]
    assert (later["outcome"], moved) == ("clean", ["new in a closing read"])
    assert (held["file"], "carried_from" in held) == (old, False)
