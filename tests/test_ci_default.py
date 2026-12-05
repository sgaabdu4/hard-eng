"""Setup writes "ci" when the project has the CI workflow and the history secret gate; an absent key stays "local" with one line."""

import json
from pathlib import Path
from typing import cast

import ci_jobs
import ci_setup
import pytest
import shipping
from ci_default import write_push_checks
from conftest import SOURCE
from gate_config import GateConfig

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


def with_check_workflow(root: Path, **config: object) -> GateConfig:
    (root / WORKFLOW).parent.mkdir(parents=True)
    (root / WORKFLOW).write_text(CHECK)
    gates = {
        "packages": list[str](),
        "shared": [HISTORY],
        "shipping": dict(SHIPPING),
    } | config
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    return cast(GateConfig, gates)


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


def test_setup_writes_ci_beside_an_existing_check_workflow(tmp_path: Path) -> None:
    config = with_check_workflow(tmp_path)
    ci_setup.configure_ci(tmp_path, SOURCE, config, {})
    assert config["shipping"]["pre_push_checks"] == "ci"


@pytest.mark.parametrize(
    "row", ["no-history-gate", "history-scan-off", "gitlab", "explicit-local"]
)
def test_setup_leaves_the_key_alone_when_the_requirements_do_not_hold(
    tmp_path: Path, row: str
) -> None:
    block = dict(SHIPPING)
    if row == "explicit-local":
        block["pre_push_checks"] = "local"
    if row == "gitlab":
        block["forge"] = "gitlab"
    config = with_check_workflow(
        tmp_path,
        shared=[] if row == "no-history-gate" else [HISTORY],
        scan_git_history=row != "history-scan-off",
        shipping=block,
    )
    write_push_checks(tmp_path, config, {})
    assert config["shipping"].get("pre_push_checks") == (
        "local" if row == "explicit-local" else None
    )


def test_setup_leaves_the_key_alone_when_no_workflow_runs_the_check(
    tmp_path: Path,
) -> None:
    config = with_check_workflow(tmp_path)
    (tmp_path / WORKFLOW).write_text("on: [push]\njobs: {}\n")
    write_push_checks(tmp_path, config, {})
    assert "pre_push_checks" not in config["shipping"]


def test_a_planned_workflow_counts_and_a_planned_removal_does_not(
    tmp_path: Path,
) -> None:
    config = with_check_workflow(tmp_path)
    (tmp_path / WORKFLOW).write_text("on: [push]\njobs: {}\n")
    write_push_checks(tmp_path, config, {WORKFLOW: CHECK})
    assert config["shipping"]["pre_push_checks"] == "ci"
    other = with_check_workflow(tmp_path / "other")
    write_push_checks(tmp_path / "other", other, {WORKFLOW: None})
    assert "pre_push_checks" not in other["shipping"]


def printed(root: Path, capsys: pytest.CaptureFixture[str]) -> list[str]:
    config = json.loads((root / "hard-eng.gates.json").read_text())
    ci_jobs.load_checked_policy(root, cast(GateConfig, config))
    return [line for line in capsys.readouterr().err.splitlines() if line.strip()]


@pytest.mark.parametrize("complete", [False, True], ids=["bare", "ready-to-write"])
def test_an_absent_key_reads_as_local_and_prints_one_line_naming_what_setup_writes(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], complete: bool
) -> None:
    root = tmp_path / "project"
    root.mkdir()
    if complete:
        with_check_workflow(root)
    else:
        (root / "hard-eng.gates.json").write_text(
            json.dumps({"packages": [], "shared": [], "shipping": SHIPPING})
        )
    policy = shipping.load_policy(root)
    assert policy is not None
    assert policy["pre_push_checks"] == "local"
    lines = printed(root, capsys)
    assert len(lines) == 1
    assert "pre_push_checks" in lines[0]
    assert 'Setup writes "ci"' in lines[0]


@pytest.mark.parametrize("key", ["local", "ci"])
def test_an_explicit_key_prints_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], key: str
) -> None:
    root = tmp_path / "project"
    root.mkdir()
    with_check_workflow(root, shipping=SHIPPING | {"pre_push_checks": key})
    assert printed(root, capsys) == []
