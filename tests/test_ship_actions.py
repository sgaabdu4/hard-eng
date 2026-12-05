"""Exercise guarded cleanup against actual refs and linked Git worktrees."""

import json
import os
import plistlib
import shutil
import signal
import subprocess
import sys
import time
from contextlib import nullcontext
from dataclasses import replace
from io import StringIO
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import pytest
import ship_actions
import update
import update_pr
from conftest import SOURCE, add_origin, commit, hook_files, init
from shipping import PendingCheck, Shipment, ShippingError, ShippingPolicy, git


def test_cleanup_removes_only_squash_merged_task(
    delivered_worktree: tuple[Path, Shipment],
) -> None:
    root, shipment = delivered_worktree
    assert shipment.head_sha != shipment.merged_sha
    (root / "unrelated.txt").write_text("keep coordinator work")
    ship_actions.cleanup(root, shipment)
    assert not shipment.root.exists()
    assert git(root, "branch", "--list", shipment.branch).strip() == ""
    assert not git(
        root, "for-each-ref", f"refs/remotes/origin/{shipment.branch}"
    ).strip()
    assert ship_actions.remote_branch(root, shipment.remote, shipment.branch) is None
    assert (root / "unrelated.txt").read_text() == "keep coordinator work"
    assert (
        ship_actions.remote_branch(root, shipment.remote, "main") == shipment.merged_sha
    )


@pytest.mark.parametrize("path", ["change.txt", "untracked.txt", "notes.private"])
def test_cleanup_preserves_every_uncommitted_file(
    delivered_worktree: tuple[Path, Shipment], path: str
) -> None:
    root, shipment = delivered_worktree
    (shipment.root / path).write_text("valuable work")
    with pytest.raises(ValueError, match="modified, untracked or ignored"):
        ship_actions.cleanup(root, shipment)
    assert (shipment.root / path).read_text() == "valuable work"
    assert (
        ship_actions.remote_branch(root, "origin", shipment.branch) == shipment.head_sha
    )


def test_cleanup_preserves_locked_and_current_worktrees(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree
    git(root, "worktree", "lock", str(shipment.root))
    with pytest.raises(ValueError, match="unlocked"):
        ship_actions.cleanup(root, shipment)
    git(root, "worktree", "unlock", str(shipment.root))
    monkeypatch.chdir(shipment.root)
    with pytest.raises(ValueError, match="outside"):
        ship_actions.cleanup(root, shipment)
    assert shipment.root.exists()


def test_cleanup_rejects_main_other_repository_and_added_commits(
    delivered_worktree: tuple[Path, Shipment], tmp_path: Path
) -> None:
    root, shipment = delivered_worktree
    with pytest.raises(ValueError, match="main worktree"):
        ship_actions.cleanup(root, replace(shipment, root=root))
    other = tmp_path / "other"
    git(tmp_path, "init", "-q", str(other))
    with pytest.raises(ValueError, match="coordinator's repository"):
        ship_actions.cleanup(other, shipment)
    git(shipment.root, "commit", "--allow-empty", "-qm", "new independent work")
    with pytest.raises(ValueError, match="commits added"):
        ship_actions.cleanup(root, shipment)
    assert shipment.root.exists()


def test_cleanup_preserves_active_git_operation(
    delivered_worktree: tuple[Path, Shipment],
) -> None:
    root, shipment = delivered_worktree
    lock = Path(git(shipment.root, "rev-parse", "--git-path", "index.lock").strip())
    lock.write_text("active Git operation")
    with pytest.raises(ValueError, match="active Git index lock"):
        ship_actions.cleanup(root, shipment)
    assert lock.read_text() == "active Git operation"
    assert (
        ship_actions.remote_branch(root, "origin", shipment.branch) == shipment.head_sha
    )


def test_cleanup_rejects_remote_branch_reuse(
    delivered_worktree: tuple[Path, Shipment],
) -> None:
    root, shipment = delivered_worktree
    git(root, "push", "-q", "--force", "origin", f"main:{shipment.branch}")
    with pytest.raises(ValueError, match="remote branch with additional work"):
        ship_actions.cleanup(root, shipment)
    assert shipment.root.exists()
    assert (
        ship_actions.remote_branch(root, "origin", shipment.branch)
        == shipment.merged_sha
    )


def test_cleanup_preserves_unrelated_branch_at_same_commit(
    delivered_worktree: tuple[Path, Shipment],
) -> None:
    root, shipment = delivered_worktree
    git(shipment.root, "branch", "-m", "feature/unrelated")
    with pytest.raises(ValueError, match="no longer owns"):
        ship_actions.cleanup(root, shipment)
    assert shipment.root.exists()
    assert git(root, "rev-parse", "feature/unrelated").strip() == shipment.head_sha


def test_cleanup_handles_already_deleted_remote_branch(
    delivered_worktree: tuple[Path, Shipment],
) -> None:
    root, shipment = delivered_worktree
    git(root, "push", "-q", "origin", f":{shipment.branch}")
    ship_actions.cleanup(root, shipment)
    assert not shipment.root.exists()
    assert git(root, "branch", "--list", shipment.branch).strip() == ""


@pytest.mark.parametrize("endpoint", ["fetch", "push", "multiple-push"])
def test_cleanup_preserves_task_after_remote_retargeting(
    delivered_worktree: tuple[Path, Shipment], tmp_path: Path, endpoint: str
) -> None:
    root, shipment = delivered_worktree
    other = tmp_path / "other.git"
    git(root, "clone", "--bare", shipment.remote_url, str(other))
    setting = "url" if endpoint == "fetch" else "pushurl"
    if endpoint == "multiple-push":
        git(root, "config", "remote.origin.pushurl", shipment.remote_url)
    option = "--add" if endpoint == "multiple-push" else "--replace-all"
    git(root, "config", option, f"remote.origin.{setting}", str(other))
    with pytest.raises(ValueError, match="remote changed|different push endpoint"):
        ship_actions.cleanup(root, shipment)
    assert shipment.root.exists()
    for remote in (shipment.remote_url, str(other)):
        assert (
            ship_actions.remote_branch(root, remote, shipment.branch)
            == shipment.head_sha
        )


def test_cleanup_compare_and_delete_preserves_racing_local_ref(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree

    def concurrent_git(directory: Path, *arguments: str) -> str:
        output = git(directory, *arguments)
        if arguments[:2] == ("worktree", "remove"):
            assert shipment.merged_sha is not None
            git(
                root, "update-ref", f"refs/heads/{shipment.branch}", shipment.merged_sha
            )
        return output

    monkeypatch.setattr(ship_actions, "git", concurrent_git)
    with pytest.raises(ValueError, match="git"):
        ship_actions.cleanup(root, shipment)
    assert git(root, "rev-parse", shipment.branch).strip() == shipment.merged_sha


def test_cleanup_hook_cannot_recreate_python_cache_in_task(
    delivered_worktree: tuple[Path, Shipment],
) -> None:
    root, shipment = delivered_worktree
    hook = Path(git(root, "rev-parse", "--git-path", "hooks/pre-push").strip())
    hook = root / hook
    command = [
        sys.executable,
        "-X",
        f"pycache_prefix={shipment.root}/hook-cache",
        "-c",
        "import json",
    ]
    hook.write_text(
        "#!/usr/bin/env python3\nimport subprocess, sys\n"
        f"sys.exit(subprocess.call({command!r}))\n"
    )
    hook.chmod(0o755)
    ship_actions.cleanup(root, shipment)
    assert not shipment.root.exists()
    assert ship_actions.remote_branch(root, "origin", shipment.branch) is None


def test_ship_routes_refuse_wrong_plan_and_unselected_merge(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree
    verified = Mock(return_value=shipment)
    monkeypatch.setattr(ship_actions, "verify", verified)
    for plan, method, message in [
        ("../outside.md", "rebase", "inside its worktree"),
        ("PLAN.md", "squash", "rebase only"),
        ("PLAN.md", "merge", "rebase only"),
    ]:
        with pytest.raises(ValueError, match=message):
            ship_actions.run(
                root, plan, shipment.pr_url, "merge", str(shipment.root), method
            )
    verified.assert_not_called()


def test_ship_merge_matches_verified_head_and_checks_result(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, shipment = delivered_worktree
    verified = Mock(return_value=shipment)
    remote = Mock(return_value="Merged")
    monkeypatch.setattr(ship_actions, "verify", verified)
    monkeypatch.setattr(ship_actions, "gh", remote)
    assert (
        ship_actions.run(
            root, "PLAN.md", shipment.pr_url, "merge", str(shipment.root), "rebase"
        )
        == 0
    )
    assert verified.call_args_list[-1].args[-1] == "delivered"
    assert "--rebase" in remote.call_args.args
    assert remote.call_args.args[-2:] == ("--match-head-commit", shipment.head_sha)
    assert "--admin" not in remote.call_args.args
    assert "Review bypass" not in capsys.readouterr().out
    verified.side_effect = [replace(shipment, review_bypass=True), shipment]
    ship_actions.run(
        root, "PLAN.md", shipment.pr_url, "merge", str(shipment.root), "rebase"
    )
    assert remote.call_args.args[-3:] == (
        "--admin",
        "--match-head-commit",
        shipment.head_sha,
    )
    assert "Review bypass" in capsys.readouterr().out
    monkeypatch.setattr(
        ship_actions,
        "verify",
        Mock(return_value=replace(shipment, delivery_target="PR")),
    )
    remote.reset_mock()
    with pytest.raises(ValueError, match="not merging"):
        ship_actions.run(
            root, "PLAN.md", shipment.pr_url, "merge", str(shipment.root), "rebase"
        )
    remote.assert_not_called()


def test_ship_ready_prints_the_branch_rule_note_before_pass(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, shipment = delivered_worktree
    note = "Not checked: whether main requires build (gh query failed)."
    monkeypatch.setattr(
        ship_actions, "verify", Mock(return_value=replace(shipment, rule_note=note))
    )
    ship_actions.run(root, "PLAN.md", shipment.pr_url, "ready", None, None)
    lines = capsys.readouterr().out.splitlines()
    assert lines == [
        note,
        f"PASS ship ready: {shipment.pr_url} at {shipment.merged_sha}",
    ]


def test_ship_merge_reports_pending_delivery_after_merge_command(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree
    verified = Mock(
        side_effect=[
            shipment,
            ShippingError("required check is not successful: hard-eng"),
        ]
    )
    remote = Mock(return_value="Merged")
    monkeypatch.setattr(ship_actions, "verify", verified)
    monkeypatch.setattr(ship_actions, "gh", remote)

    with pytest.raises(
        ShippingError,
        match="Merge command succeeded; post-merge delivery verification is pending",
    ):
        ship_actions.run(
            root, "PLAN.md", shipment.pr_url, "merge", str(shipment.root), "rebase"
        )

    assert remote.called
    assert verified.call_args_list[-1].args[-1] == "delivered"


def test_ship_merge_reports_unfinished_base_ci_as_merged_not_failed(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree
    pending = PendingCheck("required check missing: hard-eng")
    monkeypatch.setattr(ship_actions, "verify", Mock(side_effect=[shipment, pending]))
    monkeypatch.setattr(ship_actions, "gh", Mock(return_value="Merged"))

    with pytest.raises(ShippingError, match="Merged; base-branch CI") as raised:
        ship_actions.run(
            root, "PLAN.md", shipment.pr_url, "merge", str(shipment.root), "rebase"
        )

    assert "failed" not in str(raised.value)
    assert "ship --stage delivered" in str(raised.value)


@pytest.mark.parametrize("with_submodule", [False, True])
def test_pre_push_snapshot_has_its_own_git_environment(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    shipping_policy: ShippingPolicy,
    with_submodule: bool,
) -> None:
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": shipping_policy})
    )
    git(tmp_path, "config", "user.name", "Hook Fixture")
    git(tmp_path, "config", "user.email", "hook@example.invalid")
    if with_submodule:
        module = tmp_path.parent / f"{tmp_path.name}-module"
        git(tmp_path, "init", "-q", str(module))
        git(module, "config", "user.name", "Hook Fixture")
        git(module, "config", "user.email", "hook@example.invalid")
        (module / "contract.txt").write_text("committed")
        git(module, "add", "contract.txt")
        git(module, "commit", "-qm", "module fixture")
        monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "file")
        git(tmp_path, "submodule", "add", "-q", module.as_uri(), "component")
        (module / "contract.txt").write_text("newer unpinned revision")
        commit(module, "unpublished module change")
    (tmp_path / ".hooks").mkdir()
    (tmp_path / ".hooks/hard-eng.py").write_text(
        "import os, subprocess\nfrom pathlib import Path\n"
        "actual = subprocess.check_output(['git', 'rev-parse', '--show-toplevel'], text=True).strip()\n"
        "assert Path(actual) == Path.cwd()\n"
        "assert os.environ['HE_HOOK_TEST'] == 'preserved'\n"
        "assert Path('.env').is_symlink() and Path('app/.env.local').is_symlink()\n"
        "assert Path('app/.env.local').resolve().parent.parent != Path.cwd().resolve()\n"
        "assert Path('app/page.txt').read_text() == 'committed'\n"
        "if Path('.gitmodules').exists():\n"
        "    assert Path('component/contract.txt').read_text() == 'committed'\n"
        "    assert subprocess.check_output(['git', '-C', 'component', 'rev-parse', '--is-shallow-repository'], text=True).strip() == 'true'\n"
    )
    (tmp_path / ".gitignore").write_text(".env*\n")
    (tmp_path / "app").mkdir()
    (tmp_path / "app/page.txt").write_text("committed")
    git(tmp_path, "add", ".")
    git(tmp_path, "commit", "-qm", "snapshot fixture")
    revision = git(tmp_path, "rev-parse", "HEAD").strip()
    (tmp_path / ".env").write_text("LOCAL_SETTING=1\n")
    (tmp_path / "app/.env.local").write_text("LOCAL_SETTING=2\n")
    (tmp_path / "app/page.txt").write_text("uncommitted")
    if with_submodule:
        (tmp_path / "component/contract.txt").write_text("local edits")
    monkeypatch.setenv("GIT_DIR", str(tmp_path / ".git"))
    monkeypatch.setenv("GIT_WORK_TREE", str(tmp_path))
    monkeypatch.setenv("HE_HOOK_TEST", "preserved")
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(f"refs/heads/task {revision} refs/heads/task {revision}\n"),
    )
    assert runner.pre_push() == 0
    assert len(ship_actions.worktrees(tmp_path)) == 1
    assert (tmp_path / ".env").read_text() == "LOCAL_SETTING=1\n"
    if with_submodule:
        assert (tmp_path / "component/contract.txt").read_text() == "local edits"


@pytest.mark.parametrize("missing_base", [False, True])
def test_initial_push_uses_current_remote_base_and_exact_revision(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    missing_base: bool,
) -> None:
    root = tmp_path
    bare = tmp_path.parent / f"{tmp_path.name}-origin.git"
    git(root, "init", "--bare", "-q", str(bare))
    git(root, "config", "user.name", "Hook Fixture")
    git(root, "config", "user.email", "hook@example.invalid")
    git(root, "branch", "-M", "main")
    hooks = root / ".hooks"
    hooks.mkdir()
    for source in hook_files():
        (hooks / source.name).write_bytes(source.read_bytes())
    config: dict[str, object] = {
        "packages": [],
        "shipping": shipping_policy,
        "shared": [
            {
                "name": "committed-check",
                "command": [
                    sys.executable,
                    "-c",
                    "from pathlib import Path; assert Path('task.txt').read_text() == 'committed'",
                ],
            }
        ],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    git(root, "add", ".")
    git(root, "commit", "-qm", "initial base")
    old_base = git(root, "rev-parse", "HEAD").strip()
    git(root, "remote", "add", "origin", str(bare))
    git(root, "push", "-q", "origin", "main")
    legacy = root / "features/legacy/PLAN.md"
    legacy.parent.mkdir(parents=True)
    legacy.write_text("TODO: preserved historical plan\n")
    git(root, "add", ".")
    git(root, "commit", "-qm", "historical plan on current remote base")
    git(root, "push", "-q", "origin", "main")
    git(root, "update-ref", "refs/remotes/origin/main", old_base)
    git(root, "switch", "-qc", "feature/initial")
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text() + "\nCurrent task changes the fixture text.\n")
    (root / "task.txt").write_text("committed")
    if missing_base:
        shipping_policy["base"] = "missing"
        (root / "hard-eng.gates.json").write_text(json.dumps(config))
    git(root, "add", ".")
    git(root, "commit", "-qm", "current completed task")
    revision = git(root, "rev-parse", "HEAD").strip()
    if not missing_base:
        from conftest import record_challenge

        record_challenge(root, revision, old_base)
    (root / "task.txt").write_text("uncommitted and must not be checked")
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(
            f"refs/heads/feature/initial {revision} refs/heads/feature/initial {'0' * 40}\n"
        ),
    )
    if missing_base:
        with pytest.raises(ValueError, match="git query failed"):
            runner.pre_push()
    else:
        assert runner.pre_push() == 0
    assert git(root, "rev-parse", "refs/remotes/origin/main").strip() == old_base
    assert len(ship_actions.worktrees(root)) == 1
    assert legacy.read_text() == "TODO: preserved historical plan\n"
    assert (root / "task.txt").read_text() == "uncommitted and must not be checked"


def test_pre_push_deletion_does_not_fetch_a_base(
    runner: ModuleType, shipping_policy: ShippingPolicy, monkeypatch: pytest.MonkeyPatch
) -> None:
    (runner.ROOT / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": shipping_policy})
    )
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(f"refs/heads/task {'0' * 40} refs/heads/task {'1' * 40}\n"),
    )
    query = Mock(
        side_effect=AssertionError("Deletion must not fetch or inspect a snapshot")
    )
    monkeypatch.setattr(ship_actions, "git", query)
    assert runner.pre_push() == 0
    query.assert_not_called()


class Reached(Exception):
    pass


def update_pull(*checks: dict[str, str]) -> str:
    pull = {
        "url": "https://github.com/fixture/project/pull/9",
        "title": "Update",
        "isCrossRepository": False,
    }
    return json.dumps([{**pull, "statusCheckRollup": list(checks)}])


def ship_with_marker(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
    newer: Mock,
    verified: bool = True,
) -> Mock:
    """Run ship with a newer upstream result; the run ends with `Reached` once it passes the freshness step."""
    root, shipment = delivered_worktree
    marker = root / ".hooks/hard-eng-source.json"
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(json.dumps({"revision": "a" * 40}))
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=verified))
    monkeypatch.setattr(update, "newer_revisions", newer)
    opened = replace(shipment, opened_at="2026-12-05T12:00:00Z")
    proof = Mock(return_value=(opened, False))
    monkeypatch.setattr(ship_actions, "stage_proof", proof)
    monkeypatch.setattr(ship_actions, "pass_review", Mock(side_effect=Reached))
    ship_actions.run(root, "PLAN.md", shipment.pr_url, stage, None, "rebase")
    return proof


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_with_a_release_after_the_pr_opened_prints_one_notice_and_goes_on(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stage: str,
) -> None:
    newer = Mock(return_value=("b" * 40, None))
    with pytest.raises(Reached):
        ship_with_marker(delivered_worktree, monkeypatch, stage, newer)
    notices = [
        line for line in capsys.readouterr().out.splitlines() if "b" * 12 in line
    ]
    assert len(notices) == 1
    assert "update-pr" in notices[0]
    assert newer.call_args.args[1] == "2026-12-05T12:00:00Z"


@pytest.mark.parametrize(
    ("answer", "instruction"),
    [
        ("[]", "run `python3 .hooks/hard-eng.py update-pr`"),
        (
            update_pull({"status": "COMPLETED", "conclusion": "FAILURE"}),
            "is failing: fix it first. Fix its checks on branch hard-eng/update in its own worktree",
        ),
        (
            update_pull({"status": "IN_PROGRESS", "conclusion": ""}),
            "merges once its checks pass: wait for them",
        ),
        ("merged", "rebase this branch on origin/main"),
    ],
    ids=["no-pr", "failing-pr", "pending-pr", "merged"],
)
@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_with_a_release_before_the_pr_opened_names_the_update_pr_step(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
    answer: str,
    instruction: str,
) -> None:
    root, _ = delivered_worktree
    if answer == "merged":
        marker = root / ".hooks/hard-eng-source.json"
        marker.parent.mkdir()
        marker.write_text(json.dumps({"revision": "b" * 40}))
        commit(root, "update landed")
        git(root, "push", "-q", "origin", "main")
        answer = "[]"
    monkeypatch.setattr(update_pr, "gh", Mock(return_value=answer))
    with pytest.raises(ValueError, match="freshness") as blocked:
        ship_with_marker(delivered_worktree, monkeypatch, stage, ("c" * 40, "b" * 40))
    assert instruction in str(blocked.value)
    assert "Shipping stays blocked" in str(blocked.value)
    assert "before this PR was opened" in str(blocked.value)


@pytest.mark.parametrize("stage", ["ready", "merge"])
def test_shipping_refuses_an_installed_revision_that_is_not_verified(
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
) -> None:
    with pytest.raises(ValueError, match="could not be verified"):
        ship_with_marker(
            delivered_worktree,
            monkeypatch,
            stage,
            Mock(return_value=(None, None)),
            verified=False,
        )


def test_a_newer_release_after_the_merge_makes_no_freshness_call_at_delivered_or_cleanup(
    delivered_worktree: tuple[Path, Shipment], monkeypatch: pytest.MonkeyPatch
) -> None:
    root, shipment = delivered_worktree
    marker = root / ".hooks/hard-eng-source.json"
    marker.parent.mkdir()
    marker.write_text(json.dumps({"revision": "a" * 40}))
    newer = Mock(return_value=("b" * 40, "b" * 40))
    monkeypatch.setattr(update, "newer_revisions", newer)
    monkeypatch.setattr(ship_actions, "verify", Mock(return_value=shipment))
    for stage, worktree in (("delivered", None), ("cleanup", str(shipment.root))):
        assert (
            ship_actions.run(root, "PLAN.md", shipment.pr_url, stage, worktree, None)
            == 0
        )
    assert not shipment.root.exists()
    newer.assert_not_called()


@pytest.mark.parametrize(
    ("origin", "warned", "scope"),
    [
        (
            "git@github.com:owner/repo.git",
            True,
            ["--without-dependents", "--related-tests"],
        ),
        ("https://github.com/owner/repo.git", False, ["--without-dependents"]),
        ("https://github.com/owner/repo.git", False, []),
    ],
)
def test_pre_push_keeps_the_passed_push_over_budget_or_after_mutation_fails(
    runner: ModuleType,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    origin: str,
    warned: bool,
    scope: list[str],
) -> None:
    checkout = runner.ROOT / "snapshot"
    (checkout / ".hooks").mkdir(parents=True)
    (checkout / ".hooks/hard-eng.py").write_text(" ".join(scope))

    def snapshot(*_args: object) -> nullcontext[Path]:
        return nullcontext(checkout)

    monkeypatch.setattr(ship_actions, "snapshot", snapshot)
    monkeypatch.setattr(
        ship_actions, "pushed_policy", Mock(return_value=shipping_policy)
    )
    shipping_policy["pre_push_seconds"] = 1.0
    (runner.ROOT / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": shipping_policy})
    )
    monkeypatch.setattr(
        "sys.stdin",
        StringIO(f"refs/heads/task {'1' * 40} refs/heads/task {'2' * 40}\n"),
    )
    clock = iter([0.0, 2.0, 182.0, 182.0, 182.0])
    monkeypatch.setattr(ship_actions.time, "monotonic", lambda: next(clock))
    monkeypatch.setattr(ship_actions, "git", Mock(return_value=origin))
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        Mock(return_value=subprocess.CompletedProcess([], 0, "")),
    )
    hard_eng = Mock(side_effect=[0, 1])
    monkeypatch.setattr(ship_actions, "run_hard_eng", hard_eng)
    assert runner.pre_push() == 0
    assert hard_eng.call_args_list[0].args[1] == ["check", "--base", "2" * 40, *scope]
    mutating = hard_eng.call_args_list[1].args[1]
    assert mutating == [
        "mutation",
        "--base",
        "2" * 40,
        "--in-place",
        "--seconds",
        "120.0",
    ]
    output = capsys.readouterr().out
    assert "checks passed in 2s, over the 1s pre_push_seconds budget" in output
    assert ("Switch to HTTPS" in output) is warned


def test_pre_push_skips_mutation_when_its_budget_is_zero(
    runner: ModuleType,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    checkout = runner.ROOT / "snapshot"
    (checkout / ".hooks").mkdir(parents=True)
    (checkout / ".hooks/hard-eng.py").write_text("")

    def snapshot(*_args: object) -> nullcontext[Path]:
        return nullcontext(checkout)

    monkeypatch.setattr(ship_actions, "snapshot", snapshot)
    monkeypatch.setattr(
        ship_actions, "pushed_policy", Mock(return_value=shipping_policy)
    )
    shipping_policy["pre_push_mutation_seconds"] = 0.0
    (runner.ROOT / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": shipping_policy})
    )
    monkeypatch.setattr(
        "sys.stdin",
        StringIO(f"refs/heads/task {'1' * 40} refs/heads/task {'2' * 40}\n"),
    )
    monkeypatch.setattr(
        ship_actions, "git", Mock(return_value="https://github.com/o/r.git")
    )
    monkeypatch.setattr(
        runner.subprocess,
        "run",
        Mock(return_value=subprocess.CompletedProcess([], 0, "")),
    )
    hard_eng = Mock(return_value=0)
    monkeypatch.setattr(ship_actions, "run_hard_eng", hard_eng)
    assert runner.pre_push() == 0
    assert [call.args[1][0] for call in hard_eng.call_args_list] == ["check"]


@pytest.mark.parametrize("signal_number", [signal.SIGTERM, signal.SIGHUP])
def test_interrupted_pre_push_removes_its_snapshot(
    tmp_path: Path, shipping_policy: ShippingPolicy, signal_number: int
) -> None:
    root, marker = tmp_path / "repo", tmp_path / "started"
    init(root)
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": shipping_policy}))
    (root / ".hooks").mkdir()
    stubborn = "import signal, time; signal.signal(signal.SIGTERM, signal.SIG_IGN); print(flush=True); time.sleep(60)"
    sleeper = f"import os, pathlib, subprocess, sys, time\ngate = subprocess.Popen([sys.executable, '-c', {stubborn!r}], stdout=subprocess.PIPE)\ngate.stdout.readline()\npathlib.Path(os.environ['MARKER']).write_text(f'{{gate.pid}} {{os.getcwd()}}')\ntime.sleep(60)\n"
    (root / ".hooks/hard-eng.py").write_text(sleeper)
    revision = commit(root, "slow check").strip()
    for source in hook_files():
        (root / ".hooks" / source.name).write_bytes(source.read_bytes())
    reset = "import os, signal, sys; signal.signal(signal.SIGHUP, signal.SIG_DFL); os.execv(sys.executable, [sys.executable, *sys.argv[1:]])"
    hook = subprocess.Popen(
        [sys.executable, "-c", reset, str(root / ".hooks/hard-eng.py"), "pre-push"],
        cwd=root,
        stdin=subprocess.PIPE,
        text=True,
        env={**os.environ, "MARKER": str(marker)},
    )
    assert hook.stdin is not None
    hook.stdin.write(f"refs/heads/task {revision} refs/heads/task {revision}\n")
    hook.stdin.close()
    deadline = time.monotonic() + 60
    while " " not in (marker.read_text() if marker.exists() else "") and (
        time.monotonic() < deadline
    ):
        time.sleep(0.1)
    child, checkout = marker.read_text().split(" ", 1)
    hook.send_signal(signal_number)
    assert hook.wait(timeout=30) != 0
    assert len(ship_actions.worktrees(root)) == 1
    assert not Path(checkout).parent.exists()
    # A killed orphan stays a zombie where the container's first process never reaps it.
    state = subprocess.run(
        ["ps", "-o", "stat=", "-p", child], check=False, capture_output=True, text=True
    )
    assert state.stdout.strip() in {"", "Z"}


def test_removed_snapshot_drops_only_its_xcode_build_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, derived = tmp_path / "repo", tmp_path / "DerivedData"
    init(root)
    (root / "README.md").write_text("fixture\n")
    revision = commit(root, "base").strip()
    monkeypatch.setattr(ship_actions, "DERIVED_DATA", derived)

    def cache(name: str, workspace: object) -> Path:
        (derived / name).mkdir(parents=True)
        (derived / name / "info.plist").write_bytes(
            plistlib.dumps({"WorkspacePath": workspace})
        )
        return derived / name

    environment = ship_actions.snapshot_environment(root)
    with ship_actions.snapshot(root, revision, environment) as checkout:
        inside = cache("Runner-inside", str(checkout / "ios/Runner.xcworkspace"))
        resolved = cache(
            "Runner-resolved", str(checkout.resolve() / "macos/Runner.xcworkspace")
        )
        outside = cache("Runner-outside", str(root / "ios/Runner.xcworkspace"))
        (derived / "Runner-broken").mkdir()
        (derived / "Runner-broken/info.plist").write_text("<plist")
    assert not inside.exists()
    assert not resolved.exists()
    assert outside.exists()
    assert (derived / "Runner-broken").exists()


@pytest.mark.parametrize("gate_passes", [True, False])
def test_first_push_to_an_empty_remote_checks_everything(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    gate_passes: bool,
) -> None:
    root = tmp_path
    shutil.copytree(
        SOURCE / ".hooks", root / ".hooks", ignore=shutil.ignore_patterns("__pycache__")
    )
    (root / ".gitignore").write_text("__pycache__/\n")
    config: dict[str, object] = {
        "packages": [],
        "shipping": shipping_policy,
        "shared": [
            {
                "name": "whole-project",
                "command": [
                    sys.executable,
                    "-c",
                    f"raise SystemExit({int(not gate_passes)})",
                ],
            }
        ],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    git(root, "config", "user.name", "Hook Fixture")
    git(root, "config", "user.email", "hook@example.invalid")
    git(root, "branch", "-M", "main")
    commit(root, "initial project")
    fetched, pushed = (
        tmp_path.parent / f"{tmp_path.name}-{name}.git" for name in ("fetch", "push")
    )
    for bare in (fetched, pushed):
        git(root, "init", "--bare", "-q", str(bare))
    git(root, "push", "-q", "--no-verify", str(fetched), "main:other")
    git(root, "remote", "add", "origin", str(fetched))
    git(root, "remote", "set-url", "--push", "origin", str(pushed))
    revision = git(root, "rev-parse", "HEAD").strip()
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(f"refs/heads/main {revision} refs/heads/main {'0' * 40}\n"),
    )
    assert (runner.pre_push() == 0) == gate_passes
    git(root, "push", "-q", "--no-verify", "origin", "main")
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(f"refs/heads/main {revision} refs/heads/main {revision}\n"),
    )
    with pytest.raises(ValueError, match="direct base updates are blocked"):
        runner.pre_push()


def test_pre_push_fails_when_a_gate_rewrites_a_pushed_file(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, remote = tmp_path, tmp_path.parent / f"{tmp_path.name}-rewrite.git"
    shutil.copytree(
        SOURCE / ".hooks", root / ".hooks", ignore=shutil.ignore_patterns("__pycache__")
    )
    (root / ".gitignore").write_text("__pycache__/\n")
    (root / "app.py").write_text("x  =  1\n")
    formatter = {
        "name": "format-in-place",
        "command": [
            sys.executable,
            "-c",
            "from pathlib import Path; Path('app.py').write_text('x = 1\\n')",
        ],
    }
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shipping": shipping_policy, "shared": [formatter]})
    )
    git(root, "config", "user.name", "Hook Fixture")
    git(root, "config", "user.email", "hook@example.invalid")
    git(root, "branch", "-M", "main")
    revision = commit(root, "unformatted file").strip()
    git(root, "init", "--bare", "-q", str(remote))
    git(root, "remote", "add", "origin", str(remote))
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(f"refs/heads/main {revision} refs/heads/main {'0' * 40}\n"),
    )
    assert runner.pre_push() == 1
    assert "a gate changed pushed files: app.py" in capsys.readouterr().out
    assert (root / "app.py").read_text() == "x  =  1\n"


def test_new_branch_behind_its_base_is_judged_on_its_own_changes(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root, remote = tmp_path, tmp_path.parent / f"{tmp_path.name}-behind.git"
    shutil.copytree(
        SOURCE / ".hooks", root / ".hooks", ignore=shutil.ignore_patterns("__pycache__")
    )
    (root / ".gitignore").write_text("__pycache__/\n")
    noop = {"name": "noop", "command": [sys.executable, "-c", "pass"]}
    gates: dict[str, object] = {
        "packages": [],
        "shipping": shipping_policy,
        "shared": [noop],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    plan = root / "PLAN.md"
    plan.write_text(completed_plan.replace("Status: Complete", "Status: Ready"))
    for key, value in (
        ("user.name", "Hook Fixture"),
        ("user.email", "hook@example.invalid"),
    ):
        git(root, "config", key, value)
    git(root, "branch", "-M", "main")
    branch_start = commit(root, "base with a Ready plan").strip()
    git(root, "init", "--bare", "-q", str(remote))
    git(root, "remote", "add", "origin", str(remote))
    git(root, "switch", "-qc", "feature")
    (root / "features/own").mkdir(parents=True)
    (root / "features/own/PLAN.md").write_text(completed_plan)
    (root / "app.py").write_text("print('own work')\n")
    revision = commit(root, "own work").strip()
    from conftest import record_challenge

    record_challenge(root, revision, branch_start)
    git(root, "switch", "-q", "main")
    plan.write_text(plan.read_text() + "\nThe base moved on.\n")
    commit(root, "base edit after branching")
    git(root, "push", "-q", "--no-verify", "origin", "main")
    git(root, "switch", "-q", "feature")
    monkeypatch.setattr(
        sys,
        "stdin",
        StringIO(f"refs/heads/feature {revision} refs/heads/feature {'0' * 40}\n"),
    )
    assert runner.pre_push() == 0


def pushed_branch(tmp_path: Path, name: str) -> tuple[Path, str]:
    """A project whose `main` is on the remote and whose branch `name` holds one pushed commit."""
    root = tmp_path / "project"
    init(root)
    (root / "app.dart").write_text("void main() {}\n")
    commit(root, "app")
    add_origin(root)
    git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-q", "-c", name)
    (root / "hooks.py").write_text("one = 1\n")
    tip = commit(root, "Update Hard Eng")
    git(root, "push", "-q", "origin", name)
    return root, tip


def update_after_landing(tmp_path: Path, merge_commit: bool) -> tuple[Path, str, str]:
    """The old tip of a landed update branch, and the product commit on `main` that a new update on the same branch name starts from."""
    root, stale = pushed_branch(tmp_path, "hard-eng/update")
    git(root, "switch", "-q", "main")
    if merge_commit:
        git(root, "merge", "-q", "--no-ff", "-m", "Merge", "hard-eng/update")
    else:
        (root / "hooks.py").write_text("one = 1\n")
        commit(root, "Update Hard Eng (rebase-merged)")
    (root / "app.dart").write_text("void main() => print(1);\n")
    merged = commit(root, "product work")
    git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-q", "-C", "hard-eng/update", "main")
    (root / "hooks.py").write_text("one = 2\n")
    commit(root, "Update Hard Eng")
    return root, stale, merged


UPDATE_REF = "refs/heads/hard-eng/update"


def test_push_base_ignores_a_merged_update_branch_left_on_the_remote(
    tmp_path: Path,
) -> None:
    """Diffing from the old tip would charge the update with main's product work."""
    root, stale, merged = update_after_landing(tmp_path, merge_commit=False)
    update = git(root, "rev-parse", "HEAD").strip()
    assert ship_actions.push_base(root, "main", UPDATE_REF, stale, update) == merged
    assert ship_actions.push_base(root, "main", UPDATE_REF, merged, update) == merged


def test_push_base_ignores_an_update_branch_that_landed_by_a_merge_commit(
    tmp_path: Path,
) -> None:
    """The old tip stays an ancestor after a merge commit, so diffing from it would charge the update with every task merged since."""
    root, stale, merged = update_after_landing(tmp_path, merge_commit=True)
    update = git(root, "rev-parse", "HEAD").strip()
    git(root, "merge-base", "--is-ancestor", stale, update)
    assert ship_actions.push_base(root, "main", UPDATE_REF, stale, update) == merged
    assert git(root, "diff", "--name-only", merged, update).split() == ["hooks.py"]


def test_push_base_of_a_branch_pushed_again_before_it_lands_is_its_remote_tip(
    tmp_path: Path,
) -> None:
    root, first = pushed_branch(tmp_path, "feature")
    git(root, "rev-parse", "--verify", "refs/remotes/origin/main")
    (root / "hooks.py").write_text("one = 2\n")
    second = commit(root, "second")
    assert (
        ship_actions.push_base(root, "main", "refs/heads/feature", first, second)
        == first
    )


def test_the_mutation_baseline_runs_every_gate_even_when_ci_owns_the_full_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def snapshot(*_: object) -> nullcontext[Path]:
        return nullcontext(tmp_path)

    monkeypatch.setattr(ship_actions, "snapshot_environment", Mock(return_value={}))
    monkeypatch.setattr(ship_actions, "snapshot", snapshot)
    monkeypatch.setattr(ship_actions, "git", Mock(return_value="1" * 40))
    hard_eng = Mock(return_value=0)
    monkeypatch.setattr(ship_actions, "run_hard_eng", hard_eng)
    assert ship_actions.mutate(tmp_path, "2" * 40, None, False, Mock()) == 0
    assert hard_eng.call_args_list[0].args[1] == ["check", "--base", "2" * 40, "--full"]
