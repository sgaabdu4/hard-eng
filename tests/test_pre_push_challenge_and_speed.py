"""Prove pre-push enforces challenge on big Complete-plan changes and eliminates O(N)/redundant push work."""

import json
import shutil
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import challenge
import change_size
import ci_setup
import gate_config
import gate_runner
import gitleaks_scan
import local_edits
import plans
import push_text
import pytest
import requirement_registry
import ship_actions
import tool_setup
import update
from conftest import commit, default_policy, git, init, record_challenge
from shipping import ShippingError, ShippingPolicy
from test_gate_speed import counted_git, started
from test_local_ui_proof import clear_ci, web_change_repo
from test_push_check import (
    CI_WORKFLOW,
    FILES_SCAN,
    HISTORY_SCAN,
    WORKFLOW_GATES,
    Pushed,
    new_branch_line,
    no_snapshot,
    project,
    push_input,
    recorded_runs,
    stub_snapshot,
    update_line,
)
from test_updates import select_release


def _complete_branch(
    tmp_path: Path,
    completed_plan: str,
    *,
    plan_text: str | None = None,
    base_plan: str | None = None,
    app_lines: str = "x = 1\n",
    add_file: bool = True,
) -> tuple[Path, str, str]:
    root = project(tmp_path, pre_push_mutation_seconds=0.0)
    (root / "existing.py").write_text("value = 1\n")
    if base_plan is not None:
        (root / "features/old").mkdir(parents=True, exist_ok=True)
        (root / "features/old/PLAN.md").write_text(base_plan)
    base = commit(root, "seed base").strip()
    git(root, "switch", "-qc", "feature")
    if plan_text is not None:
        (root / "features/task").mkdir(parents=True, exist_ok=True)
        (root / "features/task/PLAN.md").write_text(plan_text)
    if add_file:
        (root / "app.py").write_text(app_lines)
    revision = commit(root, "feature work").strip()
    return root, base, revision


@pytest.mark.parametrize("case", ["missing", "wrong-covers", "unanswered-findings"])
def test_pre_push_refuses_big_complete_change_before_spared_and_snapshot(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    case: str,
) -> None:
    root, base, revision = _complete_branch(
        tmp_path, completed_plan, plan_text=completed_plan
    )
    if case == "wrong-covers":
        record_challenge(root, revision, "0" * 40)
    elif case == "unanswered-findings":
        record_challenge(
            root,
            revision,
            base,
            outcome="findings",
            output_text="app.py:1 leaks handle\nVERDICT: findings\n",
        )
    spared = Mock(side_effect=AssertionError("spared must not run before challenge"))
    monkeypatch.setattr(ship_actions, "spared", spared)
    started_snap = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature", revision, base))
    expected = {
        "missing": "has no independent review",
        "wrong-covers": "does not cover the whole branch",
        "unanswered-findings": "app.py:1",
    }[case]
    with pytest.raises(ValueError, match=expected):
        ship_actions.pre_push(root)
    spared.assert_not_called()
    started_snap.assert_not_called()
    assert len(ship_actions.worktrees(root)) == 1


@pytest.mark.parametrize("case", ["clean", "declined-findings", "not-done"])
def test_pre_push_allows_valid_challenge_outcomes(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    case: str,
) -> None:
    plan_text = completed_plan
    if case == "declined-findings":
        plan_text += "\n- Review declined: app.py:1 leak :: closed by caller\n"
    root, base, revision = _complete_branch(
        tmp_path, completed_plan, plan_text=plan_text
    )
    if case == "clean":
        record_challenge(root, revision, base, outcome="clean")
    elif case == "declined-findings":
        record_challenge(
            root,
            revision,
            base,
            outcome="findings",
            output_text="app.py:1 leak\nVERDICT: findings\n",
        )
    else:
        record_challenge(
            root, revision, base, outcome="not done: codex is not installed"
        )
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", revision, base))
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()


@pytest.mark.parametrize(
    "case",
    [
        "draft-plan",
        "ready-plan",
        "in-progress-plan",
        "untouched-historical-complete",
        "reformatted-historical-complete",
        "deleted-complete-plan",
    ],
)
def test_pre_push_skips_challenge_for_wip_and_unedited_complete_plans(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    case: str,
) -> None:
    if case in {"draft-plan", "ready-plan", "in-progress-plan"}:
        status = {
            "draft-plan": "Draft",
            "ready-plan": "Ready",
            "in-progress-plan": "In Progress",
        }[case]
        root, base, revision = _complete_branch(
            tmp_path,
            completed_plan,
            plan_text=completed_plan.replace("Status: Complete", f"Status: {status}"),
        )
    else:
        root, base, revision = _complete_branch(
            tmp_path, completed_plan, base_plan=completed_plan, add_file=True
        )
        old_plan = root / "features/old/PLAN.md"
        if case == "reformatted-historical-complete":
            old_plan.write_text(completed_plan.replace("\n", "\n\n"))
            revision = commit(root, f"handle {case}").strip()
        elif case == "deleted-complete-plan":
            old_plan.unlink()
            revision = commit(root, f"handle {case}").strip()
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", revision, base))
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()


@pytest.mark.parametrize("case", ["small", "docs-only"])
def test_pre_push_skips_challenge_for_small_and_docs_only_changes(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    case: str,
) -> None:
    root, base, _ = _complete_branch(
        tmp_path, completed_plan, plan_text=completed_plan, add_file=False
    )
    if case == "small":
        (root / "existing.py").write_text("value = 2\n")
    else:
        (root / "README.md").write_text("# Docs\n")
    revision = commit(root, f"make {case} edit").strip()
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", revision, base))
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()


@pytest.mark.parametrize(
    ("revision", "target", "base_branch", "base"),
    [
        ("0" * 40, "refs/heads/feature", "main", "1" * 40),
        ("a" * 40, "refs/tags/v1.0", "main", "1" * 40),
        ("a" * 40, "refs/heads/hard-eng/update", "main", "1" * 40),
        ("a" * 40, "refs/heads/main", "develop", "1" * 40),
        ("a" * 40, "refs/heads/master", "develop", "1" * 40),
        ("a" * 40, "refs/heads/develop", "main", "1" * 40),
        ("a" * 40, "refs/heads/release", "release", "1" * 40),
        ("a" * 40, "refs/heads/feature", "main", None),
    ],
)
def test_enforce_push_challenge_excludes_refs_and_empty_remote_with_zero_git_calls(
    tmp_path: Path,
    revision: str,
    target: str,
    base_branch: str,
    base: str | None,
) -> None:
    policy = default_policy()
    policy["base"] = base_branch
    with counted_git() as starts:
        challenge.enforce_push_challenge(tmp_path, revision, target, policy, base)
    assert starts == []


def test_pre_push_reads_pushed_revision_not_working_tree_or_head(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root, base, revision = _complete_branch(
        tmp_path, completed_plan, plan_text=completed_plan
    )
    record_challenge(
        root,
        revision,
        base,
        outcome="findings",
        output_text="app.py:1 leak\nVERDICT: findings\n",
    )
    plan_file = root / "features/task/PLAN.md"
    # Uncommitted decline and uncommitted Draft status must never bypass challenge.
    plan_file.write_text(
        completed_plan.replace("Status: Complete", "Status: Draft")
        + "\n- Review declined: app.py:1 leak :: uncommitted excuse\n"
    )
    started_snap = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature", revision, base))
    with pytest.raises(ValueError, match="app.py:1"):
        ship_actions.pre_push(root)
    started_snap.assert_not_called()

    # Commit the decline on feature, then switch HEAD back to main (non-HEAD push).
    plan_file.write_text(
        completed_plan + "\n- Review declined: app.py:1 leak :: closed by caller\n"
    )
    answered_rev = commit(root, "record decline").strip()
    record_challenge(
        root,
        answered_rev,
        base,
        outcome="findings",
        output_text="app.py:1 leak\nVERDICT: findings\n",
    )
    git(root, "switch", "-q", "main")
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", answered_rev, base))
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()

    # Non-HEAD push of a commit without a challenge record is still refused while on main.
    git(root, "switch", "-q", "feature")
    (root / "app.py").write_text("x = 2\n")
    unreviewed = commit(root, "more work").strip()
    git(root, "switch", "-q", "main")
    started_snap = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature", unreviewed, base))
    with pytest.raises(ValueError, match="has no independent review"):
        ship_actions.pre_push(root)
    started_snap.assert_not_called()


def _web_push(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> tuple[Path, str, str]:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path, design="# Design\n\n## Overview\nNavy primary.\n")
    (root / "features/task").mkdir(parents=True)
    shutil.copy(root / "PLAN.md", root / "features/task/PLAN.md")
    (root / "src/Panel.tsx").write_text(
        "".join(f"export const Panel{n} = () => <p>{n}</p>;\n" for n in range(30))
    )
    revision = commit(root, "add the task plan").strip()
    base = git(root, "rev-parse", "main").strip()
    no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature/shipping", revision, base))
    return root, base, revision


def test_pre_push_lists_missing_review_and_look_records_in_one_refusal(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, _ = _web_push(tmp_path, monkeypatch)
    with pytest.raises(ValueError) as refusal:
        ship_actions.pre_push(root)
    assert "has no independent review" in str(refusal.value)
    assert "UI evidence" in str(refusal.value)


def test_pre_push_names_only_the_review_when_the_tree_is_dirty(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, _ = _web_push(tmp_path, monkeypatch)
    (root / "scratch.txt").write_text("uncommitted\n")
    with pytest.raises(ValueError) as refusal:
        ship_actions.pre_push(root)
    assert "has no independent review" in str(refusal.value)
    assert "UI evidence" not in str(refusal.value)


def test_package_in_submodule_is_o1_without_ls_tree(tmp_path: Path) -> None:
    root = tmp_path / "repo"
    init(root)

    def write_gates(packages: list[dict[str, object]]) -> str:
        (root / "hard-eng.gates.json").write_text(
            json.dumps({"packages": packages, "shared": []})
        )
        return commit(root, "gates").strip()

    # Root-only package: 0 ls-tree, 0 cat-file, 0 config calls.
    rev_root = write_gates([{"path": ".", "checks": []}])
    with counted_git() as starts:
        assert push_text.package_in_submodule(root, rev_root) is False
    assert started(starts, "ls-tree") == 0
    assert started(starts, "cat-file") == 0
    assert started(starts, "config") == 0

    # Nested package, no .gitmodules: 0 ls-tree, 1 cat-file, 0 config calls.
    rev_no_mod = write_gates([{"path": "apps/web", "checks": []}])
    with counted_git() as starts:
        assert push_text.package_in_submodule(root, rev_no_mod) is False
    assert started(starts, "ls-tree") == 0
    assert started(starts, "cat-file") == 1
    assert started(starts, "config") == 0

    # Valid .gitmodules with component submodule.
    (root / ".gitmodules").write_text(
        '[submodule "comp"]\n\tpath = component\n\turl = https://example.test/c\n'
    )
    rev_miss = write_gates([{"path": "apps/web", "checks": []}])
    rev_hit = write_gates([{"path": "component/pkg", "checks": []}])
    rev_parent = write_gates([{"path": "apps/../other", "checks": []}])
    with counted_git() as starts:
        assert push_text.package_in_submodule(root, rev_miss) is False
        assert push_text.package_in_submodule(root, rev_hit) is True
        assert push_text.package_in_submodule(root, rev_parent) is True
    assert started(starts, "ls-tree") == 0

    # Empty .gitmodules (no .path entries) returns False.
    (root / ".gitmodules").write_text("# comment only\n")
    rev_empty = write_gates([{"path": "apps/web", "checks": []}])
    assert push_text.package_in_submodule(root, rev_empty) is False

    # Malformed .gitmodules fails closed to True.
    (root / ".gitmodules").write_text('[submodule "broken\n')
    rev_bad = write_gates([{"path": "apps/web", "checks": []}])
    assert push_text.package_in_submodule(root, rev_bad) is True


def test_remote_base_caches_and_minimizes_network_round_trips(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    shipping_policy["pre_push_checks"] = "ci"
    shipping_policy["pre_push_mutation_seconds"] = 0.0
    monkeypatch.delenv("CI", raising=False)
    pushed = Pushed(
        runner,
        tmp_path,
        shipping_policy,
        [HISTORY_SCAN, *WORKFLOW_GATES],
        CI_WORKFLOW,
    )
    revision = pushed.task("new branch work")
    recorded_runs(monkeypatch)
    with counted_git() as starts:
        assert pushed.push(monkeypatch, revision) == 0
    assert started(starts, "ls-remote") == 1, starts
    assert started(starts, "fetch") == 0, starts

    # A remote commit missing from the local object store still fetches once.
    peer = tmp_path.parent / f"{tmp_path.name}-peer"
    git(tmp_path.parent, "clone", "-q", "-b", "main", str(pushed.bare), str(peer))
    git(peer, "config", "user.name", "Peer")
    git(peer, "config", "user.email", "peer@example.invalid")
    (peer / "remote-only.txt").write_text("from peer\n")
    remote_tip = commit(peer, "peer commit").strip()
    git(peer, "push", "-q", "origin", "main")
    with counted_git() as starts:
        assert ship_actions.remote_base(pushed.root, "main") == remote_tip
    assert started(starts, "ls-remote") == 1, starts
    assert started(starts, "fetch") == 1, starts


def _ci_secret_repo(
    tmp_path: Path,
    *,
    scan_git_history: bool = True,
    history_command: list[str] | None = None,
    with_workflow: bool = True,
    with_files_scan: bool = True,
    with_workflow_gates: bool = True,
    packages: list[dict[str, object]] | None = None,
) -> tuple[Path, str]:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = tmp_path / "repo"
    init(root)
    git(root, "branch", "-M", "main")
    policy = default_policy()
    policy["pre_push_checks"] = "ci"
    gate_entry = dict(HISTORY_SCAN)
    if history_command is not None:
        gate_entry["command"] = history_command
    shared: list[dict[str, object]] = [gate_entry]
    if with_files_scan:
        shared.append(dict(FILES_SCAN))
    if with_workflow and with_workflow_gates:
        shared.extend(dict(item) for item in WORKFLOW_GATES)
    config: dict[str, object] = {
        "packages": packages or [],
        "shipping": policy,
        "shared": shared,
    }
    if not scan_git_history:
        config["scan_git_history"] = False
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    if with_workflow:
        _write_files(root, CI_WORKFLOW)
    base = commit(root, "base").strip()
    (root / "change.py").write_text("value = 1\n")
    commit(root, "change")
    return root, base


@pytest.mark.parametrize(("ci_env", "expected_offline"), [("", True), ("true", False)])
def test_commit_secret_scan_skips_load_groups_and_uses_offline_outside_ci(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    ci_env: str,
    expected_offline: bool,
) -> None:
    root, base = _ci_secret_repo(tmp_path)
    monkeypatch.setenv("CI", ci_env) if ci_env else monkeypatch.delenv(
        "CI", raising=False
    )
    bad = Mock(side_effect=AssertionError("load_groups must not run"))
    monkeypatch.setattr(gate_config, "load_groups", bad)
    batch = Mock()
    monkeypatch.setattr(tool_setup, "provision_batch", batch)
    ran: list[list[gate_config.Group]] = []

    def fake_run(groups: list[gate_config.Group], _t: float, _b: None) -> bool:
        ran.append(groups)
        return False

    monkeypatch.setattr(gate_runner, "run_gates", fake_run)
    assert gitleaks_scan.commit_secret_scan(root, base, 60.0) == 0
    batch.assert_called_once()
    assert batch.call_args.kwargs == {"offline": expected_offline}
    assert len(ran) == 1 and len(ran[0]) == 1
    assert f"--log-opts={base}..HEAD" in ran[0][0]["checks"][0]["command"]
    two_arg = Mock()
    monkeypatch.setattr(tool_setup, "provision_batch", two_arg)
    tool_setup.provision_tools(root, ran[0], 60.0)
    two_arg.assert_called_once()
    assert two_arg.call_args.kwargs == {}


def test_secret_history_groups_preserves_security_refusals(tmp_path: Path) -> None:
    root_off, base_off = _ci_secret_repo(tmp_path / "off", scan_git_history=False)
    with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
        gitleaks_scan.secret_history_groups(root_off, base_off)

    bad_cmd = ["gitleaks", "git", ".", "--log-opts=HEAD~1..HEAD", "--report-path", "g"]
    root_cmd, base_cmd = _ci_secret_repo(tmp_path / "cmd", history_command=bad_cmd)
    with pytest.raises(ValueError, match="--log-opts=--all"):
        gitleaks_scan.secret_history_groups(root_cmd, base_cmd)

    root_wf, base_wf = _ci_secret_repo(tmp_path / "wf", with_workflow=False)
    with pytest.raises(ShippingError, match="workflow"):
        gitleaks_scan.secret_history_groups(root_wf, base_wf)

    root_sc, base_sc = _ci_secret_repo(tmp_path / "sc")
    for role, bad in (
        ("lint", ["env", "SHELLCHECK_OPTS=--severity=error", "shellcheck", "setup.sh"]),
        ("dead-code", ["vulture", ".", "--min-confidence", "100"]),
        ("declarations", ["deptry", ".", "--ignore", "DEP001"]),
        ("declarations", ["deptry", ".", "--extend-exclude", "[unclosed"]),
    ):
        cfg = json.loads((root_sc / "hard-eng.gates.json").read_text())
        cfg["shared"] = [g for g in cfg["shared"] if g.get("name") != "bad"]
        cfg["shared"].append({"name": "bad", "role": role, "command": bad})
        (root_sc / "hard-eng.gates.json").write_text(json.dumps(cfg))
        with pytest.raises(ValueError, match="HE-NO-SWITCH-OFF"):
            gitleaks_scan.secret_history_groups(root_sc, base_sc)


def test_adr_checks_skip_full_tree_scans_when_no_adr_exists(tmp_path: Path) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "src").mkdir()
    (root / "src/app.py").write_text("x = 1\n")
    base = commit(root, "base").strip()
    (root / "src/app.py").write_text("x = 2\n")
    commit(root, "edit")
    with counted_git() as starts:
        assert plans.accepted_decisions(root) == []
    assert starts == []
    with counted_git() as starts:
        plans.validate_decisions(root, base)
    assert started(starts, "ls-tree") == 0, starts
    assert started(starts, "ls-files", "-s") == 0, starts

    # Invalid newly added ADR without Applies to: is still refused.
    (root / "docs/adr").mkdir(parents=True)
    (root / "docs/adr/0001-bad.md").write_text("# Bad\n\nStatus: Accepted\n")
    with pytest.raises(ValueError, match="HE-ADR-SCOPE"):
        plans.validate_decisions(root, base)

    # Valid Accepted ADR still catches removing the last file under its prefix.
    (root / "docs/adr/0001-bad.md").write_text(
        "# Scope\n\nStatus: Accepted\nApplies to: `src/`\n\n## Decision\nKeep src.\n"
    )
    with counted_git() as starts:
        assert len(plans.accepted_decisions(root)) == 1
    assert started(starts, "ls-files", "docs/adr") == 1, starts
    (root / "src/app.py").unlink()
    with pytest.raises(ValueError, match="removes the last file under src/"):
        plans.validate_decisions(root, base)


def test_requirement_registry_runs_one_git_grep_and_lists_only_markdown(
    tmp_path: Path,
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "docs").mkdir()
    req_id = "REQ" + "-PUSH-CHECK"
    definition = (
        "Every pushed revision must pass the configured check before merging to main."
    )
    (root / "docs/requirements.md").write_text(
        f"## {req_id} — Push check\n\nProof: check\n{definition}\n"
    )
    (root / "src").mkdir()
    (root / "src/gate.py").write_text(f"RULE = '{req_id}'\n")
    (root / "tests").mkdir()
    (root / "tests/test_gate.py").write_text(
        f'def test_push_check() -> None:\n    """{req_id}."""\n    assert True\n'
    )
    commit(root, "requirements")
    with counted_git() as starts:
        requirement_registry.validate_requirements(root)
    assert started(starts, "grep") == 1, starts
    assert started(starts, "ls-files", ":(icase)*.md") == 1, starts
    assert started(starts, "ls-files", "-s") == 0, starts

    # Copying the requirement prose into another markdown file is still caught.
    (root / "docs/notes.md").write_text(f"# Notes\n\n{definition}\n")
    with pytest.raises(ValueError, match=f"docs/notes.md copies {req_id}"):
        requirement_registry.validate_requirements(root)


def test_scan_only_snapshot_skips_drop_derived_data(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("fixture\n")
    revision = commit(root, "base").strip()
    dropped = Mock()
    monkeypatch.setattr(ship_actions, "drop_derived_data", dropped)
    env = ship_actions.snapshot_environment(root)
    with ship_actions.snapshot(root, revision, env.copy(), prepare=False):
        pass
    dropped.assert_not_called()
    with ship_actions.snapshot(root, revision, env.copy(), prepare=True):
        pass
    dropped.assert_called_once()


def test_multi_ref_push_hoists_warn_ssh_and_snapshot_environment(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path)
    base = git(root, "rev-parse", "HEAD").strip()
    (root / "a.txt").write_text("a")
    rev_a = commit(root, "a").strip()
    (root / "b.txt").write_text("b")
    rev_b = commit(root, "b").strip()
    stub_snapshot(monkeypatch, tmp_path)
    warn = Mock()
    env = Mock(return_value={})
    monkeypatch.setattr(ship_actions, "warn_ssh", warn)
    monkeypatch.setattr(ship_actions, "snapshot_environment", env)
    push_input(
        monkeypatch,
        new_branch_line("one", rev_a),
        update_line("two", rev_b, base),
    )
    monkeypatch.setattr(ship_actions, "remote_base", Mock(return_value=base))
    assert ship_actions.pre_push(root) == 0
    warn.assert_called_once()
    env.assert_called_once()


def test_commit_secrets_check_command_keeps_references_and_listings_active(
    runner: ModuleType,
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from argparse import Namespace

    from project_files import KEPT

    root, base = _ci_secret_repo(tmp_path)
    git(root, "switch", "-qc", "work")
    (root / "PLAN.md").write_text(completed_plan)
    (root / "change.py").write_text("value = 2\n")
    commit(root, "work")
    seen_active: list[tuple[bool, bool]] = []

    def fake_scan(_root: Path, _base: str | None, _timeout: float) -> int:
        seen_active.append(("references" in KEPT, "listings" in KEPT))
        return 0

    monkeypatch.setattr(runner, "ROOT", root)
    monkeypatch.setattr(gitleaks_scan, "commit_secret_scan", fake_scan)
    code = runner.check_command(Namespace(commit_secrets=True, base=base, shard=None))
    assert code == 0
    assert seen_active == [(True, True)]
    assert "references" not in KEPT and "listings" not in KEPT


def test_pre_push_enforces_challenge_on_single_branch_clone_using_fallback_base(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root, release_base, first_rev = _complete_branch(
        tmp_path, completed_plan, plan_text=completed_plan
    )
    bare = tmp_path / "origin.git"
    git(root, "init", "--bare", "-q", str(bare))
    git(root, "remote", "add", "origin", str(bare))
    git(root, "push", "-q", "origin", "main", "feature")
    # Simulate a single-branch clone with no local main or origin/main ref.
    git(root, "branch", "-D", "main")
    git(root, "update-ref", "-d", "refs/remotes/origin/main")
    # Second commit touches only app.py, not the already-pushed Complete PLAN.md.
    (root / "app.py").write_text("x = 2\n")
    second_rev = commit(root, "follow-up edit").strip()
    assert challenge.branch_point(root, second_rev, "main") is None
    started_snap = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature", second_rev, first_rev))
    with pytest.raises(ValueError, match="has no independent review"):
        ship_actions.pre_push(root)
    started_snap.assert_not_called()
    record_challenge(root, second_rev, release_base, outcome="clean")
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", second_rev, first_rev))
    assert ship_actions.pre_push(root) == 0
    hard_eng.assert_called_once()


def test_secret_history_groups_keeps_non_root_package_history_gate_on_all(
    tmp_path: Path,
) -> None:
    sub_gate: dict[str, object] = {
        "name": "sub-secrets-history",
        "role": "secrets-history",
        "command": [
            *("gitleaks", "git", ".", "--redact=100", "--no-banner"),
            "--log-opts=--all",
            *("--report-format", "sarif"),
            *("--report-path", "coverage/sub-gitleaks-history.sarif"),
        ],
        "report": {"type": "gitleaks", "path": "coverage/sub-gitleaks-history.sarif"},
    }
    root, base = _ci_secret_repo(
        tmp_path, packages=[{"path": "packages/sub", "checks": [sub_gate]}]
    )
    sub_dir = root / "packages/sub"
    sub_dir.mkdir(parents=True)
    (sub_dir / "README.md").write_text("sub\n")
    groups = gitleaks_scan.secret_history_groups(root, base)
    by_path = {group["path"]: group["checks"][0]["command"] for group in groups}
    assert f"--log-opts={base}..HEAD" in by_path["."]
    assert "--log-opts=--all" in by_path["packages/sub"]
    assert f"--log-opts={base}..HEAD" not in by_path["packages/sub"]


def test_secret_history_groups_refuses_missing_required_shared_roles(
    tmp_path: Path,
) -> None:
    root_no_files, base_no_files = _ci_secret_repo(
        tmp_path / "no-files",
        with_files_scan=False,
        packages=[{"path": ".", "checks": []}],
    )
    with pytest.raises(ValueError, match="missing mandatory checks: secrets-files"):
        gitleaks_scan.secret_history_groups(root_no_files, base_no_files)
    with pytest.raises(ValueError, match="missing mandatory checks: secrets-files"):
        gitleaks_scan.commit_secret_scan(root_no_files, base_no_files, 60.0)

    # Empty packages list with a real project manifest still requires secrets-files.
    root_manifest, base_manifest = _ci_secret_repo(
        tmp_path / "manifest", with_files_scan=False
    )
    (root_manifest / "pyproject.toml").write_text('[project]\nname = "app"\n')
    with pytest.raises(ValueError, match="missing mandatory checks: secrets-files"):
        gitleaks_scan.secret_history_groups(root_manifest, base_manifest)

    root_no_wf_gates, base_no_wf_gates = _ci_secret_repo(
        tmp_path / "no-wf-gates", with_workflow_gates=False
    )
    with pytest.raises(ValueError, match="missing mandatory checks:"):
        gitleaks_scan.secret_history_groups(root_no_wf_gates, base_no_wf_gates)


def test_secret_history_groups_allows_docs_only_repo_without_secrets_files(
    tmp_path: Path,
) -> None:
    root, base = _ci_secret_repo(tmp_path / "docs-only", with_files_scan=False)
    groups = gitleaks_scan.secret_history_groups(root, base)
    assert len(groups) == 1
    assert groups[0]["path"] == "."
    assert f"--log-opts={base}..HEAD" in groups[0]["checks"][0]["command"]


def test_size_verdict_revision_update_written_handles_non_head_and_dirty_tree(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    point = git(target, "rev-parse", "HEAD").strip()
    git(target, "update-ref", "refs/heads/main", point)
    git(target, "switch", "-qc", "feature")
    select_release(source, monkeypatch)
    update.update(target)
    rev = git(target, "rev-parse", "HEAD").strip()
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    expected = (True, "only files the verified Hard Eng update wrote")
    assert change_size.size_verdict(target, revision=rev, point=point) == expected

    # Dirty working-tree edits to installer-owned files do not change rev's verdict.
    hook = target / ".hooks/hard-eng.py"
    marker = target / ".hooks/hard-eng-source.json"
    clean_hook, clean_marker = hook.read_text(), marker.read_text()
    hook.write_text("# uncommitted tamper\n")
    marker.write_text('{"revision": "0"}\n')
    assert change_size.size_verdict(target, revision=rev, point=point) == expected
    hook.write_text(clean_hook)
    marker.write_text(clean_marker)

    # Pushing rev while checked out on main (non-HEAD) keeps the exact same exemption.
    git(target, "switch", "-q", "main")
    assert change_size.size_verdict(target, revision=rev, point=point) == expected

    # Tampering in a commit cannot be hidden by reverting the working tree to clean.
    git(target, "switch", "-q", "feature")
    hook.write_text(clean_hook + "\n# committed tamper\n")
    tampered_rev = commit(target, "tamper with hook").strip()
    hook.write_text(clean_hook)
    assert (
        change_size.size_verdict(target, revision=tampered_rev, point=point)[0] is False
    )


def _write_files(root: Path, files: dict[str, str] | None) -> None:
    for rel, body in (files or {}).items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(body)


def _update_branch_with_shipping(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    *,
    seed_files: dict[str, str] | None = None,
) -> tuple[Path, str]:
    source, target, _ = release
    gates = json.loads((target / "hard-eng.gates.json").read_text())
    gates["shipping"] = default_policy()
    (target / "hard-eng.gates.json").write_text(json.dumps(gates))
    _write_files(target, seed_files)
    point = commit(target, "add shipping policy").strip()
    git(target, "update-ref", "refs/heads/main", point)
    git(target, "switch", "-qc", "feature")
    select_release(source, monkeypatch)
    update.update(target)
    return target, point


def _refuse_complete_beside_update(
    release: tuple[Path, Path, str],
    completed_plan: str,
    edits: dict[str, str],
    monkeypatch: pytest.MonkeyPatch,
    *,
    seed_files: dict[str, str] | None = None,
    max_grep: int = 0,
) -> tuple[Path, str, str]:
    target, point = _update_branch_with_shipping(
        release, monkeypatch, seed_files=seed_files
    )
    _write_files(target, {"features/task/PLAN.md": completed_plan, **edits})
    rev = commit(target, "change files beside update").strip()
    started_snap = no_snapshot(monkeypatch)
    push_input(monkeypatch, update_line("feature", rev, point))
    with (
        counted_git() as starts,
        pytest.raises(ValueError, match="has no independent review"),
    ):
        ship_actions.pre_push(target)
    started_snap.assert_not_called()
    assert started(starts, "worktree", "add") == 0, starts
    assert started(starts, "show") == 0, starts
    assert started(starts, "grep") <= max_grep, starts
    return target, point, rev


def test_big_complete_change_beside_update_refuses_with_zero_worktree_calls(
    release: tuple[Path, Path, str],
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    target, point, rev = _refuse_complete_beside_update(
        release, completed_plan, {"app.py": "value = 1\n"}, monkeypatch
    )

    # A clean challenge record covering point short-circuits before diff or size_verdict.
    record_challenge(target, rev, point, outcome="clean")
    with counted_git() as starts:
        challenge.enforce_push_challenge(
            target, rev, "refs/heads/feature", default_policy(), point
        )
    assert started(starts, "diff") == 0, starts
    assert started(starts, "worktree") == 0, starts


def test_pre_push_refuses_shallow_clone_missing_base_history(
    tmp_path: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    seed, release_base, first_rev = _complete_branch(
        tmp_path, completed_plan, plan_text=completed_plan
    )
    bare = tmp_path / "origin.git"
    git(seed, "init", "--bare", "-q", str(bare))
    git(seed, "remote", "add", "origin", str(bare))
    git(seed, "push", "-q", "origin", "main", "feature")
    shallow = tmp_path / "shallow"
    clone_args = ("clone", "--depth=1", "--single-branch", "-b", "feature")
    git(tmp_path, *clone_args, bare.as_uri(), str(shallow))
    assert git(shallow, "rev-parse", "--is-shallow-repository").strip() == "true"
    git(shallow, "config", "user.email", "test@example.com")
    git(shallow, "config", "user.name", "Test")
    (shallow / "app.py").write_text("x = 2\n")
    follow_rev = commit(shallow, "shallow follow-up").strip()
    shallow_err = (
        r"shallow clone.*git fetch --unshallow.*"
        r"git fetch origin main:refs/remotes/origin/main"
    )
    started_snap = no_snapshot(monkeypatch)
    for covers in (None, first_rev):
        if covers is not None:
            record_challenge(shallow, follow_rev, covers, outcome="clean")
        push_input(monkeypatch, update_line("feature", follow_rev, first_rev))
        with pytest.raises(ValueError, match=shallow_err):
            ship_actions.pre_push(shallow)
    started_snap.assert_not_called()
    # Running the two suggested commands restores base history; single-commit coverage still fails.
    git(shallow, "fetch", "--unshallow", "-q")
    git(shallow, "fetch", "-q", "origin", "main:refs/remotes/origin/main")
    push_input(monkeypatch, update_line("feature", follow_rev, first_rev))
    with pytest.raises(ValueError, match="does not cover the whole branch"):
        ship_actions.pre_push(shallow)
    record_challenge(shallow, follow_rev, release_base, outcome="clean")
    hard_eng = stub_snapshot(monkeypatch, tmp_path)
    push_input(monkeypatch, update_line("feature", follow_rev, first_rev))
    assert ship_actions.pre_push(shallow) == 0
    hard_eng.assert_called_once()


def test_verified_update_touching_included_dart_yaml_stays_small(
    release: tuple[Path, Path, str],
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    dart_yaml = "app/test/support/shared_test_options.yaml"
    wf_mig = ".github/workflows/ci.yml"
    seed = {
        dart_yaml: "plugins:\n  flutter_skill_lints: ^1.0.0\n",
        wf_mig: "env:\n  MISE_DATA_DIR: ${{ runner.temp }}/hard-eng-tools/mise\n",
        **MCP,
    }
    target, point = _update_branch_with_shipping(release, monkeypatch, seed_files=seed)
    assert not (target / ".github/mcp.json").exists()
    edits = {
        dart_yaml: "plugins:\n  flutter_skill_lints: ^2.0.0\n",
        wf_mig: "env:\n  MISE_DATA_DIR: /opt/cache/mise\n",
        "apps/web/.semgrepignore": "dist/\n",
        "features/task/PLAN.md": completed_plan,
    }
    _write_files(target, edits)
    rev = commit(target, "update dart yaml, workflow marker, mcp, pkg ignore").strip()
    assert not local_edits.maybe_setup_written(dart_yaml, "M")
    assert local_edits.maybe_setup_written(dart_yaml, "M", has_dart=True)
    cases = [
        (".github/mcp.json", "D", True),
        ("apps/web/.semgrepignore", "A", True),
        ("app/analysis_options.yaml", "A", True),
        ("app/pubspec.yaml", "A", True),
        (WF, "A", False),
        (WF, "M", True),
        (K8S, "A", False),
        (K8S, "M", False),
    ]
    assert all(local_edits.maybe_setup_written(p, k) is w for p, k, w in cases)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    real_sw = ci_setup.setup_written
    setup_paths = {dart_yaml, wf_mig, "apps/web/.semgrepignore"}

    def _sw(r: Path, b: str, n: set[str], s: tuple[Path, Path]) -> set[str]:
        return real_sw(r, b, n, s) | (setup_paths & n)

    monkeypatch.setattr(ci_setup, "setup_written", _sw)
    pkgs: dict[str, gate_config.Group] = {
        "app": {"path": "app", "language": "dart", "checks": []}
    }
    assert change_size.size_verdict(target, revision=rev, point=point, packages=pkgs)[0]


WF = ".github/workflows/deploy.yml"
K8S = "deploy/k8s/production.yaml"
MCP = {".github/mcp.json": '{"mcpServers": {}}\n'}
PUB = {"app/pubspec.yaml": "name: app\n"}
BIG = "".join(f"  k{i}: v{i}\n" for i in range(25))
K8S_B = "apiVersion: v1\ndata:\n" + BIG
MK_B = (
    "plugins:\n  - search\nnav:\n  - G: guides/riverpod_lint.md\n  - riverpod_lint: x\n"
    + BIG
)
WF_S = {**MCP, WF: "name: D\non: [push]\n"}
TEN_S = {f"d/m{i}.yaml": "k: 1\n" for i in range(10)}
TEN_E = {
    **{f"d/m{i}.yaml": "k: 2\n" for i in range(10)},
    **PUB,
    "app/f.dart": "int f()=>1;\n",
}


@pytest.mark.parametrize(
    ("edits", "seed_files", "max_grep"),
    [
        ({WF: "name: D\non: [push]\n"}, None, 0),
        ({WF: "name: D\non: [push]\nenv:\n" + BIG}, WF_S, 1),
        ({K8S: "apiVersion: v1\nkind: ConfigMap\n"}, None, 0),
        ({K8S: K8S_B}, {**MCP, K8S: "apiVersion: v1\n"}, 0),
        ({K8S: K8S_B, **PUB}, {**MCP, K8S: "apiVersion: v1\n"}, 1),
        (
            {"mkdocs.yml": MK_B, **PUB},
            {**MCP, "mkdocs.yml": "plugins:\n  - search\n"},
            1,
        ),
        (TEN_E, TEN_S, 0),
    ],
)
def test_adding_deploy_workflow_beside_update_refuses_with_zero_worktree_calls(
    release: tuple[Path, Path, str],
    completed_plan: str,
    edits: dict[str, str],
    seed_files: dict[str, str] | None,
    max_grep: int,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _refuse_complete_beside_update(
        release,
        completed_plan,
        edits,
        monkeypatch,
        seed_files=seed_files,
        max_grep=max_grep,
    )


def test_secret_history_groups_skips_ls_files_or_uses_cached_only(
    tmp_path: Path,
) -> None:
    root_w, base_w = _ci_secret_repo(tmp_path / "docs-with-files")
    cfg = json.loads((root_w / "hard-eng.gates.json").read_text())
    cmd = ["vulture", ".", "--exclude", ".venv"]
    cfg["shared"].append({"name": "d", "role": "dead-code", "command": cmd})
    (root_w / "hard-eng.gates.json").write_text(json.dumps(cfg))
    with counted_git() as starts:
        assert len(gitleaks_scan.secret_history_groups(root_w, base_w)) == 1
    assert started(starts, "ls-files") == 0, starts

    root_n, base_n = _ci_secret_repo(tmp_path / "docs-no", with_files_scan=False)
    with counted_git() as starts:
        assert len(gitleaks_scan.secret_history_groups(root_n, base_n)) == 1
    assert started(starts, "ls-files", "--cached") == 1, starts
    assert started(starts, "ls-files", "--others") == 0, starts

    root_m, base_m = _ci_secret_repo(tmp_path / "nested", with_files_scan=False)
    _write_files(root_m, {"apps/web/package.json": '{"name": "web"}\n'})
    commit(root_m, "add nested package manifest")
    with (
        counted_git() as starts,
        pytest.raises(ValueError, match="missing mandatory checks: secrets-files"),
    ):
        gitleaks_scan.secret_history_groups(root_m, base_m)
    assert started(starts, "ls-files", "--cached") == 1, starts
    assert started(starts, "ls-files", "--others") == 0, starts
