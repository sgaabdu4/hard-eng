"""A dispute goes to a reviewer other than the one that wrote the Fail, when another can run."""

from pathlib import Path
from typing import cast

import pytest
from test_look import install_agent, listed, look_project
from test_look_dispute import STANDS, WARNING, dispute, found, stored

project = pytest.fixture(look_project)


def test_a_dispute_goes_to_a_reviewer_other_than_the_one_that_wrote_the_fail(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    images = found(tmp_path, project, monkeypatch, [WARNING])
    assert stored(project, images)["reviewer"] == "claude"
    (tmp_path / "claude.log").unlink()
    codex_log = install_agent(tmp_path, "codex", 1, STANDS)
    install_agent(tmp_path, "claude", 1, STANDS)
    assert dispute(project, images, WARNING, ["src/form.ts:1-3"]) == 1
    assert codex_log.exists()
    assert not (tmp_path / "claude.log").exists()
    [held] = listed(stored(project, images), "disputes")
    assert cast(str, held["reviewer"]) == "codex"


def test_no_clutter_fail_says_ask_the_owner() -> None:
    from look_dispute import findings_lines

    record: dict[str, object] = {
        "rules": [
            (
                "No clutter: Fail — image-1.png: footer links [judgement] repeat the menu; "
                "Fix: remove the footer links (kept: 5, removed: 1)"
            )
        ]
    }
    lines = findings_lines(record)
    assert "  image-1.png: footer links [judgement] repeat the menu" in lines
    assert lines[-1] == (
        "Hard Eng: look: if a No clutter item is part of the shared frame or a "
        "choice that the plan records, ask the owner; do not remove it."
    )


def test_other_fail_has_no_owner_line() -> None:
    from look_dispute import findings_lines

    record: dict[str, object] = {
        "rules": [
            (
                "Hierarchy: Fail — image-1.png: two filled buttons [judgement] compete; "
                "Fix: make one outlined"
            )
        ]
    }
    assert not any("ask the owner" in line for line in findings_lines(record))


def test_a_measured_no_clutter_fail_alone_says_ask_the_owner() -> None:
    from look_dispute import ASK_OWNER, findings_lines

    record: dict[str, object] = {
        "rules": [
            (
                "No clutter: Fail — measured: image-1.png has findings (extra-text); "
                "fix the screen and capture it again"
            )
        ]
    }
    assert ASK_OWNER in findings_lines(record)


def test_the_owner_line_prints_after_a_dispute_and_on_a_rerun(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    import look
    from look_dispute import ASK_OWNER, settled

    record: dict[str, object] = {
        "outcome": "findings",
        "rules": [
            (
                "No clutter: Fail — image-1.png: footer links [judgement] repeat the menu; "
                "Fix: remove the footer links (kept: 5, removed: 1)"
            )
        ],
        "not_counted": [
            {
                "rule": "Alignment",
                "item": "image-1.png: Save [far] far from its text",
                "reason": "answered by owner decision features/leads/PLAN.md:9",
            }
        ],
    }
    said = "Look dispute at abc: answered by owner decision features/leads/PLAN.md:9"
    assert settled(repository, "abc", repository / "record.json", record, said) == 1
    assert ASK_OWNER in capsys.readouterr().out
    look.record_path(repository, "abc", ["d"]).parent.mkdir(parents=True)
    assert look.rerun_refusal(repository, "abc", ["d"], record) == 1
    assert ASK_OWNER in capsys.readouterr().out
