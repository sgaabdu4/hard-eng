"""Exercise review rounds and pre-push checks on refreshed and conflicted joins."""

import subprocess
from pathlib import Path

import push_text
import pytest
from conftest import commit, default_policy, git, record_challenge
from test_gate_speed import counted_git
from test_push_check import project
from test_ship_routes import set_join_tips


def test_a_refreshed_feature_accepts_its_cached_review_with_one_git_start(
    tmp_path: Path, completed_plan: str
) -> None:
    root = project(tmp_path, base="develop")
    git(root, "branch", "develop")
    (root / "hotfix.py").write_text("value = 1\n")
    main = commit(root, "work on main")
    git(root, "switch", "-qc", "feature", "develop")
    (root / "PLAN.md").write_text(completed_plan)
    commit(root, "feature plan")
    git(root, "switch", "-q", "develop")
    (root / "dev.py").write_text("value = 2\n")
    develop = commit(root, "advance develop")
    set_join_tips(root, develop, main)
    git(root, "switch", "-q", "feature")
    git(root, "merge", "-q", "--no-ff", "--no-edit", develop)
    head = git(root, "rev-parse", "HEAD")
    record_challenge(root, head, develop)
    policy = default_policy()
    policy["base"] = "develop"
    with counted_git() as starts:
        push_text.enforce_push_challenge(
            root, head, "refs/heads/feature", policy, develop
        )
    assert len(starts) == 1, starts


def conflict_join(
    tmp_path: Path, name: str, original: bytes, retained: bytes
) -> tuple[Path, str]:
    root = project(tmp_path, base="develop")
    path = root / name
    path.write_bytes(original)
    commit(root, "seed the file")
    git(root, "switch", "-qc", "develop")
    path.unlink()
    develop = commit(root, "delete the file on develop")
    git(root, "switch", "-q", "main")
    path.write_bytes(retained)
    main = commit(root, "edit the file on main")
    set_join_tips(root, develop, main)
    git(root, "switch", "-qc", "join/main", develop)
    with pytest.raises(subprocess.CalledProcessError) as stopped:
        git(root, "merge", "--no-ff", "--no-edit", main)
    assert stopped.value.returncode == 1
    return root, develop


def test_pre_push_reviews_a_join_that_keeps_a_conflicted_complete_plan(
    tmp_path: Path, completed_plan: str
) -> None:
    root, develop = conflict_join(
        tmp_path,
        "PLAN.md",
        completed_plan.encode(),
        (completed_plan + "\nNew evidence from main.\n").encode(),
    )
    (root / "app.py").write_text("values = [\n" + "    2,\n" * 21 + "]\n")
    head = commit(root, "keep the plan and edit the integration")
    policy = default_policy()
    policy["base"] = "develop"
    with pytest.raises(ValueError, match="has no independent review"):
        push_text.enforce_push_challenge(
            root, head, "refs/heads/join/main", policy, develop
        )
