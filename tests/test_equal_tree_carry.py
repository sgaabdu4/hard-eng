"""A history rewrite that keeps the tree keeps the review, look and capture records of the commit that held it."""

import json
from pathlib import Path

import challenge
import challenge_host
import push_text
import pytest
from conftest import commit, git
from test_challenge_carry import asked, reviewed


def squash(branch: Path, name: str = "joined", edit: str = "") -> str:
    """The branch joined into one commit on a new branch name, so that no reflog of that name holds the old head; `edit` changes one file first."""
    git(branch, "switch", "-q", "-c", name)
    git(branch, "reset", "-q", "--soft", "main")
    if edit:
        (branch / "extra.py").write_text(edit)
        git(branch, "add", "extra.py")
    return commit(branch, "joined")


def test_a_saved_review_keeps_the_tree_of_its_commit(branch: Path) -> None:
    head = reviewed(branch)
    record = json.loads(challenge.store(branch, head).with_suffix(".json").read_text())
    assert record["tree"] == git(branch, "rev-parse", f"{head}^{{tree}}")


def test_a_clean_review_carries_to_a_squash_with_an_equal_tree(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    old = reviewed(branch)
    head = squash(branch)
    assert git(branch, "rev-parse", f"{head}^{{tree}}") == git(
        branch, "rev-parse", f"{old}^{{tree}}"
    )
    code, shown = asked(branch, monkeypatch, capsys)
    assert code == 0
    assert f"Carried across an equal tree from {old}" in shown
    assert challenge_host.requests(branch) == []
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point)


def test_a_squash_that_changes_one_byte_does_not_carry_a_review(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch)
    head = squash(branch, edit="value = 3\n")
    code, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert not push_text._has_clean_challenge(branch, head, point)
    assert "Carried across an equal tree" not in shown
    assert code == 0 or "--task" in shown or "not started:" in shown


def test_a_findings_review_does_not_carry_across_an_equal_tree(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    reviewed(branch, "findings")
    head = squash(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert not push_text._has_clean_challenge(branch, head, point)
    assert "Carried across an equal tree" not in shown


@pytest.mark.parametrize("stored", [True, False])
def test_a_review_of_a_commit_that_git_lost_carries_only_with_its_stored_tree(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stored: bool,
) -> None:
    old = reviewed(branch)
    path = challenge.store(branch, old).with_suffix(".json")
    record = json.loads(path.read_text())
    gone = "ab" * 20
    saved = {**record, "revision": gone}
    if not stored:
        saved.pop("tree")
    path.unlink()
    challenge.store(branch, gone).with_suffix(".json").write_text(json.dumps(saved))
    head = squash(branch)
    _, shown = asked(branch, monkeypatch, capsys)
    point = git(branch, "merge-base", "HEAD", "main")
    assert push_text._has_clean_challenge(branch, head, point) is stored
    assert (f"Carried across an equal tree from {gone}" in shown) is stored
