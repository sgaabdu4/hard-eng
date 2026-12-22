"""The text for a failing repair of the Hard Eng install leads to its end from each state in which it prints: a reader does the printed steps and nothing else, and takes the words of setup from the text."""

import re
import subprocess
from pathlib import Path
from typing import NamedTuple
from unittest import mock

import pytest
import update
import update_pr
import update_runner
from conftest import commit, git
from test_printed_steps import (
    Host,
    fix_the_base,
    give_the_base,
    merged,
    on_base,
    repair_words,
    repairable,
)
from test_update_pr import BRANCH, FakeGh, fix_update_branch
from test_update_pr_hygiene import PUSH_CODE, built, gh, remote_branch, world

__all__ = ["built", "gh", "repairable", "world"]

QUOTED = re.compile(r'If setup prints "([^"]+)"')


class State(NamedTuple):
    """The record of the base, who holds a commit of a person, what setup meets, and the end."""

    held: str = "no record"
    pushed: bool = True
    person: str = ""
    meets: str = ""
    published: bool = True


STATES = {
    "s2: a commit on this clone alone": State(pushed=False, person="here"),
    "s3: a commit here and on origin": State("a share", person="here"),
    "s3: a commit on origin alone": State(person="origin"),
    "s4: no repair is needed": State(person="here", meets="no need", published=False),
    "s5: setup ends with an error": State(meets="an edit"),
    "s6: setup names a step": State("a share", meets="a commit hook"),
}


def shell(target: Path, command: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["bash", "-c", command], cwd=target, capture_output=True, text=True, check=False
    )


def commands(text: str, start: str) -> list[str]:
    return re.findall(rf"`({start} [^`]+)`", text)


def update_pr_by_its_steps(target: Path, capsys: pytest.CaptureFixture[str]) -> None:
    """`update-pr`, and one more time after the steps that its refusal prints."""
    capsys.readouterr()
    if update_pr.publish(target) != 0:
        for step in commands(capsys.readouterr().out, "git"):
            git(target, *step.replace("<name>", "kept-origin").split()[1:])
        assert update_pr.publish(target) == 0, capsys.readouterr().out


def meet(target: Path, what: str) -> Path | None:
    """What setup meets after the fix merged: an edit in a checkout of the update branch, or a commit hook of the project that refuses the repair."""
    if what == "an edit":
        linked = target.parent / "linked"
        git(target, "worktree", "add", "-q", str(linked), BRANCH)
        (linked / "project.txt").write_text("an edit\n")
    if what != "a commit hook":
        return None
    hook = target / ".git/hooks/pre-commit"
    hook.write_text("#!/bin/sh\necho 'the hook refuses this commit'\nexit 1\n")
    hook.chmod(0o755)
    return hook


def run_setup_by_the_text(target: Path, printed: str, hook: Path | None) -> str:
    """Setup, and one more time after the step that it names; the last output."""
    (setup,) = commands(printed, "curl")
    ran = shell(target, setup)
    if ran.returncode:
        (step,) = commands(ran.stderr, "git")
        assert shell(target, step).returncode == 0
    elif hook:
        assert "Installed files are not committed (the hook refuses" in ran.stdout
        hook.unlink()
    else:
        return ran.stdout
    again = shell(target, setup)
    assert again.returncode == 0, again.stderr
    return again.stdout


@pytest.mark.parametrize("state", STATES.values(), ids=STATES)
def test_the_text_of_a_failing_repair_leads_to_its_end_from_each_state(
    repairable: tuple[Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    state: State,
) -> None:
    target, remote = repairable
    if state.held != "no record":
        give_the_base(target, state.held)
    host = Host(gh, "github", monkeypatch)
    assert "ready on" in update_runner.locked_update(target, repair=True)
    kept = fix_update_branch(target) if state.person else ""
    if kept:
        git(target, "worktree", "remove", "--force", str(target.parent / "fixing"))
    if state.pushed:
        assert update_pr.publish(target) == 0
        host.checks("failing")
    else:
        monkeypatch.setenv(PUSH_CODE, "1")
    if state.person == "origin":
        gh.shown_head = kept
        git(target, "branch", "-D", BRANCH)
        printed = update_pr.next_step(target)
        gh.shown_head = None
    else:
        capsys.readouterr()
        assert update_pr.publish(target) == 1
        printed = capsys.readouterr().out
    monkeypatch.delenv(PUSH_CODE, raising=False)
    host.checks("pending")

    if state.meets == "no need":
        fix = on_base(target, "fix")
        git(fix, "rm", "-q", "appwrite.config.json")
        fixed = commit(fix, "Remove the backend")
        merged(fix)
    else:
        fixed = fix_the_base(target, state.held)
    for step in commands(printed, "git"):
        git(target, *step.replace("<name>", "kept").split()[1:])
    said = run_setup_by_the_text(target, printed, meet(target, state.meets))

    if state.published:
        update_pr_by_its_steps(target, capsys)
        assert remote_branch(remote) == git(target, "rev-parse", BRANCH)
        assert fixed in git(remote, "rev-list", BRANCH).split()
        repair = target.parent / "repair"
        git(target, "worktree", "add", "-q", "--detach", str(repair), BRANCH)
        monkeypatch.setattr(update, "verified_revision", mock.Mock(return_value=True))
        assert update.check_scaffold_update(repair, git(repair, "rev-parse", "HEAD^"))
    else:
        gh.pulls = list[dict[str, object]]()
        before = len(gh.calls)
        assert update_pr.publish(target) == 0
        assert ("pr", "create") not in [call[:2] for call in gh.calls[before:]]
    if kept:
        holders = git(target, "branch", "--contains", kept).split()
        assert set(holders) & {"kept", "kept-origin"}
    ready, none = QUOTED.findall(printed)
    assert (ready in said, none in said) == (state.published, not state.published)
    assert repair_words(state.held, alone=state.person == "here") in printed


def test_a_refused_push_of_a_repair_with_no_failing_check_goes_out_again(
    repairable: tuple[Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """The push text of a repair says what to do with no failing check before the steps for one."""
    target, remote = repairable
    assert "ready on" in update_runner.locked_update(target, repair=True)
    monkeypatch.setenv(PUSH_CODE, "1")
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    assert (
        f"The push of {BRANCH} failed; the lines above give the reason. If they show no "
        "failing check, the project is not at fault: run "
        f"`{update_runner.UPDATE_COMMAND}` again. A check or a gate that was stopped "
        "before it finished is no failing check. If they show a failing check, do these "
        f"steps: {repair_words('no record')}\n"
    ) in capsys.readouterr().out
    monkeypatch.delenv(PUSH_CODE)
    assert update_pr.publish(target) == 0
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH)
