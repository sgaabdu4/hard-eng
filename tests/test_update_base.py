"""The update base and the debt mark come from the default branch's committed shipping policy, never from the working tree of the checkout that runs the update."""

import json
from pathlib import Path

import pytest
import update_runner
from conftest import add_origin, commit, default_policy, git, init
from debt_change import marked_branch
from test_update_pr import BRANCH, newer_release


def gates_naming(base: str) -> str:
    return json.dumps(
        {
            "packages": [],
            "shared": [],
            "shipping": {**default_policy(), "base": base},
        }
    )


def set_origin_head(root: Path) -> None:
    git(root, "remote", "set-head", "origin", "main")


@pytest.fixture
def self_based_clone(tmp_path: Path) -> Path:
    """A clone whose default branch ships to main, on a work branch whose own gates name itself as its shipping base."""
    root = tmp_path / "project"
    init(root)
    (root / "hard-eng.gates.json").write_text(gates_naming("main"))
    commit(root, "Ship to main")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    set_origin_head(root)
    git(root, "switch", "-qc", "feature/work")
    (root / "hard-eng.gates.json").write_text(gates_naming("feature/work"))
    commit(root, "The work branch ships to itself")
    return root


def test_the_update_base_and_the_debt_mark_come_from_the_default_branchs_committed_policy(
    self_based_clone: Path,
) -> None:
    assert update_runner.update_base(self_based_clone) == "main"
    assert marked_branch(self_based_clone) == "main"


def test_the_update_base_follows_a_default_branch_whose_policy_ships_elsewhere(
    self_based_clone: Path,
) -> None:
    git(self_based_clone, "switch", "-q", "main")
    (self_based_clone / "hard-eng.gates.json").write_text(gates_naming("develop"))
    commit(self_based_clone, "Ship to develop")
    git(self_based_clone, "push", "-q", "--no-verify", "origin", "main")
    git(self_based_clone, "fetch", "-q", "origin")
    git(self_based_clone, "switch", "-q", "feature/work")
    assert update_runner.update_base(self_based_clone) == "develop"
    assert marked_branch(self_based_clone) == "develop"


def test_without_a_committed_policy_the_fallback_base_is_todays(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "readme.txt").write_text("no policy\n")
    commit(root, "No policy yet")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    set_origin_head(root)
    git(root, "switch", "-qc", "feature/work")
    (root / "hard-eng.gates.json").write_text(gates_naming("feature/work"))
    commit(root, "The work branch ships to itself")
    assert update_runner.update_base(root) == "main"
    assert marked_branch(root) == "main"


def test_a_clone_with_no_origin_head_falls_back_to_the_remote_default(
    self_based_clone: Path,
) -> None:
    git(self_based_clone, "remote", "set-head", "origin", "--delete")
    assert update_runner.update_base(self_based_clone) == "main"
    assert marked_branch(self_based_clone) == "main"


def test_an_update_in_a_clone_with_no_origin_head_marks_the_committed_base(
    self_based_clone: Path,
) -> None:
    git(self_based_clone, "switch", "-q", "main")
    (self_based_clone / "hard-eng.gates.json").write_text(gates_naming("develop"))
    commit(self_based_clone, "Ship to develop")
    git(self_based_clone, "push", "-q", "--no-verify", "origin", "main")
    git(self_based_clone, "fetch", "-q", "origin")
    git(self_based_clone, "switch", "-q", "feature/work")
    git(self_based_clone, "remote", "set-head", "origin", "--delete")
    assert update_runner.update_base(self_based_clone) == "develop"
    assert marked_branch(self_based_clone) == "develop"


def test_an_update_built_in_a_self_based_feature_checkout_is_built_on_the_base_tip(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    gates = target / "hard-eng.gates.json"
    shipped = json.loads(gates.read_text())
    shipped["shipping"] = default_policy()
    gates.write_text(json.dumps(shipped))
    commit(target, "Ship to main")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")
    git(target, "fetch", "-q", "origin")
    set_origin_head(target)
    shipped["shipping"] = {**default_policy(), "base": "feature/work"}
    gates.write_text(json.dumps(shipped))
    (target / "notes.txt").write_text("notes\n")
    commit(target, "The work branch ships to itself")
    git(target, "push", "-q", "--no-verify", "origin", "feature/work")
    newer_release(source, monkeypatch, "first update")
    assert update_runner.apply_update(target) == 0
    base = git(remote, "rev-parse", "main")
    assert git(target, "rev-parse", f"{BRANCH}^") == base
    record = json.loads(git(target, "show", f"{BRANCH}:hard-eng.debt.json"))
    assert record["pending"] == "main"
