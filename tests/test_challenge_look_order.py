"""On a branch that changes screens, `challenge` starts its review at once and says that `look` still has to pass for HEAD; `ship` still needs a clean look record."""

import json
from pathlib import Path

import challenge
import challenge_host
import local_ui_proof
import pytest
import ship_status
import ui_proof
from conftest import git, passing_code_gates
from plans import usability_rules
from test_challenge import big
from test_challenge_host import ASKER, PLAIN, session
from test_look import look_project as make_look_project

SCREEN = "app/page.tsx"
HOLD = "make and commit fixes for `look` findings only after this review ends"
look_project = pytest.fixture(make_look_project)


def screens(monkeypatch: pytest.MonkeyPatch, changed: bool) -> None:
    def context(root: Path, _base: str | None) -> object:
        head = git(root, "rev-parse", "HEAD")
        return (
            (head, "main", ["app/**"], {SCREEN}, [SCREEN], [SCREEN])
            if changed
            else None
        )

    monkeypatch.setattr(local_ui_proof, "local_visible_context", context)


def look_record(root: Path, outcome: str) -> None:
    head = git(root, "rev-parse", "HEAD")
    folder = challenge.store(root, "records", "look").parent
    folder.mkdir(parents=True, exist_ok=True)
    record = {
        "head": head,
        "images": [{"name": "image-1.png", "sha256": "0" * 64, "read": True}],
        "rules": [f"{name}: Pass — checked" for name, _ in usability_rules()],
        "outcome": outcome,
    }
    (folder / f"{head}-set.json").write_text(json.dumps(record))


def started(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    runs: list[str] = []

    def review(_root: Path, _base: str | None, _host: str | None) -> int:
        runs.append("review")
        return 0

    monkeypatch.setattr(challenge_host, "challenge", review)
    return runs


def look_notices(shown: str) -> list[str]:
    return [line for line in shown.splitlines() if "`look` has no clean record" in line]


def holds_fix_commits(notice: str) -> bool:
    return 0 <= notice.find(HOLD) < notice.find("Commit the fixes")


@pytest.mark.parametrize("record", [None, "findings"])
def test_a_branch_that_changes_screens_starts_its_review_and_says_look_must_still_pass(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    record: str | None,
) -> None:
    big(branch)
    session(monkeypatch, {})
    screens(monkeypatch, True)
    if record:
        look_record(branch, record)
    runs = started(monkeypatch)
    assert challenge_host.host_review(branch, None, None, PLAIN) == 0
    shown = capsys.readouterr().out
    assert runs == ["review"]
    assert "not started" not in shown
    [notice] = look_notices(shown)
    assert SCREEN in notice
    assert "still has to pass" in notice
    assert holds_fix_commits(notice)


def test_the_asking_session_gets_the_review_line_and_the_look_notice(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    big(branch)
    session(monkeypatch, ASKER)
    screens(monkeypatch, True)
    assert challenge_host.host_review(branch, None, None, PLAIN) == 1
    shown = capsys.readouterr().out
    assert "not started" not in shown
    assert "challenge --task" in shown
    [notice] = look_notices(shown)
    assert "still has to pass" in notice
    assert holds_fix_commits(notice)


def test_ship_still_refuses_the_head_whose_review_started_before_a_clean_look(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    big(branch)
    session(monkeypatch, {})
    screens(monkeypatch, True)
    runs = started(monkeypatch)
    assert challenge_host.host_review(branch, None, None, PLAIN) == 0
    assert runs == ["review"]
    head = git(branch, "rev-parse", "HEAD")
    assert "look" in ship_status.steps_left(branch, head)

    def refusals() -> list[str | None]:
        pre_push = local_ui_proof._local_look_problem(
            branch, branch, head, [{"0" * 64}], False, 0, lambda _: None
        )
        return [ui_proof.look_problem(branch, head, "", [b"after"]), pre_push]

    assert all(problem and "no record for" in problem for problem in refusals())
    look_record(branch, "findings")
    assert all(problem and "is findings" in problem for problem in refusals())
    assert "look" in ship_status.steps_left(branch, head)


@pytest.mark.parametrize(("changed", "record"), [(True, "clean"), (False, None)])
def test_a_clean_look_or_no_screen_change_lets_the_review_start(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    changed: bool,
    record: str | None,
) -> None:
    big(branch)
    session(monkeypatch, {})
    screens(monkeypatch, changed)
    if record:
        look_record(branch, record)
    runs = started(monkeypatch)
    assert challenge_host.host_review(branch, None, None, PLAIN) == 0
    assert runs == ["review"]
    assert look_notices(capsys.readouterr().out) == []


def test_a_commit_that_changes_no_screen_keeps_the_clean_look_of_the_head_before(
    tmp_path: Path, look_project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_look_carry import clean_look_then_new_head

    git(look_project, "switch", "-q", "-c", "feature")
    _, old, new = clean_look_then_new_head(tmp_path, look_project)
    assert old != new
    passing_code_gates(monkeypatch)
    session(monkeypatch, {})
    screens(monkeypatch, True)
    runs = started(monkeypatch)
    assert challenge_host.look_first(look_project, None) == ""
    assert challenge_host.host_review(look_project, None, None, PLAIN) == 0
    assert runs == ["review"]
