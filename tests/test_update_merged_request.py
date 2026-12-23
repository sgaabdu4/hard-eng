"""An update branch whose own pull request is merged is finished work, whatever branch took it and whatever changed later (#1441)."""

from __future__ import annotations

import json
from pathlib import Path
from unittest.mock import Mock

import forge
import gitlab_tools
import pytest
import shipping
import update
import update_checkout
import update_pr
import update_runner
from conftest import commit, default_policy, git, init
from test_base_blocked import GL_ENC, GL_HOST, GL_PROJECT
from test_gitlab_ship import _api_router
from test_update_base import ships_to_main, update_result
from test_update_pr import (
    BRANCH,
    FakeGh,
    land,
    newer_release,
    publish,
    push_a_fixed_update,
    squash_merge,
)
from test_update_run_cost import record_a_commit


class MergedGh(FakeGh):
    """The forge also knows pull requests of the update branch that are not open."""

    def __init__(self) -> None:
        super().__init__()
        self.closed: list[dict[str, object]] = []
        self.silent = False

    def __call__(self, root: Path, *args: str) -> str:
        if args[:2] == ("pr", "list") and "merged" in args:
            if self.silent:
                raise shipping.ShippingError("no answer")
            return json.dumps(self.closed)
        return super().__call__(root, *args)


def merged(head: str, state: str = "MERGED", fork: bool = False) -> dict[str, object]:
    return {"state": state, "headRefOid": head, "isCrossRepository": fork}


@pytest.fixture
def gh(monkeypatch: pytest.MonkeyPatch) -> MergedGh:
    fake = MergedGh()
    monkeypatch.setattr(update_pr, "gh", fake)
    monkeypatch.setattr(shipping, "gh", fake)
    monkeypatch.setattr(
        shipping, "origin_repository", Mock(return_value="fixture/project")
    )
    return fake


def merged_and_changed_later(landing: Path) -> None:
    squash_merge(landing)
    (landing / "fix.txt").write_text("a later change of the merged file\n")
    commit(landing, "Change the fix")


def merge_into_staging(target: Path) -> None:
    landing = target.parent / "landing"
    git(target, "worktree", "add", "-q", "--detach", str(landing), "origin/main")
    squash_merge(landing)
    git(landing, "push", "-q", "--no-verify", "origin", "HEAD:refs/heads/staging")
    git(target, "worktree", "remove", "--force", str(landing))


def fixed_update(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch, into: str
) -> str:
    """An update with a fix commit that its pull request merged; the tip of its branch."""
    source, target, _ = feature
    ships_to_main(target)
    push_a_fixed_update(source, target, monkeypatch)
    if into == "staging":
        merge_into_staging(target)
    else:
        land(target, merged_and_changed_later)
    return git(target, "rev-parse", BRANCH)


@pytest.mark.parametrize("into", ["main", "staging"])
def test_a_merged_update_lets_the_next_update_build_and_publish(
    feature: tuple[Path, Path, Path],
    gh: MergedGh,
    monkeypatch: pytest.MonkeyPatch,
    into: str,
) -> None:
    source, target, remote = feature
    gh.closed = [merged(fixed_update(feature, monkeypatch, into))]
    second = newer_release(source, monkeypatch, "second update")
    assert update_runner.apply_update(target) == 0
    assert "No update was prepared" not in update_result(target)
    assert "unfinished work" not in update_result(target)
    assert second in git(target, "show", f"{BRANCH}:{update.SOURCE_FILE}")
    assert publish(target, monkeypatch) == 0
    assert second in git(remote, "show", f"{BRANCH}:{update.SOURCE_FILE}")
    assert git(remote, "rev-parse", f"{BRANCH}^") == git(remote, "rev-parse", "main")


@pytest.mark.parametrize("cause", ["later commit", "closed", "fork", "silent"])
def test_an_update_that_no_merged_request_holds_is_still_unfinished(
    feature: tuple[Path, Path, Path],
    gh: MergedGh,
    monkeypatch: pytest.MonkeyPatch,
    cause: str,
) -> None:
    source, target, _ = feature
    tip = fixed_update(feature, monkeypatch, "staging")
    state = "CLOSED" if cause == "closed" else "MERGED"
    gh.closed = [merged(tip, state, cause == "fork")]
    gh.silent = cause == "silent"
    if cause == "later commit":
        fixing = target.parent / "fixing"
        git(target, "worktree", "add", "-q", str(fixing), BRANCH)
        (fixing / "late.txt").write_text("late\n")
        tip = commit(fixing, "A fix after the merge")
        git(target, "worktree", "remove", "--force", str(fixing))
    newer_release(source, monkeypatch, "second update")
    assert update_runner.apply_update(target) == 0
    assert "unfinished work" in update_result(target)
    assert git(target, "rev-parse", BRANCH) == tip


def test_an_update_on_its_way_asks_the_forge_nothing_about_a_merge(
    feature: tuple[Path, Path, Path], gh: MergedGh, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    ships_to_main(target)
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    record_a_commit(target)
    assert update_runner.apply_update(target) == 0
    assert "update-pr" in update_result(target)
    assert not [call for call in gh.calls if "merged" in call]


def test_an_edit_in_the_worktree_of_a_merged_update_is_kept(
    feature: tuple[Path, Path, Path], gh: MergedGh, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    tip = fixed_update(feature, monkeypatch, "main")
    gh.closed = [merged(tip)]
    fixing = target.parent / "fixing"
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
    (fixing / "fix.txt").write_text("an edit that nothing holds\n")
    newer_release(source, monkeypatch, "second update")
    update_runner.apply_update(target)
    assert (fixing / "fix.txt").read_text() == "an edit that nothing holds\n"
    assert git(target, "rev-parse", BRANCH) == tip


@pytest.mark.parametrize(
    ("state", "source_project", "held"),
    [("merged", 10, True), ("closed", 10, False), ("merged", 99, False)],
)
def test_a_merged_request_of_this_gitlab_project_counts(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    state: str,
    source_project: int,
    held: bool,
) -> None:
    root = tmp_path / "project"
    init(root)
    git(root, "remote", "add", "origin", f"https://{GL_HOST}/{GL_PROJECT}.git")
    policy = {**default_policy(), "forge": "gitlab"}
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    base = commit(root, "Ship to main")
    git(root, "update-ref", "refs/remotes/origin/main", base)
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    git(root, "switch", "-qc", BRANCH)
    (root / "fix.txt").write_text("fix\n")
    head = commit(root, "fix the update")
    row = {
        "state": state,
        "sha": head,
        "source_branch": BRANCH,
        "source_project_id": source_project,
        "target_project_id": 10,
    }
    router = _api_router({f"projects/{GL_ENC}/merge_requests": [row]}, [])
    monkeypatch.setattr(forge, "glab", router)
    monkeypatch.setattr(gitlab_tools, "glab", router)
    alone = update_checkout.held_alone(root, base, ["fix the update"])
    assert alone is not held
