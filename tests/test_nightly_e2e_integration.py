from __future__ import annotations

import json
import os
from argparse import Namespace
from pathlib import Path

import pytest
from conftest import commit, git
from test_nightly_e2e import _setup_repo, _write_stub_forge

ORIGIN = "https://app.example.test"
CONFIG = {
    "url": "https://staging.example.test",
    "command": ["bash", "scripts/nightly.sh"],
    "workflow": ".github/workflows/staging-audit.yml",
}


@pytest.mark.parametrize(
    ("old", "new", "message"),
    [
        (
            "permissions: {}\n",
            "permissions: {}\nenv:\n  GH_TOKEN: ${{ github.token }}\n",
            "token",
        ),
        ("    env:\n", "    env:\n      GITHUB_TOKEN: ${{ github.token }}\n", "token"),
        (" # v7.0.1", "-preview # v7.0.1", "checkout"),
        ("        id: suite\n", "        id: suite\n        shell: sh\n", "shell"),
        (
            "    steps:\n",
            "    defaults:\n      run:\n        shell: sh\n    steps:\n",
            "shell",
        ),
        (
            "permissions: {}\n",
            "permissions: {}\ndefaults:\n  run:\n    shell: sh\n",
            "shell",
        ),
        (
            "      - name: Run deterministic",
            "      - run: npm run e2e\n        timeout-minutes: 1\n      - name: Run deterministic",
            "scrubbed",
        ),
    ],
)
def test_workflow_refuses_drift_outside_its_generated_steps(
    tmp_path: Path, old: str, new: str, message: str
) -> None:
    from nightly_e2e import validate_nightly_config
    from nightly_e2e_workflow import render_nightly_workflow, validate_nightly_workflow

    cfg = validate_nightly_config(CONFIG)
    assert cfg is not None
    rendered = render_nightly_workflow(cfg)
    changed = rendered.replace(old, new, 1)
    assert changed != rendered
    assert any(
        message in hit for hit in validate_nightly_workflow(tmp_path, cfg, changed)
    )


@pytest.mark.parametrize(
    ("log", "sample"),
    [
        ("{ name: 'set-cookie', value: 'sample-cookie' }", "sample-cookie"),
        ("{ value: \"sample-cookie\", name: 'set-cookie' }", "sample-cookie"),
        (
            "opening postgresql://demo:sample-password@db/test",
            "sample-password",
        ),
        (
            'shipping form: {"recipient": "Sample Recipient", "streetAddress": "Sample Street"}',
            "Sample Recipient",
        ),
        (
            'shipping form: {"recipient": "Sample Recipient", "streetAddress": "Sample Street"}',
            "Sample Street",
        ),
    ],
)
def test_unattended_diagnostics_redact_known_sensitive_fields(
    log: str, sample: str
) -> None:
    from nightly_e2e import Finding, format_issue_body, scrub_text

    assert sample not in scrub_text(log)
    assert sample not in format_issue_body(Finding("/orders", "console", ORIGIN, log))


def test_staging_base_rejects_a_credential_path() -> None:
    from nightly_e2e import validate_nightly_config

    with pytest.raises(ValueError, match="credential|secret"):
        validate_nightly_config(
            CONFIG
            | {"url": "https://staging.example.test/reset-password/sampleReset44"}
        )


def test_cors_error_check_requires_the_exact_origin() -> None:
    from nightly_e2e import evaluate_cors_response

    assert (
        evaluate_cors_response(
            ORIGIN, ORIGIN, 429, {"access-control-allow-origin": "*"}
        )
        is not None
    )


def test_valid_report_files_when_the_other_producer_wrote_empty_json(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from nightly_e2e_workflow import run_nightly_command

    root = _setup_repo(tmp_path, "reports", extra_gates={"nightly_e2e": CONFIG})
    bin_dir = tmp_path / "bin"
    calls = _write_stub_forge(bin_dir, "gh", [])
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    empty = tmp_path / "suite.json"
    empty.touch()
    cors = tmp_path / "cors.json"
    cors.write_text(
        json.dumps(
            {"findings": [{"route": "/orders", "kind": "cors", "confirmed": True}]}
        )
    )
    assert (
        run_nightly_command(
            root, Namespace(action="file-issues", findings=[str(empty), str(cors)])
        )
        == 1
    )
    assert any(
        json.loads(line)[:2] == ["issue", "create"]
        for line in calls.read_text().splitlines()
    )


def test_full_check_finds_a_deleted_nightly_workflow(tmp_path: Path) -> None:
    from gate_config import load_groups
    from whole_project import validate_whole_project

    root = _setup_repo(tmp_path, "missing-nightly", extra_gates={"nightly_e2e": CONFIG})
    load_groups(root, starting=True)
    with pytest.raises(ValueError, match="staging-audit.yml: missing"):
        validate_whole_project(root)


def test_weekly_validation_uses_the_configured_nightly_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from nightly_e2e import load_nightly_config
    from nightly_e2e_workflow import render_nightly_workflow, run_nightly_command

    root = _setup_repo(tmp_path, "weekly", extra_gates={"nightly_e2e": CONFIG})
    cfg = load_nightly_config(root)
    assert cfg is not None
    nightly = root / cfg["workflow"]
    nightly.parent.mkdir(parents=True)
    nightly.write_text(render_nightly_workflow(cfg))
    weekly = nightly.with_name("weekly.yml")
    weekly.write_text(
        "on:\n  schedule:\n    - cron: '0 3 * * MON'\njobs:\n  check:\n    steps:\n      - run: python3 .hooks/hard-eng.py nightly-e2e validate-workflow\n"
    )
    monkeypatch.setenv("GITHUB_EVENT_NAME", "schedule")
    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF", "org/app/.github/workflows/weekly.yml@refs/heads/main"
    )
    assert run_nightly_command(root, Namespace(action="validate-workflow")) == 0


def test_disabled_command_finds_a_retained_custom_workflow(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    import tool_setup
    from nightly_e2e import validate_nightly_config
    from nightly_e2e_workflow import render_nightly_workflow, run_nightly_command

    root = _setup_repo(tmp_path, "disabled")
    cfg = validate_nightly_config(CONFIG)
    assert cfg is not None
    nightly = root / cfg["workflow"]
    nightly.parent.mkdir(parents=True)
    nightly.write_text(render_nightly_workflow(cfg))
    bootstraps: list[bool] = []
    monkeypatch.setattr(
        tool_setup, "ensure_python_runtime", lambda: bootstraps.append(True)
    )
    assert run_nightly_command(root, Namespace(action="validate-workflow")) == 1
    assert bootstraps == [True]
    assert f"delete {cfg['workflow']}" in capsys.readouterr().err


def test_shipping_then_gate_load_registers_opt_out_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gate_config
    import project_files
    import shipping

    root = _setup_repo(
        tmp_path, "opt-out", extra_gates={"nightly_e2e": {"enabled": False}}
    )
    registered: list[bool] = []
    original = project_files.register_nightly

    def recording_register(
        root: Path, raw: object, *, once: bool = False
    ) -> project_files.NightlyConfig | None:
        registered.append(once)
        return original(root, raw, once=once)

    monkeypatch.setattr(project_files, "register_nightly", recording_register)
    assert shipping.load_policy(root, required=False) is None
    gate_config.load_groups(root, starting=True)
    assert len(registered) == 1


def test_rebased_revert_drops_credit_for_the_original_fix(tmp_path: Path) -> None:
    from nightly_e2e_repair import branch_closing_issues

    root = _setup_repo(tmp_path, "rebased-revert")
    git(root, "branch", "new-base")
    (root / "fixed.py").write_text("FIXED = True\n")
    commit(root, "Repair stale checkout state (Closes #42)")
    git(root, "revert", "--no-edit", "HEAD")
    git(root, "branch", "repair")
    git(root, "switch", "new-base")
    (root / "README.md").write_text("# New base\n")
    commit(root, "Update the base")
    git(root, "switch", "repair")
    git(root, "rebase", "new-base")
    assert branch_closing_issues(root, "new-base", []) == set()


def test_outage_refuses_to_trust_a_partial_deferral(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import nightly_e2e_repair
    from nightly_e2e import validate_nightly_config

    def unavailable(root: Path, label: str) -> list[object]:
        raise OSError("forge unavailable")

    monkeypatch.setattr(nightly_e2e_repair, "list_open_nightly_issues", unavailable)
    cfg = validate_nightly_config(CONFIG)
    assert cfg is not None
    plan = tmp_path / "PLAN.md"
    plan.write_text(
        'Nightly E2E: N/A — user, this session: current freeze (#42), "Defer this one."\n'
    )
    result = nightly_e2e_repair.repair_first_problem(tmp_path, cfg, [plan], "HEAD")
    assert result and "could not check open" in result
