"""A reviewer that runs but opens no picture gives no verdict, so the same look run moves on to the next reviewer, and the next run starts with another one."""

import json
from pathlib import Path

import pytest
from test_look import good_answer, install_agent, look_project, make_images, run_look

project = pytest.fixture(look_project)


def delay_of(project: Path, reviewer: str) -> dict[str, object] | None:
    from challenge import common_dir, delay_path

    path = delay_path(common_dir(project))
    saved = json.loads(path.read_text()) if path.is_file() else {}
    return saved.get(reviewer)


def test_a_reviewer_that_opened_no_pictures_is_replaced_in_the_same_run_once(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agent(tmp_path, "codex", 0, good_answer(1))
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "clean"
    assert record["reviewer"] == "claude"
    assert record["skipped"] == ["not done: codex opened no pictures"]
    assert log.exists()
    delay = delay_of(project, "codex")
    assert delay is not None and delay["kind"] == "no pictures"


def test_a_look_run_where_no_reviewer_opens_the_pictures_reports_no_verdict(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agent(tmp_path, "codex", 0, good_answer(1))
    install_agent(tmp_path, "claude", 0, good_answer(1))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "not done: no verdict: no reviewer opened the pictures"


def test_the_next_run_starts_with_the_other_reviewer_when_two_others_can_run(
    tmp_path: Path, project: Path
) -> None:
    from test_look_agy import install_agy

    images = make_images(project, 1)
    claude_log = install_agent(tmp_path, "claude", 0, good_answer(1))
    agy_log = install_agy(tmp_path, 1, good_answer(1))
    first = run_look(project, "codex", images)
    assert first["skipped"] == ["not done: claude opened no pictures"]
    assert first["reviewer"] == "agy"
    claude_log.unlink()
    agy_log.unlink()
    second = run_look(project, "codex", images, ["--all"])
    assert second["reviewer"] == "agy"
    assert "skipped" not in second
    assert not claude_log.exists()


def test_a_dispute_moves_past_a_reviewer_that_opened_no_pictures(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_look import listed
    from test_look_dispute import STANDS, WARNING, dispute, found, stored

    images = found(tmp_path, project, monkeypatch, [WARNING])
    (tmp_path / "claude.log").unlink()
    codex_log = install_agent(tmp_path, "codex", 0, STANDS)
    install_agent(tmp_path, "claude", 1, STANDS)
    assert dispute(project, images, WARNING, ["src/form.ts:1-3"]) == 1
    assert codex_log.exists()
    [held] = listed(stored(project, images), "disputes")
    assert held["reviewer"] == "claude"


def test_a_critique_moves_past_a_reviewer_that_opened_no_pictures(
    tmp_path: Path, project: Path
) -> None:
    import look
    from test_look_critique import GOOD_CRITIQUE

    images = make_images(project, 1)
    codex_log = install_agent(tmp_path, "codex", 0, GOOD_CRITIQUE)
    install_agent(tmp_path, "claude", 0, GOOD_CRITIQUE, read_names=["image-1.png"])
    code = look.look_command(
        project, ["--host", "claude", "--critique", str(images[0])]
    )
    assert code == 0
    assert codex_log.exists()


def first_run_delays_codex(
    tmp_path: Path, project: Path
) -> tuple[list[Path], Path, Path]:
    """Codex is the one other agent and opens no picture, so the first run delays it; returns the images and the logs of codex and of the fresh claude session."""
    images = make_images(project, 1)
    codex_log = install_agent(tmp_path, "codex", 0, good_answer(1))
    claude_log = install_agent(tmp_path, "claude", 1, good_answer(1))
    first = run_look(project, "claude", images)
    assert first["skipped"] == ["not done: codex opened no pictures"]
    codex_log.unlink()
    claude_log.unlink()
    return images, codex_log, claude_log


def test_a_delayed_one_other_agent_runs_after_the_fresh_session_of_the_next_run(
    tmp_path: Path, project: Path
) -> None:
    images, codex_log, claude_log = first_run_delays_codex(tmp_path, project)
    second = run_look(project, "claude", images, ["--all"])
    assert second["reviewer"] == "claude"
    assert "skipped" not in second
    assert claude_log.exists()
    assert not codex_log.exists()


def test_a_delayed_other_agent_runs_first_again_once_its_delay_ends(
    tmp_path: Path, project: Path
) -> None:
    from challenge import common_dir, delay_path

    images, codex_log, _ = first_run_delays_codex(tmp_path, project)
    path = delay_path(common_dir(project))
    saved = json.loads(path.read_text())
    saved["codex"]["time"] -= 601
    path.write_text(json.dumps(saved))
    third = run_look(project, "claude", images, ["--all"])
    assert third["skipped"] == ["not done: codex opened no pictures"]
    assert codex_log.exists()
