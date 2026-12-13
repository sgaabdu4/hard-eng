"""Round-2 regression tests for nightly E2E workflow contract, CORS boundaries, scrubbing, send caps, and repair-first edge cases."""

from __future__ import annotations

import json
import os
import subprocess
import urllib.error
import urllib.request
from argparse import Namespace
from email.message import Message
from io import BytesIO
from pathlib import Path
from typing import cast

import pytest
from conftest import commit, git, plan_document, ready_plan
from test_nightly_e2e import _run_cli, _setup_repo, _write_stub_forge


def test_workflow_contract_drift_timeouts_cron_scrub_and_opt_out(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import tool_setup
    import yaml
    from nightly_e2e import NightlyConfig, load_nightly_config, nightly_e2e_command
    from nightly_e2e_workflow import render_nightly_workflow, validate_nightly_workflow

    origin = "https://app.example.test"
    base_cfg: dict[str, object] = {
        "url": "https://staging.example.test",
        "schedule": "0 3 * * MON-FRI",
        "command": ["bash", "scripts/nightly-e2e.sh"],
        "cors_error_endpoints": [{"path": "/api/missing", "origin": origin}],
        "environment": "staging",
    }
    root = _setup_repo(tmp_path, "wf-r2", extra_gates={"nightly_e2e": base_cfg})
    cfg = load_nightly_config(root)
    assert cfg is not None and cfg["schedule"] == "0 3 * * MON-FRI"

    wf_text = render_nightly_workflow(cfg)
    assert "validate-workflow" in wf_text and "scrub_text" in wf_text
    parsed = cast(dict[str, object], yaml.safe_load(wf_text))
    jobs = cast(dict[str, dict[str, object]], parsed["jobs"])
    job = jobs["nightly-e2e"]
    steps = cast(list[dict[str, object]], job["steps"])
    suite_step = next(s for s in steps if s.get("id") == "suite")
    suite_to, job_to = suite_step.get("timeout-minutes"), job.get("timeout-minutes")
    assert isinstance(suite_to, int) and isinstance(job_to, int) and suite_to < job_to
    assert validate_nightly_workflow(root, cfg, wf_text) == []

    stale_url = wf_text.replace(
        "https://staging.example.test", "https://old.example.test"
    )
    assert any(
        "E2E_BASE_URL" in m for m in validate_nightly_workflow(root, cfg, stale_url)
    )
    stale_cron = wf_text.replace("0 3 * * MON-FRI", "0 4 * * *")
    assert any(
        "schedule" in m.lower()
        for m in validate_nightly_workflow(root, cfg, stale_cron)
    )

    empty_producer = cast(
        NightlyConfig, {**cfg, "command": [], "cors_error_endpoints": []}
    )
    with pytest.raises(ValueError, match="command|cors_error_endpoints"):
        render_nightly_workflow(empty_producer)

    commented_and_read = (
        "on:\n  schedule:\n    - cron: '0 3 * * MON-FRI'\npermissions: {}\njobs:\n"
        "  setup:\n    permissions: {}\n    steps:\n      - run: echo hi\n"
        "  nightly-e2e:\n    timeout-minutes: 30\n    permissions:\n      contents: read\n      issues: read\n"
        "    env:\n      E2E_BASE_URL: https://staging.example.test\n    steps:\n"
        "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1\n"
        "      - run: |\n          # python3 .hooks/hard-eng.py nightly-e2e file-issues --findings a.json\n"
        "        if: success() && always()\n"
        "      - run: |\n          # python3 .hooks/hard-eng.py e2e-cleanup\n"
        "        if: success() && always()\n"
    )
    problems = validate_nightly_workflow(root, cfg, commented_and_read)
    assert any("issues: write" in p for p in problems)
    assert any("file-issues" in p for p in problems)
    assert any("e2e-cleanup" in p for p in problems)

    renamed_job = wf_text.replace("  nightly-e2e:", "  other-job:")
    assert any(
        "nightly-e2e" in p for p in validate_nightly_workflow(root, cfg, renamed_job)
    )

    wf_path = root / ".github/workflows/nightly-e2e.yml"
    wf_path.parent.mkdir(parents=True, exist_ok=True)
    wf_path.write_text(wf_text)
    called_runtime: list[bool] = []
    monkeypatch.setattr(
        tool_setup, "ensure_python_runtime", lambda: called_runtime.append(True)
    )
    assert (
        nightly_e2e_command(root, Namespace(action="validate-workflow", write=False))
        == 0
    )
    assert called_runtime == [True]

    gates = json.loads((root / "hard-eng.gates.json").read_text())
    gates["nightly_e2e"] = {"enabled": False}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    res = _run_cli(root, "nightly-e2e", "validate-workflow")
    assert res.returncode == 1 and "delete" in res.stderr.lower()


def test_cors_boundaries_origin_error_status_empty_acao_retry_and_offline(
    tmp_path: Path,
) -> None:
    import nightly_e2e
    from nightly_e2e import (
        Finding,
        confirm_findings,
        evaluate_cors_response,
        evaluate_recorded_responses,
        probe_cors_error_endpoint,
        validate_nightly_config,
    )

    secret = "sk_" + "live_" + "1234567890abcdefghij"
    with pytest.raises(ValueError, match="secret"):
        validate_nightly_config(
            {"url": f"https://staging.example.test/gateway/{secret}/v1"}
        )
    with pytest.raises(ValueError, match="production|environment"):
        validate_nightly_config(
            {"url": "https://staging.example.test", "environment": "production"}
        )
    with pytest.raises(ValueError, match="origin"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [{"path": "/api/a"}],
            }
        )
    with pytest.raises(ValueError, match="origin|cross-origin"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {"path": "/api/a", "origin": "https://staging.example.test"}
                ],
            }
        )
    with pytest.raises(ValueError, match="'/'|authority|host"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {
                        "path": "//evil.example.test/p",
                        "origin": "https://app.example.test",
                    }
                ],
            }
        )

    origin = "https://app.example.test"
    empty_dup = evaluate_cors_response(
        "https://api.example.test/x",
        origin,
        404,
        [("Access-Control-Allow-Origin", ""), ("Access-Control-Allow-Origin", origin)],
    )
    assert empty_dup is not None and empty_dup.kind == "cors-invalid-on-error"

    def spa_200(
        _req: urllib.request.Request, _t: float
    ) -> tuple[int, list[tuple[str, str]]]:
        return 200, [("Content-Type", "text/html")]

    spa_hit = probe_cors_error_endpoint(
        "https://api.example.test",
        {"path": "/api/missing", "origin": origin},
        opener=spa_200,
    )
    assert spa_hit is not None and spa_hit.kind == "cors-probe-unexpected-status"
    opener = nightly_e2e._no_redirect_https_opener()
    redir_hdrs = Message()
    redir_hdrs["Location"] = "https://idp.example.test/login"
    with pytest.raises(urllib.error.HTTPError) as redir_err:
        opener.error(
            "http",
            urllib.request.Request("https://api.example.test/private"),
            BytesIO(b""),
            302,
            "Found",
            redir_hdrs,
        )
    assert redir_err.value.code == 302

    assert (
        evaluate_recorded_responses(
            [{"url": "https://api.example.test/same", "status": 404, "headers": {}}],
            origin,
        )
        == []
    )
    assert (
        len(
            evaluate_recorded_responses(
                [
                    {
                        "url": "https://api.example.test/cors",
                        "status": 404,
                        "headers": {},
                        "serves_cors": True,
                    }
                ],
                origin,
            )
        )
        == 1
    )

    timeout_f = Finding(
        "/api/a",
        "infra-error",
        "https://api.example.test/api/a",
        "Timeout",
        category="infra",
    )
    cors_f = Finding(
        "/api/a",
        "cors-missing-on-error",
        "https://api.example.test/api/a",
        "Missing",
        404,
    )
    res = confirm_findings([timeout_f], lambda _item: cors_f)
    assert res.confirmed == [] and len(res.transient_blips) == 1

    root = _setup_repo(tmp_path, "cors-offline")
    with pytest.raises(ValueError, match="origin"):
        nightly_e2e.nightly_e2e_command(
            root,
            Namespace(
                action="cors-check",
                responses=None,
                url="https://api.example.test/v1/fail",
                origin=None,
                out=None,
            ),
        )
    resp_file, out_file = tmp_path / "r.json", tmp_path / "o.json"
    resp_file.write_text(
        json.dumps(
            {
                "responses": [
                    {
                        "url": "https://api.example.test/v1/fail",
                        "status": 502,
                        "headers": {},
                        "origin": origin,
                        "serves_cors": True,
                    }
                ]
            }
        )
    )
    code = nightly_e2e.nightly_e2e_command(
        root,
        Namespace(
            action="cors-check",
            responses=resp_file,
            url=None,
            origin=None,
            out=out_file,
        ),
    )
    assert (
        code == 1
        and json.loads(out_file.read_text())["findings"][0]["confirmed"] is False
    )


def test_scrubbing_evidence_send_limit_label_and_strict_findings(
    tmp_path: Path,
) -> None:
    from nightly_e2e import (
        Finding,
        file_nightly_issues,
        format_issue_body,
        load_nightly_config,
        normalize_kind,
        scrub_text,
        scrub_url,
    )

    rel = scrub_text("GET /reset?token=resetSecret99&ok=1 failed")
    assert "resetSecret99" not in rel and "ok=1" in rel
    nested = scrub_url(
        "https://app.example.test/login?next=https%3A%2F%2Fapp.example.test%2Fcb%3Ftoken%3DnestedSecret88"
    )
    assert "nestedSecret88" not in nested
    webhook = (
        "https://hooks.slack.com/services/"
        + "T00000000/B00000000/"
        + "XXXXXXXXXXXXXXXXXXXXXXXX"
    )
    assert "XXXXXXXXXXXXXXXXXXXXXXXX" not in scrub_url(webhook)
    assert "kindSecret77" not in normalize_kind("err-/reset?token=kindSecret77")

    no_hdrs = Finding(
        "/api/a",
        "console-error",
        "https://staging.example.test/api/a",
        "Boom",
        status=500,
    )
    assert "Access-Control-Allow-Origin missing" not in format_issue_body(no_hdrs)

    root = _setup_repo(
        tmp_path,
        "filing-r2",
        extra_gates={
            "nightly_e2e": {
                "url": "https://staging.example.test",
                "max_issues_per_run": 1,
                "cors_error_endpoints": [
                    {"path": "/api/a", "origin": "https://app.example.test"}
                ],
            }
        },
    )
    cfg = load_nightly_config(root)
    assert cfg is not None

    fail_bin = tmp_path / "fail-bin"
    fail_log = _write_stub_forge(fail_bin, "gh", [], fail=True)
    orig_path = os.environ.get("PATH", "")
    os.environ["PATH"] = f"{fail_bin}{os.pathsep}{orig_path}"
    try:
        assert file_nightly_issues(root, cfg, []).filed == [] and not fail_log.exists()
    finally:
        os.environ["PATH"] = orig_path

    bin_dir = tmp_path / "triage-bin"
    gh_log = _write_stub_forge(
        bin_dir,
        "gh",
        [
            {
                "number": 10,
                "state": "open",
                "labels": [],
                "body": "Fingerprint: nightly-e2e:aaaaaaaaaaaa\n",
                "created_at": "TODAY",
            }
        ],
    )
    env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{orig_path}"}
    findings_f = tmp_path / "f.json"
    findings_f.write_text(
        json.dumps(
            {
                "findings": [
                    {
                        "route": "/orders",
                        "kind": "delete-reload-resurrection",
                        "url": "https://staging.example.test/orders",
                        "detail": "Resurrected",
                        "confirmed": True,
                        "retry_passed": True,
                    }
                ]
            }
        )
    )
    res = _run_cli(
        root, "nightly-e2e", "file-issues", "--findings", str(findings_f), env=env
    )
    assert res.returncode == 0
    calls = [json.loads(line) for line in gh_log.read_text().splitlines()]
    assert not any(c[:2] == ["issue", "create"] for c in calls)

    fresh_bin = tmp_path / "fresh-bin"
    fresh_log = _write_stub_forge(fresh_bin, "gh", [])
    fresh_env = {**os.environ, "PATH": f"{fresh_bin}{os.pathsep}{orig_path}"}
    res2 = _run_cli(
        root, "nightly-e2e", "file-issues", "--findings", str(findings_f), env=fresh_env
    )
    assert res2.returncode == 0
    fresh_calls = [json.loads(line) for line in fresh_log.read_text().splitlines()]
    assert any(c[:2] == ["issue", "create"] for c in fresh_calls)
    assert not any("--force" in c for c in fresh_calls)

    missing_kind = tmp_path / "bad-kind.json"
    missing_kind.write_text(
        json.dumps({"findings": [{"route": "/a", "rule": "legacy", "confirmed": True}]})
    )
    assert (
        _run_cli(
            root,
            "nightly-e2e",
            "file-issues",
            "--findings",
            str(missing_kind),
            env=fresh_env,
        ).returncode
        != 0
    )


def _assert_config_cache_reuse(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    import agent_hooks
    import gate_config
    import shipping
    from nightly_e2e import sync_nightly
    from project_files import NIGHTLY_CONFIGS, NIGHTLY_UNCONFIGURED

    with pytest.raises(TypeError):
        sync_nightly(tmp_path, None)

    ship_cfg: dict[str, object] = {
        "base": "develop",
        "checks": ["hard-eng"],
        "ui_paths": [],
        "ci_seconds": 600,
        "pre_push_seconds": 1800,
        "pre_push_checks": "ci",
        "pre_push_mutation_seconds": 0,
        "delivery": [],
    }
    dis_root = _setup_repo(
        tmp_path,
        "disabled-ship",
        extra_gates={"shipping": ship_cfg, "nightly_e2e": {"enabled": False}},
    )
    NIGHTLY_CONFIGS.clear()
    NIGHTLY_UNCONFIGURED[0] = None
    assert shipping.load_policy(dis_root) is not None
    assert NIGHTLY_UNCONFIGURED[0] is dis_root

    plain_root = _setup_repo(
        tmp_path, "plain-noyaml", extra_gates={"shipping": ship_cfg}
    )
    NIGHTLY_CONFIGS.clear()
    NIGHTLY_UNCONFIGURED[0] = None

    def yaml_missing_after_policy(r: Path, **_k: object) -> object:
        shipping.load_policy(r)
        raise ModuleNotFoundError("No module named 'yaml'", name="yaml")

    reopened: list[Path] = []

    def record_reopen(r: Path) -> None:
        reopened.append(r)

    with monkeypatch.context() as mp:
        mp.setattr(gate_config, "load_groups", yaml_missing_after_policy)
        mp.setattr("project_files.nightly_config_for", record_reopen)
        assert "no PyYAML" in agent_hooks.gate_status(plain_root) and reopened == []


def test_repair_first_revert_body_negation_fences_defer_prefix_docs_and_config_cache(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    from project_files import NIGHTLY_CONFIGS

    _assert_config_cache_reuse(tmp_path, monkeypatch)

    root = _setup_repo(
        tmp_path,
        "repair-r2",
        extra_gates={"nightly_e2e": {"url": "https://staging.example.test"}},
    )
    base_sha = git(root, "rev-parse", "HEAD").strip()
    bin_dir = tmp_path / "rf-bin"
    _write_stub_forge(
        bin_dir,
        "gh",
        [
            {"number": 42, "body": "Fingerprint: nightly-e2e:111111111111\n"},
            {"number": 99, "body": "Fingerprint: nightly-e2e:222222222222\n"},
        ],
    )
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")

    (root / "README.md").write_text("# Fixture docs typo fixed\n")
    commit(root, "Fix README typo")
    NIGHTLY_CONFIGS.clear()
    assert plans.validate_plans(root, base_sha, "Complete") == "Complete"

    plan_path = root / "PLAN.md"
    plan_path.write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: defer (#42), "Defer #42, fix #99 first."\n'
    )
    commit(root, "Start feature with partial deferral")
    with pytest.raises(ValueError, match="#99"):
        plans.validate_plans(root, base_sha, "Ready")

    _write_stub_forge(
        bin_dir,
        "gh",
        [{"number": 42, "body": "Fingerprint: nightly-e2e:111111111111\n"}],
    )
    plan_path.write_text(ready_plan(plan_document()) + "\n```md\nCloses #42\n```\n")
    (root / "README.md").write_text("# Change does not fix #42\n")
    commit(root, "Document behavior (does not fix #42)")
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Ready")

    (root / "README.md").write_text("# Real fix\n")
    git(root, "add", "-A")
    subprocess.run(
        ["git", "commit", "-m", "Fix staging CORS", "-m", "Closes #42"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    assert plans.validate_plans(root, base_sha, "Ready") == "Ready"
    subprocess.run(
        ["git", "revert", "--no-edit", "HEAD"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Ready")


def test_round3_closing_edge_cases(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    from nightly_e2e import (
        evaluate_recorded_responses,
        load_nightly_config,
        scrub_text,
        scrub_url,
    )
    from nightly_e2e_workflow import render_nightly_workflow, validate_nightly_workflow

    origin = "https://app.example.test"
    root = _setup_repo(
        tmp_path,
        "r3-wf",
        extra_gates={
            "nightly_e2e": {
                "url": "https://staging.example.test",
                "command": ["bash", "scripts/nightly-e2e.sh"],
                "cors_error_endpoints": [{"path": "/api/missing", "origin": origin}],
                "environment": "staging",
            }
        },
    )
    cfg = load_nightly_config(root)
    assert cfg is not None
    wf = render_nightly_workflow(cfg)

    stale_flag = wf.replace(
        "bash scripts/nightly-e2e.sh >",
        "bash scripts/nightly-e2e.sh --project legacy >",
    )
    assert any(
        "suite" in p.lower() for p in validate_nightly_workflow(root, cfg, stale_flag)
    )

    echo_cleanup = wf.replace(
        "python3 .hooks/hard-eng.py e2e-cleanup",
        'echo "python3 .hooks/hard-eng.py e2e-cleanup"',
    )
    assert any(
        "e2e-cleanup" in p for p in validate_nightly_workflow(root, cfg, echo_cleanup)
    )

    tight_timeout = wf.replace("timeout-minutes: 18", "timeout-minutes: 24").replace(
        "timeout-minutes: 16", "timeout-minutes: 24"
    )
    assert any(
        "timeout" in p.lower()
        for p in validate_nightly_workflow(root, cfg, tight_timeout)
    )

    assert "opaqueResetTok99" not in scrub_url(
        "https://staging.example.test/reset-password/opaqueResetTok99?email=a@b.test"
    )
    assert "opaqueResetTok88" not in scrub_text(
        "GET /reset-password/opaqueResetTok88?email=a@b.test failed"
    )
    assert (
        evaluate_recorded_responses(
            [
                {
                    "url": "https://api.example.test/v1/fail",
                    "status": 500,
                    "origin": origin,
                    "serves_cors": True,
                }
            ],
            origin,
        )
        == []
    )

    base_sha = git(root, "rev-parse", "HEAD").strip()
    bin_dir = tmp_path / "r3-bin"
    _write_stub_forge(
        bin_dir,
        "gh",
        [
            {"number": 42, "body": "Fingerprint: nightly-e2e:111111111111\n"},
            {"number": 99, "body": "Fingerprint: nightly-e2e:222222222222\n"},
        ],
    )
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    plan_path = root / "PLAN.md"
    plan_path.write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: waiting for #99 (#42), "Defer #42 only."\n'
    )
    commit(root, "Start work (This does not yet fix #42)")
    with pytest.raises(ValueError, match="#99"):
        plans.validate_plans(root, base_sha, "Ready")
    _write_stub_forge(
        bin_dir,
        "gh",
        [{"number": 42, "body": "Fingerprint: nightly-e2e:111111111111\n"}],
    )
    plan_path.write_text(ready_plan(plan_document()))
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Ready")
