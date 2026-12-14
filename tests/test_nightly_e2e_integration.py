from __future__ import annotations

import json
import os
import sys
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
        ("    env:\n", "    env:\n      CI_AUTH: ${{ github['token'] }}\n", "token"),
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


def test_suite_command_is_literal_and_can_write_its_first_report(
    tmp_path: Path,
) -> None:
    import yaml
    from nightly_e2e import validate_nightly_config
    from nightly_e2e_workflow import render_nightly_workflow

    with pytest.raises(ValueError, match="literal|GitHub expression"):
        validate_nightly_config(
            CONFIG | {"command": ["echo", "${{ vars.TEST_FILTER }}"]}
        )
    cfg = validate_nightly_config(CONFIG)
    assert cfg is not None
    steps = yaml.safe_load(render_nightly_workflow(cfg))["jobs"]["nightly-e2e"]["steps"]
    suite = next(step for step in steps if step.get("id") == "suite")
    assert "mkdir -p .hard-eng" in suite["run"]
    assert steps[0]["timeout-minutes"] > 0


def test_standalone_probes_do_not_claim_workflow_ownership(tmp_path: Path) -> None:
    from nightly_e2e_workflow import nightly_workflow_hits

    text = (
        "on:\n  schedule:\n    - cron: '0 3 * * MON'\njobs:\n  check:\n    steps:\n"
        "      - run: python3 .hooks/hard-eng.py nightly-e2e cors-check --url https://stage.example.test/items --origin https://app.example.test\n"
    )
    assert nightly_workflow_hits(tmp_path, {".github/workflows/weekly.yml": text}) == []


def test_pr_run_id_does_not_require_the_merge_checkout(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from nightly_e2e import load_nightly_config
    from nightly_e2e_workflow import render_nightly_workflow, run_nightly_command

    root = _setup_repo(tmp_path, "pr-audit", extra_gates={"nightly_e2e": CONFIG})
    cfg = load_nightly_config(root)
    assert cfg is not None
    nightly = root / cfg["workflow"]
    nightly.parent.mkdir(parents=True)
    nightly.write_text(render_nightly_workflow(cfg))
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("HARD_ENG_E2E_RUN_ID", "nightly-pr-example")
    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF", "org/app/.github/workflows/check.yml@refs/pull/10/merge"
    )
    assert run_nightly_command(root, Namespace(action="validate-workflow")) == 0


def test_staging_confirmation_parameter_is_private() -> None:
    from nightly_e2e import scrub_text, validate_nightly_config

    url = "/verify?items[]=one&token_hash=sample-confirmation"
    with pytest.raises(ValueError, match="credential|secret"):
        validate_nightly_config(
            CONFIG | {"cors_error_endpoints": [{"path": url, "origin": ORIGIN}]}
        )
    assert "sample-confirmation" not in scrub_text(f"GET {url} failed")
    assert "sample-confirmation" not in scrub_text(f"GET {ORIGIN}{url} failed")


def test_scrubs_nested_addresses_and_header_pairs() -> None:
    from nightly_e2e import scrub_text

    text = 'report {"billingAddress": {"street": "Sample Street", "city": "Sample City"}, "headers":[["Set-Cookie", "sample-cookie"], ["content-type", "text/plain"]]}'
    cleaned = scrub_text(text)
    assert "Sample Street" not in cleaned and "Sample City" not in cleaned
    assert "sample-cookie" not in cleaned and "text/plain" in cleaned
    assert scrub_text(cleaned) == cleaned


def test_oauth_provider_migration_keeps_distinct_routes() -> None:
    from nightly_e2e import failure_fingerprint

    assert failure_fingerprint(
        "/auth/callback/azure-ad-b2c", "cors"
    ) != failure_fingerprint("/auth/callback/azure-ad-b2c-v2", "cors")


def test_wip_commit_does_not_grant_repair_credit(tmp_path: Path) -> None:
    from nightly_e2e_repair import branch_closing_issues

    root = _setup_repo(tmp_path, "wip-repair")
    (root / "fix.py").write_text("FIXED = False\n")
    commit(root, "WIP: Fix #42")
    assert branch_closing_issues(root, "HEAD~1", []) == set()


def test_disabled_config_does_not_validate_retained_settings() -> None:
    from nightly_e2e import validate_nightly_config

    assert validate_nightly_config({"enabled": False, "retired_key": True}) is None


def test_offline_schedule_does_not_load_nightly_validation(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import whole_project

    root = _setup_repo(tmp_path, "offline-schedule")
    monkeypatch.setitem(sys.modules, "nightly_e2e_workflow", None)
    monkeypatch.setattr(whole_project, "NIGHTLY_UNCONFIGURED", [root])
    text = (
        "on:\n  schedule:\n    - cron: '0 3 * * MON'\njobs:\n  check:\n    steps:\n"
        "      - run: python3 .hooks/hard-eng.py nightly-e2e cors-check --responses results.json --origin https://app.example.test\n"
    )
    assert (
        whole_project.workflow_kinds(
            root, {".github/workflows/weekly.yml": text}, set()
        )
        == []
    )


def test_issue_lookup_stops_when_the_page_budget_is_exhausted(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import shipping
    from nightly_e2e import list_open_nightly_issues

    pages: list[str] = []

    def full_page(root: Path, *args: str) -> str:
        pages.append(args[-1])
        return (
            'HTTP/2.0 200 OK\nLink: <https://example.test/next>; rel="next"\n\n'
            + json.dumps([{"number": n} for n in range(1, 101)])
        )

    monkeypatch.setattr(shipping, "gh", full_page)
    with pytest.raises(ValueError, match="page budget"):
        list_open_nightly_issues(tmp_path)
    assert len(pages) == 5


@pytest.mark.parametrize(
    "header",
    ["X-API-Key", "x-auth-token", "X-Csrf-Token", "Proxy-Authorization"],
)
def test_plain_header_dump_hides_secret_headers(header: str) -> None:
    from nightly_e2e import scrub_text

    dump = f"GET /api HTTP/1.1\n{header}: staging-key-7f3a9c\nAccept: */*\n"
    cleaned = scrub_text(dump)
    assert "staging-key-7f3a9c" not in cleaned
    assert "Accept: */*" in cleaned


def test_empty_secret_header_keeps_the_next_line() -> None:
    from nightly_e2e import scrub_text

    cleaned = scrub_text("GET /api HTTP/1.1\nX-API-Key:\nAccept: */*\n")
    assert "Accept: */*" in cleaned


def test_yaml_list_cookie_header_values_are_scrubbed() -> None:
    from nightly_e2e import scrub_text

    cleaned = scrub_text(
        "set-cookie:\n- sid=staging-key-7f3a9c\n- theme=dark\nAccept: */*\n"
    )
    assert "staging-key-7f3a9c" not in cleaned
    assert "theme=dark" not in cleaned
    assert "Accept: */*" in cleaned


def test_header_with_a_value_keeps_the_next_list_item() -> None:
    from nightly_e2e import scrub_text

    cleaned = scrub_text(
        "- Authorization: staging-key-7f3a9c\n"
        "- Access-Control-Allow-Origin: https://app.example.test\n"
    )
    assert "staging-key-7f3a9c" not in cleaned
    assert "Access-Control-Allow-Origin: https://app.example.test" in cleaned


@pytest.mark.parametrize("after_colon", [" ", " # session cookies"])
def test_yaml_list_cookie_values_with_text_after_the_colon(after_colon: str) -> None:
    from nightly_e2e import scrub_text

    cleaned = scrub_text(
        f"Set-Cookie:{after_colon}\n- sid=staging-key-7f3a9c\nAccept: */*\n"
    )
    assert "staging-key-7f3a9c" not in cleaned
    assert "Accept: */*" in cleaned
