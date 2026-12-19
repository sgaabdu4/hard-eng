"""Only a `must fix` point blocks: a round whose open points are all `worth fixing` is clean and prints them as follow-ups (#1533)."""

import json
from pathlib import Path

import challenge
import challenge_bundle
import pytest
from conftest import commit, git
from test_challenge_closing_scope import save_checked_review
from test_challenge_delta_round import counted, edit, reviewed, run
from test_join_review_workflow import find_join_error

FOLLOW_UP = (
    "Not blocking: record each `worth fixing` point below as a follow-up after the merge.\n"
    "src/a.py:3 `worth fixing` a fallback that the outcome does not need"
)
WORTH = "src/a.py:3 `worth fixing` a fallback that the outcome does not need\nVERDICT: findings"
BOTH = (
    "src/a.py:3 `must fix` the list is read while it is empty\n"
    "src/b.py:9 the same read\n"
    "src/c.py:12 `worth fixing` a fallback that the outcome does not need\n"
    "VERDICT: findings"
)


def first(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, output: str
) -> str:
    """A first open review by a stand-in reviewer that prints `output`; the reviewed head."""
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text("value = 1\n")
    run(branch, tmp_path, "the change", output)
    return git(branch, "rev-parse", "HEAD")


def test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    head = first(branch, tmp_path, monkeypatch, WORTH)
    shown = capsys.readouterr().out
    outcome, open_places, text = counted(branch)
    assert outcome == "clean"
    assert open_places == []
    assert FOLLOW_UP in shown
    assert text == f"{FOLLOW_UP}\nVERDICT: clean\n"
    assert text.endswith("VERDICT: clean\n")
    big = (False, "a big change")
    assert challenge.shipping_note(branch, head, verdict=big) == (
        "Independent review by codex: clean"
    )
    assert isinstance(challenge.checked_review(branch, head, verdict=big), dict)


def test_a_round_with_a_must_fix_and_a_worth_fixing_point_has_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    head = first(branch, tmp_path, monkeypatch, BOTH)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/a.py:3", "src/b.py:9"]
    assert f"{challenge_bundle.NOT_BLOCKING}\n{BOTH.splitlines()[2]}" in (
        capsys.readouterr().out
    )
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3, src/b\.py:9\. "):
        challenge.shipping_note(branch, head, verdict=(False, "a big change"))


def test_a_delta_round_whose_new_point_is_worth_fixing_is_clean(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 3\nguard = values or None\n")
    run(branch, tmp_path, "fix", WORTH.replace("src/a.py:3", "src/a.py:4"))
    outcome, open_places, text = counted(branch)
    assert outcome == "clean"
    assert open_places == []
    assert challenge_bundle.NOT_BLOCKING in text


def test_a_join_closing_round_whose_open_point_is_worth_fixing_is_clean(
    tmp_path: Path,
) -> None:
    root, app = find_join_error(tmp_path)
    git(root, "switch", "-q", "develop")
    (root / "new_develop.py").write_text("newly_carried = True\n")
    develop = commit(root, "advance develop")
    git(root, "update-ref", "refs/remotes/origin/develop", develop)
    git(root, "switch", "-q", "join/main")
    git(root, "merge", "-q", "--no-ff", "--no-commit", develop)
    app.write_text(app.read_text().replace("needs_fix = True", "fixed = True"))
    head = commit(root, "refresh the join and fix the finding")
    assert "This is a closing round" in challenge.prompt_for(root, develop, head)
    _, scope = challenge.covered_point(root, None, head)
    worth = "app.py:1 `worth fixing` the new name reads oddly"
    save_checked_review(root, (head, scope), f"{worth}\nVERDICT: findings")
    record = json.loads(challenge.store(root, head).with_suffix(".json").read_text())
    assert (record["outcome"], record["closing"]) == ("clean", "yes")
    assert Path(record["output"]).read_text() == (
        f"{challenge_bundle.NOT_BLOCKING}\n{worth}\nVERDICT: clean\n"
    )


def test_a_must_fix_with_no_place_keeps_the_round_at_findings(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    output = (
        "The cache is never cleared, so this is a `must fix`.\n"
        "src/a.py:3 `worth fixing` a fallback that the outcome does not need\n"
        "VERDICT: findings"
    )
    first(branch, tmp_path, monkeypatch, output)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/a.py:3"]


def test_a_finding_line_with_no_weight_blocks(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    output = (
        "src/a.py:3 `worth fixing` a fallback that the outcome does not need\n"
        "src/b.py:9 the list is read while it is empty\n"
        "VERDICT: findings"
    )
    first(branch, tmp_path, monkeypatch, output)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/b.py:9"]
