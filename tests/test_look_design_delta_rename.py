"""A renamed picture gets the read that its kept name gets after a design change: the rename links decide which earlier read a picture has, then the design-delta read asks them."""

from pathlib import Path

import pytest
from conftest import commit
from test_look import (
    PNG,
    good_answer,
    install_agent,
    look_project,
    prompt_text,
    run_look,
)
from test_look_design_delta import (
    CENTRED,
    DELTA_NOTE,
    DESIGN,
    FULL,
    add_line,
    delta_note_of,
    recaptured,
)

project = pytest.fixture(look_project)


def reworded_read(home: Path, project: Path, renamed: bool) -> str:
    """One read, one reworded design line, then the same picture under its kept name or a new file name; the prompt of the second read."""
    from test_look_rename import KEPT, NEW, capture, design, first_read, move

    image = first_read(home, project)
    design(project, KEPT, NEW)
    if renamed:
        image = move(image, project, "s-390.png")
    else:
        capture(image, project)
    log = install_agent(home, "claude", 1, good_answer(1))
    log.unlink(missing_ok=True)
    run_look(project, "codex", [image])
    return prompt_text(log).replace(str(home), "HOME")


def test_a_renamed_picture_gets_the_design_delta_read_of_its_kept_name(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prompts = []
    for renamed in (False, True):
        home = tmp_path / ("renamed" if renamed else "kept")
        home.mkdir()
        prompts.append(reworded_read(home, look_project(home, monkeypatch), renamed))
    kept, renamed = prompts
    assert DELTA_NOTE in kept
    assert renamed == kept


def carried_chain(
    home: Path, project: Path, last: str, first: str = "r-390.png"
) -> tuple[dict[str, object], list[str], str]:
    """`first` read clean, a removed design line holds it back as s-390.png, then an added line and the name `last`; the record, rule lines and prompt of that third run."""
    from test_look_rename import KEPT, NEW, capture, design, first_read, move, new_item

    image = first_read(home, project, name=first)
    design(project, KEPT)
    image = move(image, project, "s-390.png")
    held = run_look(project, "codex", [image])
    entries = held["images"]
    assert held["outcome"] == "clean" and isinstance(entries, list)
    assert "carried_from" in entries[0]
    design(project, KEPT, NEW)
    if last == image.name:
        capture(image, project)
    else:
        image = move(image, project, last)
    log = install_agent(home, "claude", 1, new_item(NEW.rstrip(".")))
    log.unlink(missing_ok=True)
    record = run_look(project, "codex", [image])
    rules = record["rules"]
    assert isinstance(rules, list)
    return (
        record,
        [str(rule) for rule in rules],
        prompt_text(log).replace(str(home), "HOME"),
    )


@pytest.mark.parametrize("first", ["r-390.png", "order summary-390.png"])
def test_a_rename_after_a_carried_rename_counts_a_quoted_new_item(
    tmp_path: Path, project: Path, first: str
) -> None:
    from test_look_rename import NEW

    record, rules, _ = carried_chain(tmp_path, project, "t-390.png", first)
    assert record["outcome"] == "findings"
    (line,) = [rule for rule in rules if rule.startswith("Design system:")]
    assert f'"{NEW.rstrip(".")}"' in line
    assert record.get("not_counted", []) == []


def test_a_rename_after_a_carried_rename_reads_as_its_kept_name(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ends = []
    for last in ("s-390.png", "t-390.png"):
        home = tmp_path / last.partition("-")[0]
        home.mkdir()
        record, rules, prompt = carried_chain(
            home, look_project(home, monkeypatch), last
        )
        fails = [rule for rule in rules if ": Fail" in rule]
        ends.append((record["outcome"], fails, record.get("not_counted"), prompt))
    kept, renamed = ends
    assert DELTA_NOTE in kept[3] and kept[1]
    assert renamed == kept


def test_a_second_rename_held_back_by_a_carry_gets_no_design_delta_read(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    from look_pictures import DELTA_NOTICE
    from test_look_rename import KEPT, NEW, OLD, capture, design, first_read, move

    image = first_read(tmp_path, project)
    design(project, KEPT, OLD, NEW)
    image = move(image, project, "s-390.png")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    (project / "next.txt").write_text("next\n")
    commit(project, "next")
    image = move(image, project, "t-390.png")
    entries = run_look(project, "codex", [image])["images"]
    assert isinstance(entries, list) and "carried_from" in entries[0]
    design(project, KEPT, OLD, NEW, "Rows keep their filler number.")
    capture(image, project)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    log.unlink(missing_ok=True)
    capsys.readouterr()
    assert run_look(project, "codex", [image])["outcome"] == "clean"
    prompt = prompt_text(log)
    assert OLD in prompt and DELTA_NOTE not in prompt
    assert DELTA_NOTICE.format(count=1) not in capsys.readouterr().out


def test_a_renamed_an_untouched_and_a_new_picture_each_get_their_read(
    tmp_path: Path, project: Path
) -> None:
    from test_look_old_measured import LEFT, pictures
    from test_look_rename import capture, move

    (project / "DESIGN.md").write_text(DESIGN)
    untouched = pictures(project, LEFT, LEFT)[0]
    linked = untouched.with_name("r-390.png")
    linked.write_bytes(PNG + b"linked")
    capture(linked, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    assert run_look(project, "claude", [untouched, linked])["outcome"] == "clean"
    add_line(project, line=CENTRED)
    recaptured(project, untouched)
    linked = move(linked, project, "s-390.png")
    fresh = untouched.with_name("n-390.png")
    fresh.write_bytes(PNG + b"fresh")
    capture(fresh, project, "/new")
    log = install_agent(tmp_path, "claude", 3, good_answer(3))
    log.unlink(missing_ok=True)
    assert run_look(project, "claude", [untouched, linked, fresh])["outcome"] == "clean"
    prompt = prompt_text(log)
    assert FULL in prompt
    for frame in ("image-1.png", "image-2.png"):
        assert f"DESIGN.md: {CENTRED}" in delta_note_of(prompt, frame)
    assert delta_note_of(prompt, "image-3.png") == ""
    assert "image-3.png" not in prompt.partition("already had their open read")[2][:80]
