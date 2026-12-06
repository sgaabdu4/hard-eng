"""On a branch that changes screens, `challenge` starts no review until `look` has a clean record for HEAD, so a look fix cannot reopen the review."""

import json
from pathlib import Path

import challenge
import challenge_host
import local_ui_proof
import pytest
from conftest import git
from plans import usability_rules
from test_challenge import big
from test_challenge_host import ASKER, PLAIN, session
from test_look import look_project as make_look_project

SCREEN = "app/page.tsx"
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


@pytest.mark.parametrize("record", [None, "findings"])
def test_a_branch_that_changes_screens_waits_for_a_clean_look(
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
    assert challenge_host.host_review(branch, None, None, PLAIN) == 1
    shown = capsys.readouterr().out
    assert "not started" in shown
    assert "`look` has no clean record" in shown
    assert SCREEN in shown
    assert runs == []


def test_the_asking_session_is_also_sent_to_look_first(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    big(branch)
    session(monkeypatch, ASKER)
    screens(monkeypatch, True)
    assert challenge_host.host_review(branch, None, None, PLAIN) == 1
    shown = capsys.readouterr().out
    assert "not started" in shown
    assert "`look`" in shown
    assert "challenge --task" not in shown


@pytest.mark.parametrize(("changed", "record"), [(True, "clean"), (False, None)])
def test_a_clean_look_or_no_screen_change_lets_the_review_start(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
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


def test_a_commit_that_changes_no_screen_keeps_the_clean_look_of_the_head_before(
    tmp_path: Path, look_project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_look_carry import clean_look_then_new_head

    _, old, new = clean_look_then_new_head(tmp_path, look_project)
    assert old != new
    session(monkeypatch, {})
    screens(monkeypatch, True)
    runs = started(monkeypatch)
    assert challenge_host.look_first(look_project, None) == ""
    assert challenge_host.host_review(look_project, None, None, PLAIN) == 0
    assert runs == ["review"]
