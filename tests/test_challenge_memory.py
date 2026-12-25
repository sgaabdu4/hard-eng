"""Rounds by sessions of the working agent remember the earlier ones, another agent starts with a full read, and an open round after a review says why (#1923)."""

from pathlib import Path
from typing import NamedTuple
from unittest.mock import Mock

import challenge
import challenge_away
import challenge_host
import pytest
from conftest import commit, fake_cli, git
from test_challenge import big

CLEAN = "Looks solid.\nVERDICT: clean"
OLD_LINE = "other.py:1 must fix: wrong value\nVERDICT: findings"
NEW_LINE = "new.py:1 must fix: wrong value\nVERDICT: findings"
WORTH = "other.py:1 worth fixing: a better name\nVERDICT: clean"
NO_PLACE = "must fix: something\nVERDICT: findings"
WHOLE = "This round reads the whole change"


LIMITS = {"codex": "usage limit", "claude": "usage limit", "agy": "quota reached"}


class Rounds(NamedTuple):
    branch: Path
    tmp_path: Path
    capsys: pytest.CaptureFixture[str]

    def edit(self, name: str, number: int) -> None:
        (self.branch / name).write_text(f"value = {number}\n")
        commit(self.branch, f"change {number}")

    def review(self, agent: str, said: str, host: str = "claude") -> tuple[int, str]:
        for name, why in LIMITS.items():
            fake_cli(self.tmp_path / "bin", name, "", 1, why)
        fake_cli(self.tmp_path / "bin", agent, said)
        self.capsys.readouterr()
        code = challenge.challenge(self.branch, None, host)
        return code, self.capsys.readouterr().out


@pytest.fixture
def rounds(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Rounds:
    monkeypatch.setenv("CLAUDECODE", "1")
    big(branch)
    made = Rounds(branch, tmp_path, capsys)
    made.edit("other.py", 1)
    return made


CASES = {
    "a new point on an old line": (CLEAN, "claude", OLD_LINE, 0),
    "a point on a changed line": (CLEAN, "claude", NEW_LINE, 1),
    "an earlier point that is still there": (OLD_LINE, "claude", OLD_LINE, 1),
    "a point that a clean review called worth fixing": (WORTH, "claude", OLD_LINE, 0),
    "an earlier point with no place": (NO_PLACE, "claude", OLD_LINE, 1),
    "another agent reads the whole change": (CLEAN, "codex", OLD_LINE, 1),
}


@pytest.mark.parametrize("case", CASES)
def test_a_later_round_by_the_same_agent_counts_earlier_points_and_changed_lines(
    rounds: Rounds, case: str
) -> None:
    first, agent, second, code = CASES[case]
    rounds.review("claude", first)
    rounds.edit("new.py", 5)
    found, out = rounds.review(agent, second)
    assert found == code, out
    assert ("Not counted, new and on no changed line: other.py:1" in out) is False
    if not code:
        text = challenge.store(rounds.branch, git(rounds.branch, "rev-parse", "HEAD"))
        assert "Not counted" in text.with_suffix(".txt").read_text()


def test_a_new_working_agent_does_not_go_on_from_the_reviews_of_the_one_before(
    rounds: Rounds,
) -> None:
    rounds.review("claude", CLEAN)
    rounds.edit("new.py", 5)
    found, out = rounds.review("codex", OLD_LINE, "codex")
    assert found == 1, out
    assert "another agent starts with a full read" in out
    rounds.edit("new.py", 6)
    found, out = rounds.review("codex", OLD_LINE.replace("other", "third"), "codex")
    assert found == 0, out
    rounds.edit("new.py", 7)
    challenge_host.say_round(
        rounds.branch, git(rounds.branch, "rev-parse", "HEAD"), (None, None), "agy"
    )
    assert "another agent starts with a full read" in rounds.capsys.readouterr().out


def test_the_second_round_with_findings_names_the_count_and_the_file(
    rounds: Rounds,
) -> None:
    rounds.review("claude", OLD_LINE)
    rounds.edit("other.py", 2)
    out = rounds.review("claude", OLD_LINE)[1]
    assert "This change has had 2 review rounds with findings" in out
    assert "in the review before it: other.py" in out
    assert "1 made by a repair" in out


def another_name(rounds: Rounds) -> None:
    git(rounds.branch, "checkout", "-q", "-b", "second")


def no_branch(rounds: Rounds) -> None:
    git(rounds.branch, "checkout", "-q", "--detach")


@pytest.mark.parametrize(
    ("first", "step", "agent", "reason"),
    [
        (CLEAN, None, "codex", "another agent starts with a full read"),
        (CLEAN, another_name, "claude", "belongs to another branch name"),
        (CLEAN, no_branch, "claude", "HEAD is on no branch"),
        (NO_PLACE, None, "claude", "names no file and line"),
    ],
)
def test_an_open_round_after_a_review_says_why(
    rounds: Rounds, first: str, step: object, agent: str, reason: str
) -> None:
    assert WHOLE not in rounds.review("claude", first)[1]
    if callable(step):
        step(rounds)
    rounds.edit("new.py", 5)
    out = rounds.review(agent, CLEAN)[1]
    assert any(WHOLE in line and reason in line for line in out.splitlines()), out


def test_a_file_name_that_no_finding_can_cite_opens_the_round(rounds: Rounds) -> None:
    rounds.review("claude", CLEAN)
    rounds.edit("a new file.py", 5)
    out = rounds.review("claude", CLEAN)[1]
    assert "a name that no finding line can cite" in out


def session(monkeypatch: pytest.MonkeyPatch, name: str) -> None:
    for mark in challenge_host.SESSION_MARKS:
        monkeypatch.delenv(mark, raising=False)
    mark, value = name.split("=")
    monkeypatch.setenv(mark, value)


ASKER = "CLAUDE_CODE_SESSION_ID=asker"
SAME = "CLAUDE_CODE_SESSION_ID=reader"
OTHER = "CODEX_THREAD_ID=reader"


@pytest.mark.parametrize("away", [False, True])
@pytest.mark.parametrize(("reader", "blocks"), [(SAME, False), (OTHER, True)])
def test_a_separate_session_gets_the_round_of_its_agent(
    rounds: Rounds,
    monkeypatch: pytest.MonkeyPatch,
    reader: str,
    blocks: bool,
    away: bool,
) -> None:
    branch, capsys = rounds.branch, rounds.capsys
    rounds.review("claude", CLEAN)
    rounds.edit("new.py", 5)
    monkeypatch.setattr(challenge_host, "code_gates", Mock(return_value=True))
    session(monkeypatch, ASKER)
    capsys.readouterr()
    assert challenge_host.host_review(branch, None, "claude", (False, "", "")) == 1
    assert "A new session of your own agent checks the earlier points" in (
        capsys.readouterr().out
    )
    head = git(branch, "rev-parse", "HEAD")
    path = challenge_host.request_file(branch, head)
    token = str(challenge_host.requests(branch)[0][1]["token"])
    other, request = rounds.tmp_path / "clone", rounds.tmp_path / "request.json"
    if away:
        challenge_away.send(branch, str(request))
        git(rounds.tmp_path, "clone", "-q", str(branch), str(other))
        git(other, "remote", "set-head", "origin", "main")
        (other / ".git/info/exclude").write_text(".hard-eng/\n")
    session(monkeypatch, reader)
    capsys.readouterr()
    if away:
        challenge_away.take(other, str(request))
    else:
        challenge_host.task(branch, token)
    assert ("a delta round" in capsys.readouterr().out) is not blocks
    challenge_host.answer(other if away else branch, token, OLD_LINE)
    if away:
        session(monkeypatch, ASKER)
        challenge_away.receive(branch, f"{request}.answer")
    record = challenge.store(branch, head).with_suffix(".json").read_text()
    assert ('"outcome": "findings"' in record) is blocks
    assert not path.exists()
