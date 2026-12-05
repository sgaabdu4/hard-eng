"""A project that has the CI workflow and the history secret gate leaves the push check to CI without a key."""

import json
import sys
from pathlib import Path
from typing import cast

import ci_jobs
import ci_setup
import process_group
import pytest
import shipping
from ci_default import write_push_checks
from conftest import SOURCE, commit, git
from gate_config import GateConfig
from ship_actions import base_leaves_checks_to_ci

HISTORY = {"name": "history", "role": "secrets-history", "command": ["gitleaks"]}
CHECK = (
    "on: [pull_request]\njobs:\n  c:\n    runs-on: ubuntu-latest\n"
    "    steps:\n      - run: python3 .hooks/hard-eng.py check\n"
)
SHIPPING: dict[str, object] = {
    "base": "main",
    "checks": ["build"],
    "ui_paths": list[str](),
    "ci_seconds": 180,
    "pre_push_seconds": 180,
    "delivery": list[str](),
}
WORKFLOW = ".github/workflows/ci.yml"


def project(
    root: Path,
    key: str | None = None,
    workflow: str | None = CHECK,
    gate: bool = True,
    config: dict[str, object] | None = None,
) -> Path:
    root.mkdir(parents=True, exist_ok=True)
    git(root, "init", "-q", "-b", "main")
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    shipping_block = SHIPPING | ({} if key is None else {"pre_push_checks": key})
    gates: dict[str, object] = {
        "packages": list[str](),
        "shared": [HISTORY] if gate else list[str](),
        "shipping": shipping_block,
    } | (config or {})
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    if workflow is not None:
        (root / WORKFLOW).parent.mkdir(parents=True)
        (root / WORKFLOW).write_text(workflow)
    commit(root, "project")
    return root


def mode(root: Path, revision: str | None = None) -> str:
    policy = shipping.load_policy(root)
    assert policy is not None
    return process_group.resolved_push_checks(root, policy, revision)


@pytest.mark.parametrize("revision", [None, "HEAD"], ids=["working-tree", "revision"])
def test_an_absent_key_with_the_ci_requirements_behaves_as_ci(
    tmp_path: Path, revision: str | None
) -> None:
    root = project(tmp_path / "project")
    assert mode(root, revision) == "ci"


@pytest.mark.parametrize(
    "row",
    [
        "no-workflow",
        "workflow-without-check",
        "no-history-gate",
        "history-scan-off",
        "gitlab",
    ],
)
@pytest.mark.parametrize("revision", [None, "HEAD"], ids=["working-tree", "revision"])
def test_an_absent_key_without_the_ci_requirements_stays_local(
    tmp_path: Path, row: str, revision: str | None
) -> None:
    config: dict[str, object] = {"scan_git_history": row != "history-scan-off"}
    if row == "gitlab":
        config["shipping"] = SHIPPING | {"forge": "gitlab"}
    root = project(
        tmp_path / "project",
        workflow={"no-workflow": None, "workflow-without-check": "on: [push]\n"}.get(
            row, CHECK
        ),
        gate=row not in {"no-history-gate"},
        config=config,
    )
    assert mode(root, revision) == "local"


@pytest.mark.parametrize(
    ("row", "reason"),
    [
        ("no-workflow", "runs `hard-eng.py check`"),
        ("no-history-gate", "secrets-history gate"),
    ],
)
def test_an_absent_key_without_the_ci_requirements_prints_one_line_naming_what_is_missing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], row: str, reason: str
) -> None:
    root = project(
        tmp_path / "project",
        workflow=None if row == "no-workflow" else CHECK,
        gate=row != "no-history-gate",
    )
    config = json.loads((root / "hard-eng.gates.json").read_text())
    ci_jobs.load_checked_policy(root, cast(GateConfig, config))
    lines = [line for line in capsys.readouterr().err.splitlines() if line.strip()]
    assert len(lines) == 1
    assert "pre_push_checks" in lines[0]
    assert reason in lines[0]


def test_an_absent_key_that_meets_the_requirements_prints_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = project(tmp_path / "project")
    config = json.loads((root / "hard-eng.gates.json").read_text())
    ci_jobs.load_checked_policy(root, cast(GateConfig, config))
    assert capsys.readouterr().err == ""


def test_without_pyyaml_the_workflows_are_judged_in_a_child_that_has_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path / "project")
    monkeypatch.setitem(sys.modules, "yaml", None)
    assert mode(root) == "ci"
    assert mode(root, "HEAD") == "ci"
    no_check = project(tmp_path / "other", workflow="on: [push]\n")
    assert mode(no_check) == "local"


def test_without_pyyaml_and_without_uv_an_absent_key_stays_local_and_does_not_raise(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    root = project(tmp_path / "project")
    config = json.loads((root / "hard-eng.gates.json").read_text())
    monkeypatch.setitem(sys.modules, "yaml", None)
    monkeypatch.setenv("PATH", str(tmp_path))
    assert mode(root) == "local"
    ci_jobs.load_checked_policy(root, cast(GateConfig, config))
    assert "uv could not read the workflows" in capsys.readouterr().err


def test_setup_writes_ci_without_pyyaml_through_the_child(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)
    (tmp_path / WORKFLOW).parent.mkdir(parents=True)
    (tmp_path / WORKFLOW).write_text(CHECK)
    config = cast(
        GateConfig,
        {"packages": [], "shared": [HISTORY], "shipping": dict(SHIPPING)},
    )
    write_push_checks(tmp_path, config, {})
    assert config["shipping"]["pre_push_checks"] == "ci"


@pytest.mark.parametrize("key", ["local", "ci"])
def test_an_explicit_key_is_not_judged_by_the_default(tmp_path: Path, key: str) -> None:
    root = project(tmp_path / "project", key=key)
    assert mode(root) == key
    assert mode(root, "HEAD") == key


def test_an_explicit_local_stays_local_when_the_requirements_hold(
    tmp_path: Path,
) -> None:
    root = project(tmp_path / "project", key="local")
    assert mode(root) == "local"


def test_the_remote_tip_is_judged_from_its_own_tree(tmp_path: Path) -> None:
    root = project(tmp_path / "project", workflow=None)
    tip = git(root, "rev-parse", "HEAD").strip()
    (root / WORKFLOW).parent.mkdir(parents=True)
    (root / WORKFLOW).write_text(CHECK)
    branch = commit(root, "add the workflow on the branch")
    policy = shipping.load_policy(root)
    assert policy is not None
    assert process_group.resolved_push_checks(root, policy, branch) == "ci"
    assert base_leaves_checks_to_ci(root, policy, {"main": tip}, branch) is False
    assert base_leaves_checks_to_ci(root, policy, {"main": branch}, branch) is True


def test_setup_writes_ci_when_it_installs_the_workflow(tmp_path: Path) -> None:
    config = cast(
        GateConfig,
        {"packages": [], "shared": [HISTORY], "shipping": dict(SHIPPING)},
    )
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    changes: dict[str, str] = {}
    ci_setup.configure_ci(tmp_path, SOURCE, config, changes)
    assert ".github/workflows/hard-eng.yml" in changes
    assert config["shipping"]["pre_push_checks"] == "ci"


@pytest.mark.parametrize("row", ["no-history-gate", "explicit-local"])
def test_setup_leaves_the_key_alone_without_the_history_gate_or_with_local(
    tmp_path: Path, row: str
) -> None:
    block = dict(SHIPPING) | (
        {"pre_push_checks": "local"} if row != "no-history-gate" else {}
    )
    config = cast(
        GateConfig,
        {
            "packages": [],
            "shared": [] if row == "no-history-gate" else [HISTORY],
            "shipping": block,
        },
    )
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    ci_setup.configure_ci(tmp_path, SOURCE, config, {})
    assert config["shipping"].get("pre_push_checks") == (
        "local" if row == "explicit-local" else None
    )


def test_setup_writes_ci_beside_an_existing_check_workflow(tmp_path: Path) -> None:
    (tmp_path / WORKFLOW).parent.mkdir(parents=True)
    (tmp_path / WORKFLOW).write_text(CHECK)
    config = cast(
        GateConfig,
        {"packages": [], "shared": [HISTORY], "shipping": dict(SHIPPING)},
    )
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    ci_setup.configure_ci(tmp_path, SOURCE, config, {})
    assert config["shipping"]["pre_push_checks"] == "ci"
