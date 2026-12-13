"""Tests for syncing caller-workflow permissions with .github/workflows/hard-eng.yml (#1297)."""

from __future__ import annotations

import os
import shutil
import subprocess
from pathlib import Path
from unittest.mock import Mock

import change_size
import ci_setup
import debt
import pytest
import update
import update_gates
import update_pr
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


def _install_workflows(
    root: Path,
    workflows: dict[str, str],
    hard_eng: str | None = None,
) -> dict[str, str]:
    folder = root / ".github/workflows"
    folder.mkdir(parents=True, exist_ok=True)
    if hard_eng is not None:
        (folder / "hard-eng.yml").write_text(hard_eng)
    for name, content in workflows.items():
        (folder / name).write_text(content)
    changes: dict[str, str] = {}
    ci_setup.configure_ci(root, SOURCE, EMPTY_CONFIG, changes)
    return changes


def _find_tool(name: str, aqua_slug: str) -> str | None:
    if found := shutil.which(name):
        return found
    roots = [
        Path(env)
        for key in ("MISE_DATA_DIR", "HARD_ENG_NATIVE_DATA_DIR")
        if (env := os.environ.get(key))
    ]
    roots.append(Path.home() / ".local/share/mise")
    for base in roots:
        candidate = base / "installs" / aqua_slug / "latest" / name
        if candidate.is_file() and os.access(candidate, os.X_OK):
            return str(candidate)
    return None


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
    (target / ".github/workflows/ci.yml").write_text(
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
    recorded(target, 2, 2, 0)
    base = commit(target, "older hard-eng workflow with caller workflows and debt")
    release_now(source, monkeypatch, "release adding actions: read")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    changed = set(git(target, "diff", "--name-only", base).splitlines())
    return target, base, changed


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


def test_handles_empty_and_inline_flow_permissions_and_skips_protected_cases(
    tmp_path: Path,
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
            "permissions: {\n"
            "  contents: read, # checkout\n"
            "}\n"
            "jobs:\n"
            "  check:\n"
            "    uses: ./.github/workflows/hard-eng.yml\n"
        ),
        "flow_parent.yml": (
            "name: FlowParent\n"
            "on: [pull_request]\n"
            "jobs: { check: { uses: ./.github/workflows/hard-eng.yml, permissions: { contents: read } } }\n"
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
    assert (
        "  contents: read # checkout\n"
        in changes[".github/workflows/multiline_flow.yml"]
    )
    assert f"  {ACTIONS_LINE}\n" in changes[".github/workflows/multiline_flow.yml"]
    parsed_parent = yaml.safe_load(changes[".github/workflows/flow_parent.yml"])
    assert parsed_parent["jobs"]["check"]["permissions"] == {
        "contents": "read",
        "actions": "read",
        "checks": "read",
        "pull-requests": "read",
    }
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
        "  checks: read # custom check\n"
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
    minimal_changes = _install_workflows(
        minimal_root, {"ci.yml": minimal_caller}, minimal_hard_eng
    )
    assert yaml.safe_load(minimal_changes[".github/workflows/ci.yml"])[
        "permissions"
    ] == {
        "contents": "read",
        "checks": "read",
    }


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
            loaded["jobs"]["hard-eng"]["permissions"]
            if name == "job_empty.yaml"
            else loaded["permissions"]
        )
        assert perms == expected_perms
        assert ACTIONS_LINE in changes[rel]
        assert CHECKS_LINE in changes[rel]
        assert PULL_REQUESTS_LINE in changes[rel]
    if actionlint := _find_tool("actionlint", "aqua-rhysd-actionlint"):
        checked = subprocess.run(
            [actionlint, "-no-color"],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            check=False,
        )
        assert checked.returncode == 0, checked.stdout + checked.stderr
    if zizmor := _find_tool("zizmor", "aqua-zizmorcore-zizmor"):
        for persona in ("auditor", "pedantic"):
            audited = subprocess.run(
                [
                    zizmor,
                    "--offline",
                    "--strict-collection",
                    f"--persona={persona}",
                    "--format=plain",
                    str(tmp_path / ".github"),
                ],
                cwd=tmp_path,
                capture_output=True,
                text=True,
                check=False,
            )
            assert audited.returncode == 0, audited.stdout + audited.stderr


def test_update_syncs_caller_workflow_and_passes_sole_update_freshness_and_size_checks(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base, changed = _seed_caller_update_repo(release, monkeypatch)
    assert {
        HARD_ENG_PATH,
        ".github/workflows/ci.yml",
        ".github/workflows/verify.yaml",
    } <= changed
    assert ACTIONS_LINE in (target / ".github/workflows/ci.yml").read_text()
    assert ACTIONS_LINE in (target / ".github/workflows/verify.yaml").read_text()
    names = changed - {debt.DEBT_FILE}
    assert debt.sole_update(target, base)
    debt.require_shrink(target, base, full=True)
    assert update.check_scaffold_update(target, base)
    assert change_size.update_only(target, base, changed)
    head = git(target, "rev-parse", "HEAD")
    assert change_size.size_verdict(target, revision=head, point=base)[0]
    assert not update_pr.project_setup_edit(target, base, names)
    assert HARD_ENG_PATH in update.installed_update_paths(target, base)
    stale: Group = {
        "path": ".",
        "checks": [
            {"name": "freshness", "role": "freshness", "command": ["old-dep"]},
            {"name": "tests", "role": "tests", "command": ["tests"]},
        ],
    }
    kept = update_gates.without_freshness_for_update(target, base, [stale])
    assert [gate["name"] for gate in kept[0]["checks"]] == ["tests"]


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
    assert not debt.sole_update(target, base)
    assert not update.check_scaffold_update(target, base)
    assert not change_size.update_only(target, base, changed)
    assert not change_size.size_verdict(target, revision=tampered, point=base)[0]
    with pytest.raises(
        ValueError, match="holds the Hard Eng update alone|HE-DEBT-SHRINK-ONLY"
    ):
        debt.require_shrink(target, base, full=True)
