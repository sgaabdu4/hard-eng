"""`ship --status` lists the steps left before the merge with the time each last took, and never an estimate."""

import json
import os
from argparse import ArgumentParser
from pathlib import Path

import pytest
import ship_status
from conftest import git
from deliver import add_deliver_commands
from test_challenge import big
from test_look import good_answer, install_agent, look_project, make_images, run_look


def parser() -> ArgumentParser:
    built = ArgumentParser()
    add_deliver_commands(built.add_subparsers(dest="command").add_parser)
    return built


def test_status_needs_no_pr_and_a_ship_step_still_needs_one() -> None:
    assert parser().parse_args(["ship", "--status"]).status is True
    with pytest.raises(SystemExit):
        parser().parse_args(["ship", "--stage", "merge"])


def test_each_step_left_shows_its_last_measured_time(
    branch: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    big(branch)
    ship_status.record_step(branch, "challenge", 363.4)
    ship_status.record_step(branch, "ship --stage merge", 41)
    assert ship_status.status(branch) == 0
    shown = capsys.readouterr().out
    assert (
        "1. python3 .hooks/hard-eng.py challenge: its last timed run, on any commit, took 6 min 3 s"
        in shown
    )
    assert (
        "ship --pr <PR> --stage merge: its last timed run, on any commit, took 41 s"
        in shown
    )
    assert "ship --pr <PR> --stage ready: no run of it was timed" in shown
    assert f"{ship_status.CHECK}: no run of it was timed" in shown
    assert (
        "The timed steps add up to 6 min 44 s. 2 more step(s) have no timed run"
        in shown
    )


@pytest.mark.parametrize("same_head", [True, False])
def test_the_full_check_time_comes_from_its_pass_record(
    branch: Path, capsys: pytest.CaptureFixture[str], same_head: bool
) -> None:
    from process_group import PASSED_FILE, state_path

    head = git(branch, "rev-parse", "HEAD") if same_head else "0" * 40
    record = state_path(branch, PASSED_FILE)
    record.write_text(json.dumps({"head": head, "base": "x", "time": 1000.0}))
    os.utime(record, (1125.0, 1125.0))
    ship_status.status(branch)
    shown = capsys.readouterr().out
    assert (
        f"{ship_status.CHECK}: its last timed run, on any commit, took 2 min 5 s"
        in shown
    ) is not same_head
    assert (ship_status.CHECK in shown) is not same_head


def test_a_finished_ship_ready_of_this_head_is_no_step_left(
    branch: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    from ship_record import record_ship

    record_ship(branch, 7, git(branch, "rev-parse", "HEAD"), "rebase")
    ship_status.status(branch)
    assert "--stage ready" not in capsys.readouterr().out


def test_a_finished_challenge_records_how_long_it_took(
    branch: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import challenge

    def review(*_: object, **_named: object) -> tuple[str, str, list[str]]:
        return "clean", "VERDICT: clean", []

    big(branch)
    monkeypatch.setattr(challenge, "review", review)
    challenge.challenge(branch, None, "claude")
    assert "challenge" in ship_status.recorded(branch)


project = pytest.fixture(look_project)


def test_a_finished_look_records_how_long_it_took_and_a_refused_rerun_does_not(
    tmp_path: Path, project: Path
) -> None:
    import look

    images = make_images(project, 1)
    install_agent(tmp_path, "codex", 1, good_answer(1))
    run_look(project, "claude", images)
    assert "look" in ship_status.recorded(project)
    ship_status.record_step(project, "look", 1.0)
    look.look_command(project, ["--host", "claude", *map(str, images)])
    assert ship_status.recorded(project)["look"] == 1.0


def test_a_look_run_that_ends_not_done_records_its_time_as_its_own_step(
    tmp_path: Path,
    project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import challenge_host

    images = make_images(project, 2)
    install_agent(tmp_path, "codex", 1, good_answer(2))
    assert str(run_look(project, "claude", images)["outcome"]).startswith("not done")
    times = ship_status.recorded(project)
    assert "look" not in times
    assert [step for step in times if "not done" in step]

    def screens_changed(*_: object) -> str:
        return "screens changed"

    monkeypatch.setattr(challenge_host, "look_first", screens_changed)
    ship_status.status(project)
    shown = capsys.readouterr().out
    assert (
        "look <After screenshots of this commit>: no finished run of it was timed; "
        "its last run that ended not done took"
    ) in shown


def test_a_look_run_whose_reviewer_never_starts_keeps_the_last_not_done_time(
    project: Path,
) -> None:
    ship_status.record_step(project, ship_status.NOT_DONE, 412.0)
    images = make_images(project, 1)
    assert str(run_look(project, "claude", images)["outcome"]).startswith("not done")
    assert ship_status.recorded(project)[ship_status.NOT_DONE] == 412.0


def test_a_look_run_whose_reviewer_times_out_records_its_not_done_time(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_reviewer

    def timed_out(reviewer: str, *_: object) -> tuple[None, str, bool]:
        return None, f"not done: {reviewer} timed out after 1s", True

    ship_status.record_step(project, ship_status.NOT_DONE, 412.0)
    images = make_images(project, 1)
    install_agent(tmp_path, "codex", 1, good_answer(1))
    monkeypatch.setattr(look_reviewer, "run_reviewer", timed_out)
    assert "timed out" in str(run_look(project, "claude", images)["outcome"])
    assert ship_status.recorded(project)[ship_status.NOT_DONE] != 412.0
