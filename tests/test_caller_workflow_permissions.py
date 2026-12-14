"""Tests for syncing caller-workflow permissions with .github/workflows/hard-eng.yml (#1297)."""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path
from unittest.mock import Mock

import change_size
import ci_mise_cache
import ci_setup
import debt
import debt_change
import hook_chain
import pytest
import tool_setup
import update
import update_gates
import update_pr
import update_runner
import yaml
from ci_jobs import PERMISSIONS
from ci_mise_cache import ACTIONS_PERMISSION, CHECKS_PERMISSION
from conftest import SOURCE, WORKFLOW_TEMPLATE, commit, git
from gate_config import GateConfig, Group
from test_debt_schedule import recorded
from test_scaffold_replay import release_now
from test_shard_workflow import RUNS, step_text

HARD_ENG_PATH = ".github/workflows/hard-eng.yml"
EMPTY_CONFIG: GateConfig = {"packages": [], "shared": []}
ACTIONS_LINE = ACTIONS_PERMISSION.strip()
CHECKS_LINE = CHECKS_PERMISSION.strip()
PULL_REQUESTS_LINE = PERMISSIONS.strip()
STALE_GROUP: Group = {
    "path": ".",
    "checks": [
        {"name": "freshness", "role": "freshness", "command": ["old-dep"]},
        {"name": "tests", "role": "tests", "command": ["tests"]},
    ],
}
CI_CALLER_YAML = (
    "name: CI\n"
    "on:\n"
    "  pull_request:\n"
    "permissions:\n"
    "  contents: read\n"
    f"  {CHECKS_LINE}\n"
    f"  {PULL_REQUESTS_LINE}\n"
    "jobs:\n"
    "  hard-eng:\n"
    "    uses: ./.github/workflows/hard-eng.yml\n"
)
TOOL_ONLY_YAML = (
    "name: Lint\n"
    "on:\n"
    "  pull_request:\n"
    "jobs:\n"
    "  lint:\n"
    "    runs-on: ubuntu-latest\n"
    "    steps:\n"
    "      - run: |\n"
    '          echo "MISE_DATA_DIR=$RUNNER_TEMP/hard-eng-tools/mise/data"\n'
)
ESCAPED_CALLER_YAML = (
    "name: Escaped\n"
    "on: [pull_request]\n"
    "permissions:\n"
    "  contents: read\n"
    "jobs:\n"
    "  hard-eng:\n"
    '    uses: ".\\/.github\\/workflows\\/hard-eng.yml"\n'
)


def _install_workflows(
    root: Path,
    workflows: dict[str, str],
    hard_eng: str,
) -> dict[str, str]:
    folder = root / ".github/workflows"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "hard-eng.yml").write_text(hard_eng)
    for name, content in workflows.items():
        (folder / name).write_text(content)
    changes: dict[str, str] = {}
    ci_setup.configure_ci(root, SOURCE, EMPTY_CONFIG, changes)
    return changes


def _older_hard_eng_workflow(current: str) -> str:
    old_save = f"        if: always() && {RUNS}\n"
    new_save = (
        "        if: ((always() && steps.impact.outputs.proven != 'true'"
        " && steps.impact.outputs.docs_only != 'true')"
        " || steps.impact.outputs.base_cache == 'true')"
        " && steps.impact.outputs.gate_store != 'kept'\n"
    )
    return (
        current.replace(ACTIONS_PERMISSION, "", 1)
        .replace(new_save, old_save)
        .replace(
            step_text(current, "Share the record of passed gates with the base branch"),
            "",
        )
    )


def _seed_caller_update_repo(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str, set[str]]:
    source, target, _ = release
    workflow = target / HARD_ENG_PATH
    workflow.write_text(_older_hard_eng_workflow(workflow.read_text()))
    (target / ".github/workflows/ci.yml").write_text(CI_CALLER_YAML)
    (target / ".github/workflows/verify.yaml").write_text(
        "name: Verify\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: {}\n"
        "jobs:\n"
        "  check:\n"
        '    uses: "./.github/workflows/hard-eng.yml"\n'
        "    permissions: {}\n"
    )
    expected_ci = ci_mise_cache.migrate_caller_permissions(
        CI_CALLER_YAML,
        ci_mise_cache.required_caller_permissions(WORKFLOW_TEMPLATE.read_text()),
    )
    copy = target / "docs/ci-copy.yml"
    copy.parent.mkdir(parents=True, exist_ok=True)
    copy.write_text(expected_ci)
    recorded(target, 2, 2, 0)
    base = commit(target, "older hard-eng workflow with caller workflows and debt")
    release_now(source, monkeypatch, "release adding actions: read")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    changed = set(git(target, "diff", "--name-only", base).splitlines())
    return target, base, changed


def _assert_shared_top_and_anchors(tmp_path: Path, hard_eng: str) -> None:
    shared_top = (
        "name: SharedTop\n"
        "on:\n"
        "  pull_request:\n"
        "permissions:\n"
        "  contents: read\n"
        "jobs:\n"
        "  hard-eng:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
        "  lint:\n"
        "    runs-on: ubuntu-latest\n"
        "    steps:\n"
        "      - run: echo ok\n"
    )
    alias_caller = (
        "name: AliasCaller\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: &repo_read\n"
        "  contents: read\n"
        "jobs:\n"
        "  lint:\n"
        "    runs-on: ubuntu-latest\n"
        "    permissions: *repo_read\n"
        "    steps:\n"
        "      - run: echo ok\n"
        "  hard-eng:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
        "    permissions: *repo_read\n"
    )
    anchored_caller = (
        "name: AnchoredCaller\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: {}\n"
        "jobs:\n"
        "  hard-eng:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
        "    permissions: &job_read\n"
        "      contents: read\n"
        "  lint:\n"
        "    runs-on: ubuntu-latest\n"
        "    permissions: *job_read\n"
        "    steps:\n"
        "      - run: echo ok\n"
    )
    anchored_flow = (
        "name: AnchoredFlow\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: {}\n"
        "jobs:\n"
        "  hard-eng:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
        "    permissions: &flow_read { contents: read }\n"
        "  lint:\n"
        "    runs-on: ubuntu-latest\n"
        "    permissions: *flow_read\n"
        "    steps:\n"
        "      - run: echo ok\n"
    )
    extra_root = tmp_path / "anchors"
    changes = _install_workflows(
        extra_root,
        {
            "shared.yml": shared_top,
            "alias.yml": alias_caller,
            "anchored.yml": anchored_caller,
            "anchored_flow.yml": anchored_flow,
        },
        hard_eng,
    )
    expected_full = {
        "contents": "read",
        "actions": "read",
        "checks": "read",
        "pull-requests": "read",
    }
    shared_doc = yaml.safe_load(changes[".github/workflows/shared.yml"])
    assert shared_doc["permissions"] == {"contents": "read"}
    assert shared_doc["jobs"]["hard-eng"]["permissions"] == expected_full
    assert "permissions" not in shared_doc["jobs"]["lint"]
    for name in ("alias.yml", "anchored.yml", "anchored_flow.yml"):
        doc = yaml.safe_load(changes[f".github/workflows/{name}"])
        assert doc["jobs"]["hard-eng"]["permissions"] == expected_full
        assert doc["jobs"]["lint"]["permissions"] == {"contents": "read"}
    for rel, text in changes.items():
        (extra_root / rel).write_text(text)
    repeated: dict[str, str] = {}
    ci_setup.configure_ci(extra_root, SOURCE, EMPTY_CONFIG, repeated)
    assert repeated == {}


def test_syncs_missing_permissions_in_workflow_and_job_level_callers(
    tmp_path: Path,
) -> None:
    hard_eng = WORKFLOW_TEMPLATE.read_text()
    workflow_level = (
        "name: CI\n"
        "on:\n"
        "  pull_request:\n"
        "permissions:\n"
        "  contents: read # keep repo read comment\n"
        f"  {CHECKS_LINE}\n"
        f"  {PULL_REQUESTS_LINE}\n"
        "\n"
        "# main jobs\n"
        "jobs:\n"
        "  hard-eng:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
    )
    job_level = (
        "name: Verify\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: {}\n"
        "jobs:\n"
        "    hard-eng:\n"
        "        uses: './.github/workflows/hard-eng.yml'\n"
        "        permissions:\n"
        "            contents: write\n"
        "            actions: write\n"
        "    other:\n"
        "        runs-on: ubuntu-latest\n"
        "        permissions:\n"
        "            contents: read\n"
        "        steps:\n"
        "            - run: echo ok\n"
    )
    mixed = (
        "name: Mixed\n"
        "on:\n"
        "  pull_request:\n"
        "permissions:\n"
        "  contents: read\n"
        "jobs:\n"
        "  first:\n"
        '    uses: "./.github/workflows/hard-eng.yml"\n'
        "    permissions:\n"
        "      contents: read\n"
        "      checks: read # custom comment\n"
        "  second:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
        "  third:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
    )
    changes = _install_workflows(
        tmp_path,
        {"ci.yml": workflow_level, "verify.yaml": job_level, "mixed.yml": mixed},
        hard_eng,
    )
    assert changes[".github/workflows/ci.yml"] == (
        "name: CI\n"
        "on:\n"
        "  pull_request:\n"
        "permissions:\n"
        "  contents: read # keep repo read comment\n"
        f"  {CHECKS_LINE}\n"
        f"  {PULL_REQUESTS_LINE}\n"
        f"  {ACTIONS_LINE}\n"
        "\n"
        "# main jobs\n"
        "jobs:\n"
        "  hard-eng:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
    )
    assert changes[".github/workflows/verify.yaml"] == (
        "name: Verify\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: {}\n"
        "jobs:\n"
        "    hard-eng:\n"
        "        uses: './.github/workflows/hard-eng.yml'\n"
        "        permissions:\n"
        "            contents: write\n"
        "            actions: write\n"
        f"            {CHECKS_LINE}\n"
        f"            {PULL_REQUESTS_LINE}\n"
        "    other:\n"
        "        runs-on: ubuntu-latest\n"
        "        permissions:\n"
        "            contents: read\n"
        "        steps:\n"
        "            - run: echo ok\n"
    )
    mixed_out = changes[".github/workflows/mixed.yml"]
    assert mixed_out.count("actions: read") == 2
    assert mixed_out.count("checks: read") == 2
    assert "      checks: read # custom comment\n" in mixed_out
    assert mixed_out.count("pull-requests: read") == 2
    for rel, text in changes.items():
        (tmp_path / rel).write_text(text)
    repeated: dict[str, str] = {}
    ci_setup.configure_ci(tmp_path, SOURCE, EMPTY_CONFIG, repeated)
    assert repeated == {}
    _assert_shared_top_and_anchors(tmp_path, hard_eng)


def test_handles_empty_and_inline_flow_permissions_and_skips_protected_cases(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    hard_eng = WORKFLOW_TEMPLATE.read_text()
    cases = {
        "empty_top.yml": (
            "name: EmptyTop\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: {} # deny default\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "inline_job.yml": (
            "name: InlineJob\n"
            "on:\n"
            "  pull_request:\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: { contents: read, checks: write }\n"
        ),
        "multiline_flow.yml": (
            "name: MultiFlow\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: # before brace\n"
            "  {\n"
            "    # Checkout reads the repository\n"
            "    contents: read, # checkout\n"
            "  } # after brace\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "flow_parent.yml": (
            "name: FlowParent\n"
            "on: [pull_request]\n"
            "permissions: {}\n"
            "jobs: { check: { name: check, uses: ./.github/workflows/hard-eng.yml, permissions: { contents: read } } }\n"
        ),
        "read_all.yml": (
            "name: ReadAll\n"
            "on: [pull_request]\n"
            "permissions: read-all\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "write_all_job.yml": (
            "name: WriteAll\n"
            "on: [pull_request]\n"
            "permissions:\n"
            "  contents: read\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: write-all\n"
        ),
        "no_perms.yml": (
            "name: NoPerms\n"
            "on: [pull_request]\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "other_uses.yml": (
            "name: OtherUses\n"
            "on: [pull_request]\n"
            "permissions:\n"
            "  contents: read\n"
            "jobs:\n"
            "  other:\n"
            "    uses: ./.github/workflows/other.yml\n"
            "  remote:\n"
            "    uses: org/repo/.github/workflows/hard-eng.yml@main\n"
            "  regular:\n"
            "    runs-on: ubuntu-latest\n"
            "    steps:\n"
            "      - run: echo ./.github/workflows/hard-eng.yml\n"
        ),
        "explicit_none.yml": (
            "name: ExplicitNone\n"
            "on: [pull_request]\n"
            "permissions:\n"
            "  contents: read\n"
            "  actions: none\n"
            f"  {CHECKS_LINE}\n"
            f"  {PULL_REQUESTS_LINE}\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "broken.yml": "name: [\n  uses: ./.github/workflows/hard-eng.yml\n",
    }
    changes = _install_workflows(tmp_path, cases, hard_eng)
    assert changes[".github/workflows/empty_top.yml"] == (
        "name: EmptyTop\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: # deny default\n"
        "  contents: read\n"
        f"  {ACTIONS_LINE}\n"
        f"  {CHECKS_LINE}\n"
        f"  {PULL_REQUESTS_LINE}\n"
        "jobs:\n"
        "  check:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
    )
    assert changes[".github/workflows/inline_job.yml"] == (
        "name: InlineJob\n"
        "on:\n"
        "  pull_request:\n"
        "jobs:\n"
        "  check:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
        "    permissions:\n"
        "      contents: read\n"
        "      checks: write\n"
        f"      {ACTIONS_LINE}\n"
        f"      {PULL_REQUESTS_LINE}\n"
    )
    assert changes[".github/workflows/multiline_flow.yml"] == (
        "name: MultiFlow\n"
        "on:\n"
        "  pull_request:\n"
        "permissions: # before brace\n"
        "  # Checkout reads the repository\n"
        "  contents: read # checkout\n"
        f"  {ACTIONS_LINE}\n"
        f"  {CHECKS_LINE}\n"
        f"  {PULL_REQUESTS_LINE}\n"
        "  # after brace\n"
        "jobs:\n"
        "  check:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
    )
    flow_parent_out = changes[".github/workflows/flow_parent.yml"]
    assert yaml.safe_load(flow_parent_out)["jobs"]["check"]["permissions"] == {
        "contents": "read",
        "actions": "read",
        "checks": "read",
        "pull-requests": "read",
    }
    assert ACTIONS_LINE.replace("read #", "read, #") in flow_parent_out
    for untouched in (
        "read_all.yml",
        "write_all_job.yml",
        "no_perms.yml",
        "other_uses.yml",
        "explicit_none.yml",
        "broken.yml",
    ):
        assert f".github/workflows/{untouched}" not in changes

    minimal_root = tmp_path / "minimal"
    minimal_hard_eng = (
        "name: Minimal\n"
        "on:\n"
        "  workflow_call:\n"
        "permissions:\n"
        "  contents: read\n"
        "  checks: write # custom write should not downgrade to read\n"
        "jobs:\n"
        "  hard-eng:\n"
        "    runs-on: ubuntu-latest\n"
        "    steps:\n"
        "      - run: echo ok\n"
    )
    minimal_caller = (
        "name: CI\n"
        "on:\n"
        "  pull_request:\n"
        "permissions:\n"
        "  contents: read\n"
        "jobs:\n"
        "  check:\n"
        "    uses: ./.github/workflows/hard-eng.yml\n"
    )
    assert ".github/workflows/ci.yml" not in _install_workflows(
        minimal_root, {"ci.yml": minimal_caller}, minimal_hard_eng
    )

    no_caller_root = tmp_path / "no_caller"
    spy = Mock(wraps=ci_mise_cache.required_caller_permissions)
    monkeypatch.setattr(ci_mise_cache, "required_caller_permissions", spy)
    _install_workflows(no_caller_root, {}, hard_eng)
    spy.assert_not_called()


def test_handles_commented_aliases_shared_uses_and_reused_job_anchors(
    tmp_path: Path,
) -> None:
    hard_eng = WORKFLOW_TEMPLATE.read_text()
    workflows = {
        "alias_below_comment.yml": (
            "name: AliasBelowComment\non: [pull_request]\npermissions: &repo_read\n"
            "  contents: read\njobs:\n  lint:\n    runs-on: ubuntu-latest\n"
            "    permissions: *repo_read\n    steps:\n      - run: echo ok\n"
            "  hard-eng:\n    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: # inherit base\n      # pinned alias\n      *repo_read # tail\n"
        ),
        "relocate_below_comment.yml": (
            "name: RelocateBelowComment\non: [pull_request]\npermissions: {}\njobs:\n"
            "  hard-eng:\n    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: &job_read\n      contents: read\n"
            "  lint:\n    runs-on: ubuntu-latest\n    permissions: # keep minimal\n"
            "      *job_read\n    steps:\n      - run: echo ok\n"
            "  build:\n    runs-on: ubuntu-latest\n    permissions: *job_read\n"
            "    steps:\n      - run: echo ok\n"
        ),
        "shared_uses_flow_secrets.yml": (
            "name: SharedUsesFlowSecrets\non: [pull_request]\npermissions:\n"
            "  contents: read\njobs:\n  lint:\n    runs-on: ubuntu-latest\n"
            "    steps:\n      - run: echo ok\n"
            "  first:\n    uses: &he ./.github/workflows/hard-eng.yml\n"
            "    secrets: &shared_secrets { token: a }\n"
            "  second:\n    uses: *he\n  third: { uses: *he, secrets: *shared_secrets }\n"
        ),
        "reused_job_block.yml": (
            "name: ReusedJobBlock\non: [pull_request]\npermissions: {}\njobs:\n"
            "  first: &he_job\n    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions:\n      contents: read\n  second: *he_job\n"
        ),
        "reused_job_empty.yml": (
            "name: ReusedJobEmpty\non: [pull_request]\npermissions: {}\njobs:\n"
            "  first: &he_empty\n    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: {}\n  second: *he_empty\n"
        ),
    }
    changes = _install_workflows(tmp_path, workflows, hard_eng)
    expected = {
        "contents": "read",
        "actions": "read",
        "checks": "read",
        "pull-requests": "read",
    }
    alias_text = changes[".github/workflows/alias_below_comment.yml"]
    assert all(
        tag in alias_text for tag in ("# inherit base", "# pinned alias", "# tail")
    )
    alias_doc = yaml.safe_load(alias_text)
    assert alias_doc["jobs"]["hard-eng"]["permissions"] == expected
    assert alias_doc["jobs"]["lint"]["permissions"] == {"contents": "read"}
    reloc_doc = yaml.safe_load(changes[".github/workflows/relocate_below_comment.yml"])
    assert reloc_doc["jobs"]["hard-eng"]["permissions"] == expected
    assert reloc_doc["jobs"]["lint"]["permissions"] == {"contents": "read"}
    assert reloc_doc["jobs"]["build"]["permissions"] == {"contents": "read"}
    shared_doc = yaml.safe_load(
        changes[".github/workflows/shared_uses_flow_secrets.yml"]
    )
    assert shared_doc["permissions"] == {"contents": "read"}
    assert "permissions" not in shared_doc["jobs"]["lint"]
    for job_name in ("first", "second", "third"):
        assert shared_doc["jobs"][job_name]["permissions"] == expected
    block_text = changes[".github/workflows/reused_job_block.yml"]
    assert block_text.count("actions: read") == 1
    assert yaml.safe_load(block_text)["jobs"]["second"]["permissions"] == expected
    empty_doc = yaml.safe_load(changes[".github/workflows/reused_job_empty.yml"])
    assert empty_doc["jobs"]["first"]["permissions"] == expected
    assert empty_doc["jobs"]["second"]["permissions"] == expected
    for rel, text in changes.items():
        (tmp_path / rel).write_text(text)
    repeated: dict[str, str] = {}
    ci_setup.configure_ci(tmp_path, SOURCE, EMPTY_CONFIG, repeated)
    assert repeated == {}
    _assert_round4_yaml_edges(tmp_path / "edges", hard_eng, expected)


def _assert_round4_yaml_edges(
    root: Path, hard_eng: str, expected: dict[str, str]
) -> None:
    workflows = {
        "deny_comment_anchor.yml": (
            "name: DenyComment\non: [pull_request]\npermissions: {}\njobs:\n"
            "  hard-eng:\n    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: &deny {\n      # deny all\n    }\n"
            "  lint:\n    runs-on: ubuntu-latest\n    permissions: *deny\n"
            "    steps:\n      - run: echo ok\n"
        ),
        "flow_apostrophe_comma.yml": (
            "name: FlowApostrophe\non: [pull_request]\npermissions:\n  contents: read\njobs:\n"
            "  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ok\n"
            "  check: {\n    name: Team's CI,\n    uses: ./.github/workflows/hard-eng.yml,\n  }\n"
        ),
        "leading_comment_key.yml": (
            "name: LeadingComment\non: [pull_request]\npermissions:\n  contents: read\njobs:\n"
            "  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ok\n"
            "  check:\n    # only run on PRs\n    if: github.event_name == 'pull_request'\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "escaped_uses.yml": ESCAPED_CALLER_YAML,
    }
    changes = _install_workflows(root, workflows, hard_eng)
    deny_text = changes[".github/workflows/deny_comment_anchor.yml"]
    assert "# deny all" in deny_text
    deny_doc = yaml.safe_load(deny_text)
    assert deny_doc["jobs"]["hard-eng"]["permissions"] == expected
    assert deny_doc["jobs"]["lint"]["permissions"] == {}
    flow_doc = yaml.safe_load(changes[".github/workflows/flow_apostrophe_comma.yml"])
    assert flow_doc["jobs"]["check"]["name"] == "Team's CI"
    assert flow_doc["jobs"]["check"]["permissions"] == expected
    lead_text = changes[".github/workflows/leading_comment_key.yml"]
    assert (
        "    # only run on PRs\n    if: github.event_name == 'pull_request'\n"
        in lead_text
    )
    assert yaml.safe_load(lead_text)["jobs"]["check"]["permissions"] == expected
    esc_doc = yaml.safe_load(changes[".github/workflows/escaped_uses.yml"])
    assert esc_doc["permissions"] == expected


def test_migrated_caller_workflows_pass_real_actionlint_and_zizmor(
    tmp_path: Path,
) -> None:
    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True)
    hard_eng = WORKFLOW_TEMPLATE.read_text()
    workflows = {
        "top_block.yml": (
            "name: TopBlock\n"
            "on:\n"
            "  pull_request:\n"
            "permissions:\n"
            "  contents: read\n"
            f"  {CHECKS_LINE}\n"
            f"  {PULL_REQUESTS_LINE}\n"
            "concurrency:\n"
            "  group: top-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs:\n"
            "  hard-eng:\n"
            "    name: hard-eng\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "job_empty.yaml": (
            "name: JobEmpty\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: {}\n"
            "concurrency:\n"
            "  group: job-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs:\n"
            "  hard-eng:\n"
            "    name: hard-eng\n"
            '    uses: "./.github/workflows/hard-eng.yml"\n'
            "    permissions: {}\n"
        ),
        "inline_top.yml": (
            "name: InlineTop\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: { contents: read }\n"
            "concurrency:\n"
            "  group: inline-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs:\n"
            "  hard-eng:\n"
            "    name: hard-eng\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "flow_parent.yml": (
            "name: FlowParent\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: {}\n"
            "concurrency:\n"
            "  group: fp-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs: { hard-eng: { name: hard-eng, uses: ./.github/workflows/hard-eng.yml, permissions: { contents: read } } }\n"
        ),
        "shared_top.yml": (
            "name: SharedTop\n"
            "on:\n"
            "  pull_request:\n"
            "permissions:\n"
            "  contents: read\n"
            "concurrency:\n"
            "  group: shared-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs:\n"
            "  hard-eng:\n"
            "    name: hard-eng\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
            "  lint:\n"
            "    name: lint\n"
            "    runs-on: ubuntu-latest\n"
            "    steps:\n"
            "      - run: echo ok\n"
        ),
        "anchored_caller.yml": (
            "name: AnchoredCaller\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: {}\n"
            "concurrency:\n"
            "  group: anc-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs:\n"
            "  hard-eng:\n"
            "    name: hard-eng\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: &anc_read\n"
            "      contents: read\n"
            "  lint:\n"
            "    name: lint\n"
            "    runs-on: ubuntu-latest\n"
            "    permissions: *anc_read\n"
            "    steps:\n"
            "      - run: echo ok\n"
            "  build:\n"
            "    name: build\n"
            "    runs-on: ubuntu-latest\n"
            "    permissions: *anc_read\n"
            "    steps:\n"
            "      - run: echo ok\n"
        ),
        "single_anchor_caller.yml": (
            "name: SingleAnchorCaller\n"
            "on:\n"
            "  pull_request:\n"
            "permissions: {}\n"
            "concurrency:\n"
            "  group: sanc-${{ github.ref }}\n"
            "  cancel-in-progress: true\n"
            "jobs:\n"
            "  hard-eng:\n"
            "    name: hard-eng\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
            "    permissions: &single_read\n"
            "      contents: read\n"
            "  lint:\n"
            "    name: lint\n"
            "    runs-on: ubuntu-latest\n"
            "    permissions: *single_read\n"
            "    steps:\n"
            "      - run: echo ok\n"
        ),
    }
    changes = _install_workflows(tmp_path, workflows, hard_eng)
    expected_perms = {
        "contents": "read",
        "actions": "read",
        "checks": "read",
        "pull-requests": "read",
    }
    for name in workflows:
        rel = f".github/workflows/{name}"
        assert rel in changes
        (tmp_path / rel).write_text(changes[rel])
        loaded = yaml.safe_load(changes[rel])
        perms = (
            loaded["permissions"]
            if name in {"top_block.yml", "inline_top.yml"}
            else loaded["jobs"]["hard-eng"]["permissions"]
        )
        assert perms == expected_perms
    if shutil.which("actionlint") is None:
        tool_setup.provision_tools(
            tmp_path,
            [
                {
                    "path": ".",
                    "checks": [
                        {
                            "name": "actionlint",
                            "role": "workflows",
                            "command": ["actionlint", "-no-color"],
                        }
                    ],
                }
            ],
            60,
        )
    checked = subprocess.run(
        ["actionlint", "-no-color"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert checked.returncode == 0, checked.stdout + checked.stderr
    zizmor_config = tmp_path / "zizmor.yml"
    zizmor_config.write_text("rules:\n  self-repository:\n    disable: true\n")
    zizmor_cmd = tool_setup.managed_command(
        [
            "zizmor",
            "--offline",
            "--strict-collection",
            "--persona=auditor",
            "--format=plain",
            "--config",
            str(zizmor_config),
            str(tmp_path / ".github"),
        ]
    )
    audited = subprocess.run(
        zizmor_cmd,
        cwd=tmp_path,
        env=tool_setup.command_uv_env(zizmor_cmd),
        capture_output=True,
        text=True,
        check=False,
    )
    assert audited.returncode == 0, audited.stdout + audited.stderr


def test_update_syncs_caller_workflow_and_passes_sole_update_freshness_and_size_checks(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base, changed = _seed_caller_update_repo(release, monkeypatch)
    callers = {".github/workflows/ci.yml", ".github/workflows/verify.yaml"}
    assert {HARD_ENG_PATH, *callers} <= changed
    assert ACTIONS_LINE in (target / ".github/workflows/ci.yml").read_text()
    assert ACTIONS_LINE in (target / ".github/workflows/verify.yaml").read_text()
    names = changed - {debt.DEBT_FILE}
    assert debt_change.first_record_kind(target, base) == "sole"
    debt.require_shrink(target, base, full=True)
    assert update.check_scaffold_update(target, base)
    assert change_size.update_only(target, base, changed)
    head = git(target, "rev-parse", "HEAD")
    assert change_size.size_verdict(target, revision=head, point=base)[0]
    assert not update_pr.project_setup_edit(target, base, names)
    assert {HARD_ENG_PATH, *callers} <= update.installed_update_paths(target, base)
    kept = update_gates.without_freshness_for_update(target, base, [STALE_GROUP])
    assert [gate["name"] for gate in kept[0]["checks"]] == ["tests"]

    new_caller = target / ".github/workflows/extra.yml"
    under_permissioned = (
        "name: Extra\non:\n  pull_request:\npermissions:\n  contents: read\n"
        "jobs:\n  check:\n    uses: ./.github/workflows/hard-eng.yml\n"
    )
    tool_only = target / ".github/workflows/lint.yml"
    assert ci_setup.migrate_tool_environment(TOOL_ONLY_YAML) != TOOL_ONLY_YAML
    new_caller.write_text(under_permissioned)
    tool_only.write_text(TOOL_ONLY_YAML)
    commit(target, "add under-permissioned caller and tool-only workflow")
    revision = git(release[0], "rev-parse", "HEAD")
    note = update_runner.repair_checkout(target, revision)
    assert ".github/workflows/extra.yml" in note
    assert ".github/workflows/lint.yml" not in note
    assert ACTIONS_LINE in new_caller.read_text()
    assert tool_only.read_text() == TOOL_ONLY_YAML

    git(target, "checkout", "-q", "-f", "-b", "symlink-check", head)
    caller = target / ".github/workflows/ci.yml"
    migrated_bytes = caller.read_text()
    caller.unlink()
    caller.symlink_to("../../docs/ci-copy.yml")
    assert caller.resolve() == (target / "docs/ci-copy.yml").resolve()
    assert caller.read_text() == migrated_bytes
    git(target, "add", ".github/workflows/ci.yml")
    git(target, "commit", "--amend", "--no-edit")
    assert set(git(target, "diff", "--name-only", base).splitlines()) == changed
    assert not hook_chain.matches_planned(caller, migrated_bytes)
    assert ".github/workflows/ci.yml" not in update.installed_update_paths(target, base)
    assert debt_change.first_record_kind(target, base) != "sole"
    assert not update.check_scaffold_update(target, base)


def test_symlink_tool_only_and_unrelated_workflow_boundaries(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    workflow = target / HARD_ENG_PATH
    workflow.write_text(_older_hard_eng_workflow(workflow.read_text()))
    (target / ".github/workflows/ci.yml").write_text(CI_CALLER_YAML)
    (target / ".github/workflows/escaped.yml").write_text(ESCAPED_CALLER_YAML)
    (target / ".github/workflows/lint.yml").write_text(TOOL_ONLY_YAML)
    (target / ".github/workflows/publish.yml").write_text(
        "name: Publish\non: [workflow_dispatch]\njobs:\n  pub:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo a\n"
    )
    base = commit(
        target, "seed caller, escaped caller, tool-only, and unrelated workflows"
    )
    release_now(source, monkeypatch, "release adding actions: read")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    lint_after = (target / ".github/workflows/lint.yml").read_text()
    assert (
        "MISE_DATA_DIR=${MISE_DATA_DIR:-$RUNNER_TEMP/hard-eng-tools/mise/data}"
        in lint_after
    )
    installed = update.installed_update_paths(target, base)
    assert {".github/workflows/ci.yml", ".github/workflows/escaped.yml"} <= installed
    assert ".github/workflows/lint.yml" not in installed

    (target / ".github/workflows/publish.yml").write_text(
        "name: [\n  run: actionlint ./.github/workflows/hard-eng.yml\n"
    )
    commit(target, "break unrelated publish workflow mentioning hard-eng path")
    kept = update_gates.without_freshness_for_update(target, base, [STALE_GROUP])
    assert [gate["name"] for gate in kept[0]["checks"]] == ["tests"]

    escaped = target / ".github/workflows/escaped.yml"
    escaped.write_text(
        escaped.read_text()
        + "  extra:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo sneaky\n"
    )
    commit(target, "tamper with escaped caller workflow")
    kept = update_gates.without_freshness_for_update(target, base, [STALE_GROUP])
    assert [gate["name"] for gate in kept[0]["checks"]] == ["freshness", "tests"]


def test_tampered_caller_workflow_on_update_branch_is_rejected(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base, seeded = _seed_caller_update_repo(release, monkeypatch)
    assert ".github/workflows/ci.yml" in seeded
    caller = target / ".github/workflows/ci.yml"
    caller.write_text(
        caller.read_text()
        + "  extra:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo sneaky\n"
    )
    tampered = commit(target, "tamper with caller workflow on update branch")
    changed = set(git(target, "diff", "--name-only", base).splitlines())
    assert debt_change.first_record_kind(target, base) != "sole"
    assert not update.check_scaffold_update(target, base)
    assert not change_size.update_only(target, base, changed)
    assert not change_size.size_verdict(target, revision=tampered, point=base)[0]
    assert ".github/workflows/ci.yml" not in update.installed_update_paths(target, base)
    kept = update_gates.without_freshness_for_update(target, base, [STALE_GROUP])
    assert [gate["name"] for gate in kept[0]["checks"]] == ["freshness", "tests"]
    with pytest.raises(
        ValueError, match="holds the Hard Eng update alone|HE-DEBT-SHRINK-ONLY"
    ):
        debt.require_shrink(target, base, full=True)
