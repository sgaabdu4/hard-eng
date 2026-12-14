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
    from nightly_e2e import NightlyConfig, load_nightly_config
    from nightly_e2e_workflow import (
        render_nightly_workflow,
        run_nightly_command,
        validate_nightly_workflow,
    )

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
        run_nightly_command(root, Namespace(action="validate-workflow", write=False))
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
    import https_open

    opener = https_open.https_opener(follow_redirects=False)
    assert not hasattr(nightly_e2e, "_no_redirect_https_opener")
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

    import nightly_e2e_workflow

    root = _setup_repo(tmp_path, "cors-offline")
    with pytest.raises(ValueError, match="origin"):
        nightly_e2e_workflow.run_nightly_command(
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
    code = nightly_e2e_workflow.run_nightly_command(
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
    assert res.returncode == 1
    calls = [json.loads(line) for line in gh_log.read_text().splitlines()]
    assert not any(c[:2] == ["issue", "create"] for c in calls)

    fresh_bin = tmp_path / "fresh-bin"
    fresh_log = _write_stub_forge(fresh_bin, "gh", [])
    fresh_env = {**os.environ, "PATH": f"{fresh_bin}{os.pathsep}{orig_path}"}
    res2 = _run_cli(
        root, "nightly-e2e", "file-issues", "--findings", str(findings_f), env=fresh_env
    )
    assert res2.returncode == 1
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


def _stub_issues(bin_dir: Path, nums: tuple[int, ...]) -> None:
    _write_stub_forge(
        bin_dir,
        "gh",
        [{"number": n, "body": f"Fingerprint: nightly-e2e:{n:012x}\n"} for n in nums],
    )


def _git_revert_head(root: Path) -> None:
    subprocess.run(
        ["git", "revert", "--no-edit", "HEAD"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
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
    _stub_issues(bin_dir, (42, 99))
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

    _stub_issues(bin_dir, (42,))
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
    _git_revert_head(root)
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
    with pytest.raises(ValueError, match="headers|incomplete"):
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

    base_sha = git(root, "rev-parse", "HEAD").strip()
    bin_dir = tmp_path / "r3-bin"
    _stub_issues(bin_dir, (42, 99))
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    plan_path = root / "PLAN.md"
    plan_path.write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: waiting for #99 (#42), "Defer #42 only."\n'
    )
    commit(root, "Start work (This does not yet fix #42)")
    with pytest.raises(ValueError, match="#99"):
        plans.validate_plans(root, base_sha, "Ready")
    _stub_issues(bin_dir, (42,))
    plan_path.write_text(ready_plan(plan_document()))
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Ready")


def _assert_round4_workflow_mutations(root: Path, cfg: object, wf: str) -> None:
    from nightly_e2e import NightlyConfig
    from nightly_e2e_workflow import validate_nightly_workflow

    typed_cfg = cast(NightlyConfig, cfg)
    no_cmd_cfg = cast(NightlyConfig, {**typed_cfg, "command": []})
    checks: list[tuple[NightlyConfig, str, str]] = [
        (no_cmd_cfg, wf, "suite"),
        (
            typed_cfg,
            wf.replace(
                '    - cron: "0 3 * * MON-FRI"',
                '    - cron: "0 3 * * MON-FRI"\n    - cron: "0 4 * * *"',
            ),
            "schedule",
        ),
        (
            typed_cfg,
            wf.replace(
                """bash scripts/nightly-e2e.sh --grep 'Checkout #42' >"$log" 2>&1""",
                "bash scripts/nightly-e2e.sh --grep 'Checkout #42'",
            ),
            "suite",
        ),
        (
            typed_cfg,
            wf.replace(
                'python3 .hooks/hard-eng.py e2e-cleanup >"$log" 2>&1',
                "python3 .hooks/hard-eng.py e2e-cleanup",
            ),
            "e2e-cleanup",
        ),
        (
            typed_cfg,
            wf.replace(
                'python3 .hooks/hard-eng.py e2e-cleanup >"$log" 2>&1',
                'python3 .hooks/hard-eng.py e2e-cleanup >"$log" 2>&1 || true',
            ),
            "e2e-cleanup",
        ),
        (
            typed_cfg,
            wf.replace(
                "      - name: Validate nightly_e2e workflow matches config",
                "      - uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020\n"
                "      - name: Validate nightly_e2e workflow matches config",
            ),
            "timeout",
        ),
        (
            typed_cfg,
            wf.replace(
                "      - name: Validate nightly_e2e workflow matches config",
                "      - uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020\n"
                "        timeout-minutes: 5\n"
                "      - name: Validate nightly_e2e workflow matches config",
            ),
            "timeout",
        ),
        (
            typed_cfg,
            wf.replace(
                ".hard-eng/nightly-cors-findings.json\n",
                ".hard-eng/other-cors.json\n",
                1,
            ),
            "cors",
        ),
        (
            typed_cfg,
            wf.replace(
                "HARD_ENG_NIGHTLY_FINDINGS: .hard-eng/nightly-suite-findings.json",
                "HARD_ENG_NIGHTLY_FINDINGS: .hard-eng/other-suite.json",
            ),
            "suite",
        ),
        (
            typed_cfg,
            wf.split("      - name: Fail job when nightly checks failed")[0],
            "fail",
        ),
        (
            typed_cfg,
            wf
            + "  helper:\n    runs-on: ubuntu-latest\n    permissions: {}\n    steps:\n      - run: echo ok\n",
            "helper",
        ),
    ]
    for check_cfg, text, needle in checks:
        assert any(
            needle in p.lower()
            for p in validate_nightly_workflow(root, check_cfg, text)
        )


def test_round4_workflow_opt_out_parity_scrub_timeouts_and_quoting(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import project_files
    import yaml
    from nightly_e2e import (
        NightlyConfig,
        load_nightly_config,
        validate_nightly_config,
    )
    from nightly_e2e_workflow import (
        render_nightly_workflow,
        run_nightly_command,
        validate_nightly_workflow,
    )
    from whole_project import validate_whole_project

    origin = "https://app.example.test"
    base_cfg: dict[str, object] = {
        "url": "https://staging.example.test",
        "schedule": "0 3 * * MON-FRI",
        "command": ["bash", "scripts/nightly-e2e.sh", "--grep", "Checkout #42"],
        "cors_error_endpoints": [{"path": "/api/missing", "origin": origin}],
        "environment": "staging",
    }
    root = _setup_repo(tmp_path, "r4-wf", extra_gates={"nightly_e2e": base_cfg})
    cfg = load_nightly_config(root)
    assert cfg is not None
    wf = render_nightly_workflow(cfg)
    assert "HE-SEND-LIMIT" in wf.split("id: cors", 1)[1].split("id: suite", 1)[0]
    assert validate_nightly_workflow(root, cfg, wf) == []

    multi_cfg = cast(
        NightlyConfig,
        {**cfg, "command": ["bash", "-c", "npm ci\n# prep\nnpm test"]},
    )
    multi_wf = render_nightly_workflow(multi_cfg)
    assert isinstance(yaml.safe_load(multi_wf), dict)
    assert validate_nightly_workflow(root, multi_cfg, multi_wf) == []
    with pytest.raises(ValueError, match="cron|once"):
        validate_nightly_config(
            {"url": "https://staging.example.test", "schedule": "0 */6 * * *"}
        )
    _assert_round4_workflow_mutations(root, cfg, wf)

    wf_path = root / ".github/workflows/nightly-e2e.yml"
    wf_path.parent.mkdir(parents=True, exist_ok=True)
    wf_path.write_text(wf)
    new_wf = root / ".github/workflows/nightly-staging.yml"
    gates = json.loads((root / "hard-eng.gates.json").read_text())
    cast(dict[str, object], gates["nightly_e2e"])["workflow"] = (
        ".github/workflows/nightly-staging.yml"
    )
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    new_cfg = load_nightly_config(root)
    assert new_cfg is not None
    new_wf.write_text(render_nightly_workflow(new_cfg))
    monkeypatch.setenv("GITHUB_EVENT_NAME", "schedule")
    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF",
        "org/app/.github/workflows/nightly-e2e.yml@refs/heads/main",
    )
    assert (
        run_nightly_command(root, Namespace(action="validate-workflow", write=False))
        == 1
    )
    monkeypatch.delenv("GITHUB_EVENT_NAME", raising=False)
    monkeypatch.delenv("GITHUB_WORKFLOW_REF", raising=False)
    assert any("nightly-e2e.yml" in p for p in validate_nightly_workflow(root, new_cfg))
    new_wf.unlink()

    gates["nightly_e2e"] = {"enabled": False}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    commit(root, "Disable nightly_e2e without deleting workflow")
    assert project_files.register_nightly(root, {"enabled": False}) is None
    with pytest.raises(ValueError, match="delete"):
        validate_whole_project(root)
    del gates["nightly_e2e"]
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    commit(root, "Remove nightly_e2e without deleting workflow")
    with pytest.raises(ValueError, match="delete"):
        validate_whole_project(root)


def _assert_round4_repair_first(
    tmp_path: Path, root: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import project_files

    base_sha = git(root, "rev-parse", "HEAD").strip()
    bin_dir = tmp_path / "r4-bin"
    _stub_issues(bin_dir, (42,))
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")

    (root / "app.py").write_text("VALUE = 1\n")
    commit(root, "Small product change without fixing nightly issue")
    project_files.NIGHTLY_CONFIGS.clear()
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Complete")

    (root / "app.py").write_text("VALUE = 2\n")
    commit(root, "Partially fixes #42")
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Complete")

    (root / "app.py").write_text("VALUE = 3\n")
    commit(root, "Fix staging failure\n\nCloses #42")
    assert plans.validate_plans(root, base_sha, "Complete") == "Complete"
    _git_revert_head(root)
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Complete")
    _git_revert_head(root)
    assert plans.validate_plans(root, base_sha, "Complete") == "Complete"

    (root / "app.py").write_text("VALUE = 4\n")
    commit(root, "Separate work")
    base2 = git(root, "rev-parse", "HEAD~1").strip()
    (root / "PLAN.md").write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: wait for the "preview freeze" (#42), "Defer #42 until launch."\n'
    )
    commit(root, "Add plan with quoted term in deferral reason")
    assert plans.validate_plans(root, base2, "Ready") == "Ready"


def test_round4_scrubbing_cors_send_limits_repair_first_and_hooks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import nightly_e2e
    import project_files
    from conftest import SOURCE
    from nightly_e2e import (
        failure_fingerprint,
        normalize_route,
        scrub_text,
        scrub_url,
        validate_nightly_config,
    )

    assert not hasattr(nightly_e2e, "_evaluate_recorded")
    assert not hasattr(project_files, "record_nightly_config")

    django_url = "https://staging.example.test/accounts/reset/MjQ/c1a2b3-secretTok/"
    cleaned_django = scrub_url(django_url)
    assert "MjQ" not in cleaned_django and "c1a2b3-secretTok" not in cleaned_django
    norm_once = normalize_route(django_url)
    assert normalize_route(norm_once) == norm_once
    assert failure_fingerprint(
        norm_once, "cors-missing-on-error"
    ) == failure_fingerprint(django_url, "cors-missing-on-error")
    assert scrub_text(scrub_text(f"GET {django_url} failed")) == scrub_text(
        f"GET {django_url} failed"
    )

    json_log = (
        '{"password": "opaque-pass-value", "cookie": "sid=opaqueCookie99", '
        '"authorization": "OpaqueScheme xyz123", "ok": "visible"}'
    )
    scrubbed_json = scrub_text(json_log)
    for leaked in ("opaque-pass-value", "opaqueCookie99", "xyz123"):
        assert leaked not in scrubbed_json
    assert "visible" in scrubbed_json and scrub_text(scrubbed_json) == scrubbed_json

    with pytest.raises(ValueError, match="cross-origin|origin"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {"path": "/api/a", "origin": "https://staging.example.test:443"}
                ],
            }
        )
    with pytest.raises(ValueError, match="10|HE-SEND-LIMIT"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {"path": f"/api/p{i}", "origin": "https://app.example.test"}
                    for i in range(11)
                ],
            }
        )
    audit_doc = (SOURCE / ".agents/skills/e2e/references/audit-nightly.md").read_text(
        encoding="utf-8"
    )
    assert any(
        "HE-SEND-LIMIT" in line and "cors_error_endpoints" in line
        for line in audit_doc.splitlines()
    )

    import nightly_e2e_workflow

    root = _setup_repo(
        tmp_path,
        "r4-rf",
        extra_gates={"nightly_e2e": {"url": "https://staging.example.test"}},
    )
    with pytest.raises(ValueError, match="cross-origin|origin"):
        nightly_e2e_workflow.run_nightly_command(
            root,
            Namespace(
                action="cors-check",
                responses=None,
                url="https://staging.example.test/api/a",
                origin="https://staging.example.test:443",
                out=None,
            ),
        )
    missing_hdrs = tmp_path / "missing-hdrs.json"
    missing_hdrs.write_text(
        json.dumps(
            {
                "responses": [
                    {
                        "url": "https://api.example.test/v1/fail",
                        "status": 500,
                        "origin": "https://app.example.test",
                        "serves_cors": True,
                    }
                ]
            }
        )
    )
    assert (
        _run_cli(
            root, "nightly-e2e", "cors-check", "--responses", str(missing_hdrs)
        ).returncode
        != 0
    )
    confirmed_rec, out_rec = tmp_path / "conf-rec.json", tmp_path / "conf-out.json"
    confirmed_rec.write_text(
        json.dumps(
            {
                "responses": [
                    {
                        "url": "https://api.example.test/v1/fail",
                        "status": 502,
                        "headers": {},
                        "origin": "https://app.example.test",
                        "serves_cors": True,
                        "confirmed": True,
                    }
                ]
            }
        )
    )
    assert (
        nightly_e2e_workflow.run_nightly_command(
            root,
            Namespace(
                action="cors-check",
                responses=confirmed_rec,
                url=None,
                origin=None,
                out=out_rec,
            ),
        )
        == 1
    )
    assert json.loads(out_rec.read_text())["findings"][0]["confirmed"] is False
    _assert_round4_repair_first(tmp_path, root, monkeypatch)
