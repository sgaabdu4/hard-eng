"""A look run says how many pictures it sent and held back, and a not done run keeps the reads of the pictures that no problem names."""

from pathlib import Path

import pytest
from test_look import look_project
from test_look_full_read import one_image_changed

project = pytest.fixture(look_project)


def test_a_look_run_prints_how_many_pictures_it_held_back_and_sent(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    one_image_changed(tmp_path, project)
    lines = capsys.readouterr().out.splitlines()
    assert "Hard Eng: look: sent 2 of 2 pictures to the reviewer; held back 0" in lines
    assert "Hard Eng: look: sent 1 of 2 pictures to the reviewer; held back 1" in lines


def test_the_summary_line_accounts_for_every_picture(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import re

    import ui_measure
    from conftest import commit
    from test_look import (
        good_answer,
        install_agent,
        make_images,
        next_head,
        run_look,
    )

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    read, refused, new = make_images(project, 3)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", [read])
    next_head(project)
    copy = read.with_name("copy.png")
    copy.write_bytes(read.read_bytes())
    found: list[dict[str, object]] = [{"rule": "text-size", "at": "DD-48230"}]
    ui_measure.write_record(project, refused, 390, found, "/home")
    capsys.readouterr()
    run_look(project, "claude", [read, copy, refused, new])
    lines = capsys.readouterr().out.splitlines()
    (line,) = [line for line in lines if "pictures to the reviewer" in line]
    assert line == (
        "Hard Eng: look: sent 1 of 4 pictures to the reviewer; held back 2; "
        "1 not sent because of measured findings"
    )
    sent, total, *others = map(int, re.findall(r"\d+", line))
    assert sent + sum(others) == total


def two_answer_reviewer(
    tmp_path: Path, first: str, second: str, reads: int = 1
) -> Path:
    """A fake claude whose first call gets `first` and each later call `second`; it logs the kind and the files of each call."""
    import re
    import stat

    from test_look import CLAUDE_SCRIPT, FIXTURES

    log = tmp_path / "claude.log"
    for name, text in (("first", first), ("second", second)):
        (tmp_path / f"claude.{name}").write_text(text)
    script = CLAUDE_SCRIPT.format(
        log=str(log),
        template=str(FIXTURES / "claude-stream.jsonl"),
        answer=str(tmp_path / "claude.first"),
        reads=reads,
        names=None,
    )
    pick = (
        f"calls = Path({str(log) + '.calls'!r})\n"
        "kind = 'fix' if 'was refused' in stdin else 'review'\n"
        "calls.open('a').write(kind + ' ' + ','.join(sorted(p.name for p in here.iterdir())) + '\\n')\n"
        f"answer = Path({str(tmp_path / 'claude.second')!r} if kind == 'fix' else {str(tmp_path / 'claude.first')!r}).read_text()\n"
    ).replace("{log!r}", repr(str(log)))
    script = re.sub(
        r"answer = Path\(.*\)\.read_text\(\)\n", lambda _: pick, script, count=1
    )
    path = tmp_path / "bin/claude"
    path.write_text(script)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)
    return log


UNCITED = "image-1.png: the card sits left [judgement] Fix: centre it"
CITED = 'image-1.png: the card sits left [judgement] "## Overview" Fix: centre it'


def corrected_run(
    tmp_path: Path, project: Path, second: str
) -> tuple[dict[str, object], list[str]]:
    import hashlib
    import json

    import look
    import ui_measure
    from conftest import commit, git
    from test_look import make_images
    from test_look_facts import DESIGN, answer_with, values

    (project / "DESIGN.md").write_text(DESIGN)
    commit(project, "design")
    images = make_images(project, 1)
    ui_measure.write_record(project, images[0], 1280, [], "/kpi", measured=values())
    log = two_answer_reviewer(tmp_path, answer_with(UNCITED), second)
    look.look_command(project, ["--host", "codex", *map(str, images)])
    head = git(project, "rev-parse", "HEAD").strip()
    digest = hashlib.sha256(images[0].read_bytes()).hexdigest()
    record = json.loads(look.record_path(project, head, [digest]).read_text())
    calls = Path(f"{log}.calls").read_text().splitlines()
    return record, calls


def test_a_form_refusal_gets_one_corrected_answer_with_no_pictures(
    tmp_path: Path, project: Path
) -> None:
    from test_look_facts import answer_with

    record, calls = corrected_run(tmp_path, project, answer_with(CITED))
    assert record["outcome"] == "findings"
    assert [call.partition(" ")[0] for call in calls] == ["review", "fix"]
    assert calls[1].partition(" ")[2] == ""


def test_a_corrected_answer_that_is_refused_again_ends_the_run_not_done_after_one_correction(
    tmp_path: Path, project: Path
) -> None:
    from test_look_facts import answer_with

    record, calls = corrected_run(tmp_path, project, answer_with(UNCITED))
    assert str(record["outcome"]).startswith("not done")
    assert [call.partition(" ")[0] for call in calls] == ["review", "fix"]


def three_image_answer(fail: str, skip: str = "", note: str = "looked at it") -> str:
    """An answer on three images whose Design system line is `fail` (a Fail item that names image-1) and whose other rules pass with `note`; `skip` names a rule line to leave out."""
    from test_look import judged_rule_names

    rules = [
        f"- Design system: Fail — {fail}"
        if name == "Design system"
        else f"- {name}: Pass — {note}"
        for name in judged_rule_names()
        if name != skip
    ]
    pictures = [f"Image image-{number}.png: a card" for number in (1, 2, 3)]
    return "\n".join([*rules, *pictures, "VERDICT: findings"])


def measured_images(
    project: Path, measured: dict[str, object] | None = None
) -> list[Path]:
    """Three committed images, each with a measured record (`measured`, or no measured element), in a project that has a design file."""
    import ui_measure
    from conftest import commit
    from test_look import make_images
    from test_look_facts import DESIGN, values

    (project / "DESIGN.md").write_text(DESIGN)
    commit(project, "design")
    images = make_images(project, 3)
    for image in images:
        ui_measure.write_record(
            project, image, 1280, [], "/kpi", measured=measured or values()
        )
    return images


def two_runs(
    tmp_path: Path,
    project: Path,
    first: str,
    measured: dict[str, object] | None = None,
) -> tuple[list[str], list[Path]]:
    """A look run whose answer is refused, then a second run at the same head with a reviewer that opens whatever it is given; returns the images that the second run sent and the images."""
    import json

    import look
    from test_look import good_answer

    images = measured_images(project, measured)
    log = two_answer_reviewer(tmp_path, first, first, 3)
    look.look_command(project, ["--host", "codex", *map(str, images)])
    log.unlink()
    for name in ("first", "second"):
        (tmp_path / f"claude.{name}").write_text(good_answer(3))
    look.look_command(project, ["--host", "codex", *map(str, images)])
    return json.loads(log.read_text())["files"], images


def test_a_not_done_run_keeps_the_pictures_that_no_problem_names(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    sent, _ = two_runs(tmp_path, project, three_image_answer(UNCITED))
    assert sent == ["image-1.png"]
    assert (
        "Hard Eng: look: sent 1 of 3 pictures to the reviewer; held back 2"
        in capsys.readouterr().out.splitlines()
    )


@pytest.mark.parametrize("rerun", [False, True], ids=["no-rerun", "rerun"])
@pytest.mark.parametrize(
    ("not_done", "renamed"),
    [(True, False), (True, True), (False, True)],
    ids=["not-done", "not-done-renamed", "disproved-renamed"],
)
def test_a_rerun_that_holds_a_picture_changes_no_later_verdict(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    not_done: bool,
    renamed: bool,
    rerun: bool,
) -> None:
    """Invariant R of the plan of batch 45: develop at `aa1445486` counts the later Fail in each of these histories."""
    from conftest import commit
    from test_look import PNG, good_answer, install_agent, run_look
    from test_look_dispute import FIRST, two_images, two_images_one_disproved
    from test_look_findings_cover import answer

    (project / ".gitignore").write_text(".hard-eng/\n")
    if not_done:
        images = two_images(project, monkeypatch)
        refused = "image-1.png: Bad key [align] not centred"
        install_agent(tmp_path, "claude", 2, answer(2, refused))
        assert run_look(project, "codex", images)["kept"] == ["image-2.png"]
    else:
        images = two_images_one_disproved(tmp_path, project, monkeypatch, FIRST)
    if renamed:
        images[1] = images[1].rename(images[1].with_name("moved.png"))
    if rerun:
        install_agent(tmp_path, "claude", 1, good_answer(1))
        assert run_look(project, "codex", images)["outcome"] == "clean"
    images[1].write_bytes(PNG + b"drawn again")
    (project / "README.md").write_text("another note\n")
    commit(project, "notes")
    sent = 1 if rerun else 2
    fail = f"image-{sent}.png: the footer card is cramped [judgement]"
    install_agent(tmp_path, "claude", sent, answer(sent, fail))
    later = run_look(project, "codex", images)
    assert (later["outcome"], later.get("not_counted")) == ("findings", None)


def test_a_rerun_after_a_not_done_run_reads_a_picture_carried_from_an_older_head(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    from conftest import commit
    from test_look import good_answer, install_agent, listed, make_images, run_look
    from test_look_findings_cover import answer

    (project / ".gitignore").write_text(".hard-eng/\n")
    older = commit(project, "inputs")
    images = make_images(project, 3)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images[:1])
    (project / "README.md").write_text("another note\n")
    head = commit(project, "notes")
    refused = "image-2.png: Bad key [align] not centred"
    install_agent(tmp_path, "claude", 2, answer(2, refused))
    assert run_look(project, "claude", images)["kept"] == ["image-1.png"]
    install_agent(tmp_path, "claude", 2, good_answer(2))
    capsys.readouterr()
    record = run_look(project, "claude", images)
    line = "sent 2 of 3 pictures to the reviewer; held back 1"
    assert line in capsys.readouterr().out
    read = [entry["passes"] for entry in listed(record, "images")]
    assert read == [[older, head], [head], [head]]


def test_a_word_fail_inside_a_pass_line_does_not_name_a_picture(
    tmp_path: Path, project: Path
) -> None:
    refused = three_image_answer(UNCITED, note="image-2.png has no Fail in it")
    sent, _ = two_runs(tmp_path, project, refused)
    assert sent == ["image-1.png"]


def test_an_item_that_code_decides_before_the_keep_does_not_name_its_picture(
    tmp_path: Path, project: Path
) -> None:
    from test_look_facts import text_fact, values

    fail = (
        "image-1.png: the card sits left [judgement]; "
        "image-2.png: Hint [size] Fix: make it bigger"
    )
    measured = values(texts=[text_fact("Hint")])
    sent, _ = two_runs(tmp_path, project, three_image_answer(fail), measured)
    assert sent == ["image-1.png"]


def test_a_not_done_run_with_a_problem_for_the_whole_run_keeps_no_picture(
    tmp_path: Path, project: Path
) -> None:
    sent, _ = two_runs(tmp_path, project, three_image_answer(UNCITED, skip="Hierarchy"))
    assert sent == ["image-1.png", "image-2.png", "image-3.png"]


def test_a_not_done_run_after_a_clean_read_all_does_not_stop_the_next_run_at_a_verdict(
    tmp_path: Path, project: Path
) -> None:
    import json

    import look
    from conftest import commit
    from test_look import good_answer

    (project / ".gitignore").write_text(".hard-eng/\n")
    images = measured_images(project)
    log = two_answer_reviewer(tmp_path, good_answer(3), good_answer(3), 3)
    argv = ["--host", "codex", *map(str, images)]
    assert look.look_command(project, argv) == 0
    (project / "tests").mkdir()
    (project / "tests/test_app.py").write_text("def test_n() -> None: ...\n")
    commit(project, "a test")
    refused = three_image_answer(UNCITED)
    for name in ("first", "second"):
        (tmp_path / f"claude.{name}").write_text(refused)
    assert look.look_command(project, ["--all", *argv]) == 1
    log.unlink()
    for name in ("first", "second"):
        (tmp_path / f"claude.{name}").write_text(good_answer(3))
    look.look_command(project, argv)
    assert log.exists()
    assert json.loads(log.read_text())["files"] == ["image-1.png"]
