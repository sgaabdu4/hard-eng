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


def two_answer_reviewer(tmp_path: Path, first: str, second: str) -> Path:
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
        reads=1,
        names=None,
    )
    pick = (
        f"calls = Path({str(log) + '.calls'!r})\n"
        "kind = 'fix' if 'was refused' in json.loads(Path({log!r}).read_text())['stdin'] else 'review'\n"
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
CITED = f'image-1.png: the card sits left [judgement] "## Overview" Fix: centre it'


def corrected_run(
    tmp_path: Path, project: Path, second: str
) -> tuple[dict[str, object], list[str]]:
    import hashlib
    import json

    import look
    from conftest import commit, git
    from test_look import make_images
    import ui_measure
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
