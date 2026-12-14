"""Round-5 regression tests for nightly workflow identity/order/contract, path canonicalization, scrubbing, reverts, and JS docs."""

from __future__ import annotations

import os
import subprocess
from argparse import ArgumentParser, Namespace
from pathlib import Path
from typing import cast

import pytest
from conftest import commit, git
from test_nightly_e2e import _setup_repo
from test_nightly_e2e_workflow import _stub_issues


def _assert_workflow_contract_round5(root: Path, cfg: object, wf: str) -> None:
    from nightly_e2e import NightlyConfig
    from nightly_e2e_workflow import validate_nightly_workflow

    typed = cast(NightlyConfig, cfg)
    push_trigger = wf.replace(
        "on:\n  schedule:\n", "on:\n  push:\n    branches: [main]\n  schedule:\n"
    )
    cat_suite = wf.replace(
        "          rc=$?\n", '          cat "$log"\n          rc=$?\n', 1
    )
    cat_cleanup = wf.replace(
        "python3 .hooks/hard-eng.py e2e-cleanup |& ",
        "python3 .hooks/hard-eng.py e2e-cleanup 2>&1\n          ",
    )
    drop_cors_arg = wf.replace(
        'python3 .hooks/hard-eng.py nightly-e2e file-issues --findings "${files[@]}"',
        "python3 .hooks/hard-eng.py nightly-e2e file-issues --findings .hard-eng/nightly-suite-findings.json",
    )
    expr_validate = wf.replace(
        "        id: validate\n",
        "        id: validate\n        continue-on-error: ${{ vars.NIGHTLY_SOFT_FAIL == 'true' }}\n",
    )
    expr_cleanup = wf.replace(
        "      - name: Verify no tagged E2E leftovers remain\n",
        "      - name: Verify no tagged E2E leftovers remain\n        continue-on-error: ${{ vars.NIGHTLY_SOFT_FAIL == 'true' }}\n",
    )
    expr_fail = wf.replace(
        "      - name: Fail job when nightly checks failed\n",
        "      - name: Fail job when nightly checks failed\n        continue-on-error: ${{ vars.NIGHTLY_SOFT_FAIL == 'true' }}\n",
    )
    suite_idx = wf.index("      - name: Run deterministic nightly E2E suite\n")
    file_idx = wf.index("      - name: File deduplicated nightly E2E issues\n")
    reordered = wf[:suite_idx] + wf[file_idx:] + wf[suite_idx:file_idx]
    for mutated, needle in (
        (push_trigger, "schedule"),
        (cat_suite, "suite"),
        (cat_cleanup, "e2e-cleanup"),
        (drop_cors_arg, "file-issues"),
        (expr_validate, "validate"),
        (expr_cleanup, "e2e-cleanup"),
        (expr_fail, "fail"),
        (reordered, "order"),
    ):
        assert any(
            needle in p.lower() for p in validate_nightly_workflow(root, typed, mutated)
        )


def test_round5_workflow_identity_markers_order_soft_fail_and_canonical_paths(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import deliver
    from nightly_e2e import (
        MAX_CORS_PROBES,
        NightlyConfig,
        load_nightly_config,
        validate_nightly_config,
    )
    from nightly_e2e_workflow import (
        nightly_workflow_hits,
        render_nightly_workflow,
        run_nightly_command,
        validate_nightly_workflow,
    )
    from whole_project import validate_whole_project

    assert MAX_CORS_PROBES <= 10
    parser = ArgumentParser()
    sub = parser.add_subparsers(dest="command")
    deliver.add_deliver_commands(sub.add_parser)
    with pytest.raises(SystemExit):
        parser.parse_args(["nightly-e2e", "validate-workflow", "--workflow", "x.yml"])

    origin = "https://app.example.test"
    base_cfg: dict[str, object] = {
        "url": "https://staging.example.test",
        "schedule": "0 3 * * MON-FRI",
        "workflow": "./.github/workflows/nightly-e2e.yml",
        "command": [
            "bash",
            "-c",
            "npm test\npython3 .hooks/hard-eng.py nightly-e2e cors-check --responses r.json --origin https://app.example.test",
        ],
        "cors_error_endpoints": [{"path": "/api/missing", "origin": origin}],
        "environment": "staging",
    }
    root = _setup_repo(tmp_path, "r5-wf", extra_gates={"nightly_e2e": base_cfg})
    cfg = load_nightly_config(root)
    assert cfg is not None and cfg["workflow"] == ".github/workflows/nightly-e2e.yml"
    wf = render_nightly_workflow(cfg)
    assert "--workflow" not in wf and "github.run_attempt" not in wf
    wf_path = root / ".github/workflows/nightly-e2e.yml"
    wf_path.parent.mkdir(parents=True, exist_ok=True)
    wf_path.write_text(wf)
    assert validate_nightly_workflow(root, cfg) == []

    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF",
        "org/app/.github/workflows/hard-eng.yml@refs/pull/1/merge",
    )
    monkeypatch.setenv("GITHUB_EVENT_NAME", "pull_request")
    assert nightly_workflow_hits(root, {".github/workflows/nightly-e2e.yml": wf}) == []
    assert validate_nightly_workflow(root, cfg, wf) == []
    assert (
        run_nightly_command(root, Namespace(action="validate-workflow", write=False))
        == 0
    )

    monkeypatch.setenv("GITHUB_EVENT_NAME", "schedule")
    old_nightly = wf_path.with_name("old-nightly.yml")
    old_nightly.write_text(wf)
    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF",
        "org/app/.github/workflows/old-nightly.yml@refs/heads/main",
    )
    assert (
        run_nightly_command(root, Namespace(action="validate-workflow", write=False))
        == 1
    )
    monkeypatch.delenv("GITHUB_EVENT_NAME", raising=False)
    monkeypatch.delenv("GITHUB_WORKFLOW_REF", raising=False)
    old_nightly.unlink()

    _assert_workflow_contract_round5(root, cfg, wf)

    unrelated = _setup_repo(
        tmp_path, "r5-unrelated", extra_gates={"nightly_e2e": {"enabled": False}}
    )
    other_wf = unrelated / ".github/workflows/triage.yml"
    other_wf.parent.mkdir(parents=True, exist_ok=True)
    other_wf.write_text(
        "name: Triage\non: issues\njobs:\n  nightly-e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo nightly-e2e\n"
    )
    commit(unrelated, "Add unrelated workflow mentioning nightly-e2e")
    validate_whole_project(unrelated)
    assert (
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {"path": f"/api/p{i}", "origin": origin} for i in range(10)
                ],
            }
        )
        is not None
    )
    with pytest.raises(ValueError, match="10|HE-SEND-LIMIT"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {"path": f"/api/p{i}", "origin": origin} for i in range(11)
                ],
            }
        )
    raw_cfg = cast(
        NightlyConfig, {**cfg, "workflow": "./.github/workflows/nightly-e2e.yml"}
    )
    assert validate_nightly_workflow(root, raw_cfg) == []


def test_round5_scrubbing_routes_reverts_partial_and_js_markdown(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import project_files
    from nightly_e2e import failure_fingerprint, normalize_route, scrub_text

    login_json = (
        '{"token": "opaqueLoginTok99", "password": "don\'t-leak-suffix", "ok": "yes"}'
    )
    cleaned = scrub_text(login_json)
    for leaked in ("opaqueLoginTok99", "don't", "leak-suffix"):
        assert leaked not in cleaned
    assert "yes" in cleaned and scrub_text(cleaned) == cleaned

    assert normalize_route("/sessions/current/refresh") != normalize_route(
        "/sessions/current/revoke"
    )
    assert failure_fingerprint(
        "/sessions/current/refresh", "cors-missing-on-error"
    ) != failure_fingerprint("/sessions/current/revoke", "cors-missing-on-error")
    assert normalize_route("/sessions/sess9988/refresh") == (
        "/sessions/[redacted-secret]/refresh"
    )
    assert normalize_route("/sessions/sess9988/revoke") == (
        "/sessions/[redacted-secret]/revoke"
    )

    root = _setup_repo(
        tmp_path,
        "r5-rf",
        extra_gates={
            "packages": [
                {
                    "path": "web",
                    "language": "javascript",
                    "checks": [{"name": "ok", "command": ["true"]}],
                }
            ],
            "nightly_e2e": {"url": "https://staging.example.test"},
        },
    )
    (root / "web/pages").mkdir(parents=True)
    (root / "web/pages/pricing.md").write_text("# Pricing\n")
    commit(root, "Add JS markdown page")
    (root / "old_fix.txt").write_text("v1\n")
    commit(root, "Old staging fix\n\nCloses #42")
    old_fix_sha = git(root, "rev-parse", "HEAD").strip()
    base_sha = old_fix_sha

    bin_dir = tmp_path / "r5-bin"
    _stub_issues(bin_dir, (42,))
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    project_files.NIGHTLY_CONFIGS.clear()
    project_files.NIGHTLY_UNCONFIGURED[0] = None

    (root / "web/pages/pricing.md").write_text("# Pricing v2\n")
    commit(root, "Update JS-owned markdown page")
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Complete")

    subprocess.run(
        ["git", "revert", "--no-edit", old_fix_sha],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    (root / "web/pages/pricing.md").write_text("# Pricing v3\n")
    commit(root, "Repair partial refunds — Closes #42")
    assert plans.validate_plans(root, base_sha, "Complete") == "Complete"


def _assert_round6_workflow_guards(root: Path, cfg: object, wf: str) -> None:
    from nightly_e2e import NightlyConfig
    from nightly_e2e_workflow import validate_nightly_workflow

    typed = cast(NightlyConfig, cfg)
    ten_cfg = cast(
        NightlyConfig,
        {
            **typed,
            "cors_error_endpoints": [
                {"path": f"/api/p{i}", "origin": "https://app.example.test"}
                for i in range(10)
            ],
        },
    )
    cases = (
        (
            typed,
            wf.replace("        id: cors\n", "        id: cors\n        if: false\n"),
            "cors",
        ),
        (
            typed,
            wf.replace(
                "        id: validate\n", "        id: validate\n        if: false\n"
            ),
            "validate",
        ),
        (
            typed,
            wf.replace("        id: suite\n", "        id: suite\n        if: false\n"),
            "suite",
        ),
        (
            typed,
            wf.replace(
                "    timeout-minutes: 30\n",
                "    timeout-minutes: 30\n    if: false\n",
            ),
            "if",
        ),
        (
            typed,
            wf.replace(
                "    timeout-minutes: 30\n",
                "    timeout-minutes: 30\n    continue-on-error: ${{ vars.SOFT == 'true' }}\n",
            ),
            "continue-on-error",
        ),
        (
            typed,
            wf.replace(
                "          persist-credentials: false\n",
                "          persist-credentials: false\n          ref: develop\n",
            ),
            "checkout",
        ),
        (
            typed,
            wf.replace(
                "          NIGHTLY_VALIDATION_OUTCOME: ${{ steps.validate.outcome }}\n",
                "          NIGHTLY_VALIDATION_OUTCOME: ${{ steps.validate.outcome }}\n          HARD_ENG_E2E_RUN_ID: other\n",
            ),
            "e2e-cleanup",
        ),
        (
            ten_cfg,
            wf.replace("        timeout-minutes: 5\n", "        timeout-minutes: 2\n"),
            "timeout",
        ),
    )
    for check_cfg, mutated, needle in cases:
        assert any(
            needle in p.lower()
            for p in validate_nightly_workflow(root, check_cfg, mutated)
        )


def _assert_round6_cache_and_config(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    import gate_config
    import nightly_e2e
    import project_files
    from nightly_e2e import validate_nightly_config

    assert not hasattr(project_files, "register_nightly_text")
    assert not hasattr(nightly_e2e, "_forge_issue_items")

    null_repo = _setup_repo(tmp_path, "r6-null", extra_gates={"nightly_e2e": None})
    with project_files.keeping("records"):
        project_files.kept_text(null_repo / "hard-eng.gates.json")
        with pytest.raises(TypeError, match="object"):
            gate_config.load_groups(null_repo, starting=True)

    unconf = _setup_repo(tmp_path, "r6-unconf")
    project_files.NIGHTLY_UNCONFIGURED[0] = None
    with project_files.keeping("records"):
        project_files.kept_text(unconf / "hard-eng.gates.json")
        gate_config.load_groups(unconf, starting=True)
        assert project_files.NIGHTLY_UNCONFIGURED[0] == unconf

    dis_repo = _setup_repo(
        tmp_path, "r6-dis", extra_gates={"nightly_e2e": {"enabled": False}}
    )
    orig_loads, calls = json.loads, 0

    def counting_loads(s: str) -> object:
        nonlocal calls
        calls += 1
        return orig_loads(s)

    monkeypatch.setattr(project_files.json, "loads", counting_loads)
    project_files.parse_project_text(
        (dis_repo / "hard-eng.gates.json").read_text(),
        "hard-eng.gates.json",
        counting_loads,
        root=dis_repo,
    )
    assert calls == 1

    with pytest.raises(ValueError, match="literal|expression"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "environment": "${{ vars.DEPLOY_ENV }}",
            }
        )
    with pytest.raises(ValueError, match="credential|query|secret"):
        validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {
                        "path": "/api/search?api_key=opaque123",
                        "origin": "https://app.example.test",
                    }
                ],
            }
        )


def test_round6_cache_workflows_guards_checkout_and_config(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from nightly_e2e import load_nightly_config
    from nightly_e2e_workflow import (
        nightly_workflow_hits,
        render_nightly_workflow,
        run_nightly_command,
        validate_nightly_workflow,
    )
    from whole_project import validate_whole_project

    _assert_round6_cache_and_config(tmp_path, monkeypatch)

    origin = "https://app.example.test"
    root = _setup_repo(
        tmp_path,
        "r6-wf",
        extra_gates={
            "nightly_e2e": {
                "url": "https://staging.example.test/preview/shop",
                "command": ["bash", "scripts/nightly-e2e.sh"],
                "cors_error_endpoints": [{"path": "/api/missing", "origin": origin}],
                "environment": "staging",
            }
        },
    )
    cfg = load_nightly_config(root)
    assert cfg is not None
    wf = render_nightly_workflow(cfg)
    assert validate_nightly_workflow(root, cfg, wf) == []
    _assert_round6_workflow_guards(root, cfg, wf)

    wf_path = root / ".github/workflows/nightly-e2e.yml"
    wf_path.parent.mkdir(parents=True, exist_ok=True)
    wf_path.write_text(wf)
    pr_cors_wf = (
        "name: PR CORS\non: pull_request\njobs:\n  check:\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: python3 .hooks/hard-eng.py nightly-e2e cors-check --responses r.json --origin https://app.example.test\n"
    )
    (root / ".github/workflows/pr-cors.yml").write_text(pr_cors_wf)
    assert (
        nightly_workflow_hits(root, {".github/workflows/pr-cors.yml": pr_cors_wf}) == []
    )
    assert validate_nightly_workflow(root, cfg) == []

    for k, v in (
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "schedule"),
        ("GITHUB_WORKSPACE", str(root)),
        ("GITHUB_REPOSITORY", "org/app"),
        ("GITHUB_SHA", "0" * 40),
        (
            "GITHUB_WORKFLOW_REF",
            "org/app/.github/workflows/nightly-e2e.yml@refs/heads/main",
        ),
    ):
        monkeypatch.setenv(k, v)
    with pytest.raises(ValueError, match="GITHUB_SHA|checkout"):
        run_nightly_command(root, Namespace(action="validate-workflow", write=False))
    for k in (
        "GITHUB_ACTIONS",
        "GITHUB_EVENT_NAME",
        "GITHUB_WORKSPACE",
        "GITHUB_REPOSITORY",
        "GITHUB_SHA",
        "GITHUB_WORKFLOW_REF",
    ):
        monkeypatch.delenv(k, raising=False)

    folded = _setup_repo(
        tmp_path, "r6-folded", extra_gates={"nightly_e2e": {"enabled": False}}
    )
    folded_wf = folded / ".github/workflows/custom.yml"
    folded_wf.parent.mkdir(parents=True, exist_ok=True)
    folded_wf.write_text(
        "name: Folded\non:\n  schedule:\n    - cron: '0 3 * * *'\njobs:\n  nightly-e2e:\n"
        "    runs-on: ubuntu-latest\n    steps:\n      - run: >\n          python3 .hooks/hard-eng.py\n"
        "          nightly-e2e\n          cors-check\n"
    )
    commit(folded, "Add folded nightly workflow while disabled")
    with pytest.raises(ValueError, match="delete"):
        validate_whole_project(folded)


def _assert_round6_scrubbing_and_base_path() -> None:
    import json

    from nightly_e2e import (
        CorsProbeSpec,
        failure_fingerprint,
        normalize_route,
        probe_cors_error_endpoint,
        scrub_text,
    )

    arr_log = (
        '{"set-cookie": ["sid=opaqueArr1; HttpOnly", "csrf=opaqueArr2"], "ok": "1"}'
    )
    cleaned_arr = scrub_text(arr_log)
    assert "opaqueArr1" not in cleaned_arr and "opaqueArr2" not in cleaned_arr
    assert scrub_text(cleaned_arr) == cleaned_arr
    esc_arr = json.dumps({"h": json.dumps({"set-cookie": ["sid=opaqueEscArr1"]})})
    assert "opaqueEscArr1" not in scrub_text(esc_arr)

    nested_body = json.dumps(
        {"body": json.dumps({"password": 'a"secretSuffix99', "ok": "1"})}
    )
    cleaned_nested = scrub_text(nested_body)
    assert "secretSuffix99" not in cleaned_nested and "ok" in cleaned_nested
    bs_body = json.dumps({"body": json.dumps({"password": "end\\", "ok": "keepMe"})})
    cleaned_bs = scrub_text(bs_body)
    assert "end" not in cleaned_bs and "keepMe" in cleaned_bs

    ipv6_msg = "HTTP 404 lacks Access-Control-Allow-Origin for https://[2001:db8::1]:8443/api?token=ipv6Tok99"
    cleaned_v6 = scrub_text(ipv6_msg)
    assert "[2001:db8::1]:8443" in cleaned_v6 and "ipv6Tok99" not in cleaned_v6

    assert normalize_route("/auth/callback/oauth2") != normalize_route(
        "/auth/callback/saml2"
    )
    assert failure_fingerprint(
        "/auth/callback/oauth2", "cors-missing-on-error"
    ) != failure_fingerprint("/auth/callback/saml2", "cors-missing-on-error")

    base_url = "https://staging.example.test/preview/shop"
    spec: CorsProbeSpec = {"path": "/api/missing", "origin": "https://app.example.test"}
    hit = probe_cors_error_endpoint(
        base_url,
        spec,
        opener=lambda _r, _t: (404, [("content-type", "application/json")]),
    )
    unexp = probe_cors_error_endpoint(
        base_url, spec, opener=lambda _r, _t: (200, [("content-type", "text/html")])
    )
    infra = probe_cors_error_endpoint(
        base_url, spec, opener=lambda _r, _t: (_ for _ in ()).throw(OSError("down"))
    )
    assert all(
        item is not None and item.route == "/preview/shop/api/missing"
        for item in (hit, unexp, infra)
    )


def test_round6_scrubbing_ipv6_base_path_outage_partial_and_revert_fix(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import project_files
    from conftest import plan_document, ready_plan
    from test_nightly_e2e import _write_stub_forge

    _assert_round6_scrubbing_and_base_path()

    root = _setup_repo(
        tmp_path,
        "r6-rf",
        extra_gates={"nightly_e2e": {"url": "https://staging.example.test"}},
    )
    (root / "bad.txt").write_text("bad\n")
    commit(root, "Bad base deploy")
    bad_sha = git(root, "rev-parse", "HEAD").strip()

    fail_bin = tmp_path / "r6-fail"
    _write_stub_forge(fail_bin, "gh", [], fail=True)
    monkeypatch.setenv("PATH", f"{fail_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    project_files.NIGHTLY_CONFIGS.clear()
    project_files.NIGHTLY_UNCONFIGURED[0] = None
    (root / "PLAN.md").write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: waiting for the "preview freeze" (#42)\n'
    )
    with pytest.raises(ValueError, match="could not check open"):
        plans.validate_plans(root, bad_sha, "Ready")

    open_bin = tmp_path / "r6-open"
    _stub_issues(open_bin, (42,))
    monkeypatch.setenv("PATH", f"{open_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    (root / "PLAN.md").write_text(ready_plan(plan_document()))
    (root / "app.py").write_text("X = 1\n")
    commit(root, "Fix #42 (partial)")
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, bad_sha, "Ready")

    subprocess.run(
        ["git", "revert", "--no-commit", bad_sha],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    subprocess.run(
        [
            "git",
            "commit",
            "-m",
            'Revert "Bad base deploy"',
            "-m",
            f"This reverts commit {bad_sha}.\n\nCloses #42",
        ],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    assert plans.validate_plans(root, bad_sha, "Ready") == "Ready"


def _assert_round7_workflow_mutations(root: Path, cfg: object, wf: str) -> None:
    from nightly_e2e import NightlyConfig
    from nightly_e2e_workflow import validate_nightly_workflow

    typed = cast(NightlyConfig, cfg)
    cases = (
        (
            wf.replace("        with:\n          persist-credentials: false\n", ""),
            "checkout",
        ),
        (
            wf.replace(
                "    runs-on: ubuntu-latest\n",
                "    runs-on: ubuntu-latest\n    strategy:\n      matrix:\n        browser: [chromium, webkit]\n",
            ),
            "strategy",
        ),
        (
            wf.replace(
                "      - name: File deduplicated nightly E2E issues\n",
                "      - name: File deduplicated nightly E2E issues\n        working-directory: web\n",
            ),
            "file-issues",
        ),
        (
            wf.replace(
                "    runs-on: ubuntu-latest\n",
                "    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: web\n",
            ),
            "working-directory",
        ),
        (
            wf.replace(
                "      - name: File deduplicated nightly E2E issues\n",
                "      - name: Debug raw report\n        timeout-minutes: 1\n        run: cat .hard-eng/nightly-suite-findings.json\n"
                "      - name: File deduplicated nightly E2E issues\n",
            ),
            "report",
        ),
    )
    for mutated, needle in cases:
        assert any(
            needle in p.lower() for p in validate_nightly_workflow(root, typed, mutated)
        )


def _assert_round7_zero_work_and_disabled(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import sys

    import gate_config
    import nightly_e2e_workflow as nwf
    import project_files
    import shipping
    from whole_project import validate_whole_project

    unconf = _setup_repo(tmp_path, "r7-unconf")
    pr_cors = unconf / ".github/workflows/pr-cors.yml"
    pr_cors.parent.mkdir(parents=True, exist_ok=True)
    pr_cors.write_text(
        "name: PR CORS\non: pull_request\njobs:\n  c:\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: python3 .hooks/hard-eng.py nightly-e2e cors-check --responses r.json --origin https://app.example.test\n"
    )
    commit(unconf, "Add PR offline CORS check without nightly_e2e")
    gate_config.load_groups(unconf, starting=True)
    sys.modules.pop("nightly_e2e_workflow", None)
    validate_whole_project(unconf)
    assert "nightly_e2e_workflow" not in sys.modules

    own_dis = _setup_repo(
        tmp_path, "r7-own-dis", extra_gates={"nightly_e2e": {"enabled": False}}
    )
    own_wf = own_dis / ".github/workflows/nightly-e2e.yml"
    own_wf.parent.mkdir(parents=True, exist_ok=True)
    own_wf.write_text(
        "name: Custom\non:\n  schedule:\n    - cron: '0 4 * * *'\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: npm run e2e\n"
    )
    with pytest.raises(ValueError, match="not enabled"):
        nwf.run_nightly_command(
            own_dis, Namespace(action="validate-workflow", write=False)
        )

    ship_dis = _setup_repo(
        tmp_path,
        "r7-ship-dis",
        extra_gates={
            "shipping": {
                "base": "develop",
                "checks": ["hard-eng"],
                "ui_paths": [],
                "ci_seconds": 600,
                "pre_push_seconds": 1800,
                "pre_push_checks": "local",
                "pre_push_mutation_seconds": 0,
                "delivery": [],
            },
            "nightly_e2e": {"enabled": False},
        },
    )
    reg_calls = 0
    orig_reg = project_files.register_nightly

    def count_reg(r: Path, raw: object, *, once: bool = False) -> object:
        nonlocal reg_calls
        reg_calls += 1
        return orig_reg(r, raw)

    monkeypatch.setattr(project_files, "register_nightly", count_reg)
    project_files.NIGHTLY_CONFIGS.clear()
    project_files.NIGHTLY_UNCONFIGURED[0] = None
    gate_config.load_groups(ship_dis, starting=True)
    assert shipping.load_policy(ship_dis) is not None
    assert reg_calls == 1


def test_round7_workflow_guards_pr_validate_zero_work_and_cleanup(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    import nightly_e2e
    import nightly_e2e_workflow as nwf

    assert not hasattr(nightly_e2e, "nightly_e2e_command")
    assert not hasattr(nwf, "_revert_prefix_depth")
    assert not hasattr(nwf, "_is_suite_step")

    origin = "https://app.example.test"
    root = _setup_repo(
        tmp_path,
        "r7-wf",
        extra_gates={
            "nightly_e2e": {
                "url": "https://staging.example.test",
                "command": ["bash", "scripts/nightly.sh"],
                "cors_error_endpoints": [{"path": "/api/missing", "origin": origin}],
                "environment": "staging",
            }
        },
    )
    cfg = nightly_e2e.load_nightly_config(root)
    assert cfg is not None
    wf = nwf.render_nightly_workflow(cfg)
    _assert_round7_workflow_mutations(root, cfg, wf)

    wf_path = root / ".github/workflows/nightly-e2e.yml"
    wf_path.parent.mkdir(parents=True, exist_ok=True)
    wf_path.write_text(wf)
    pr_val_wf = (
        "name: PR Validate\non: pull_request\njobs:\n  check:\n    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: python3 .hooks/hard-eng.py nightly-e2e validate-workflow\n"
    )
    (root / ".github/workflows/pr-val.yml").write_text(pr_val_wf)
    assert (
        nwf.nightly_workflow_hits(root, {".github/workflows/pr-val.yml": pr_val_wf})
        == []
    )
    assert nwf.validate_nightly_workflow(root, cfg) == []

    for k, v in (
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_WORKSPACE", str(root)),
        ("GITHUB_REPOSITORY", "org/app"),
        ("GITHUB_SHA", "0" * 40),
    ):
        monkeypatch.setenv(k, v)
    assert (
        nwf.run_nightly_command(
            root, Namespace(action="validate-workflow", write=False)
        )
        == 0
    )
    for k in (
        "GITHUB_ACTIONS",
        "GITHUB_EVENT_NAME",
        "GITHUB_WORKSPACE",
        "GITHUB_REPOSITORY",
        "GITHUB_SHA",
    ):
        monkeypatch.delenv(k, raising=False)

    _assert_round7_zero_work_and_disabled(tmp_path, monkeypatch)

    ok_file = tmp_path / "r7-empty.json"
    ok_file.write_text(json.dumps({"findings": []}))
    assert (
        nwf.run_nightly_command(
            root, Namespace(action="file-issues", findings=[str(ok_file)])
        )
        == 0
    )


def _assert_round7_scrubbing_and_filing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import json

    import nightly_e2e as ne
    import nightly_e2e_workflow as nwf
    from test_nightly_e2e import _write_stub_forge

    with pytest.raises(ValueError, match="credential|secret|token|unauthenticated"):
        ne.validate_nightly_config(
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [
                    {
                        "path": "/reset-password/opaqueResetTok99",
                        "origin": "https://app.example.test",
                    }
                ],
            }
        )

    hdr_arr = json.dumps(
        [
            {"name": "set-cookie", "value": "sid=opaqueHdrArr1; HttpOnly"},
            {"value": "Bearer opaqueHdrArr2", "name": "Authorization"},
            {"name": "content-type", "value": "application/json"},
        ]
    )
    cleaned_hdr = ne.scrub_text(hdr_arr)
    assert "opaqueHdrArr1" not in cleaned_hdr and "opaqueHdrArr2" not in cleaned_hdr
    assert (
        "application/json" in cleaned_hdr and ne.scrub_text(cleaned_hdr) == cleaned_hdr
    )

    assert ne.normalize_route("/auth/callback/google-oauth2") != ne.normalize_route(
        "/auth/callback/azure-ad-v2"
    )
    assert ne.failure_fingerprint(
        "/auth/callback/google-oauth2", "cors-missing-on-error"
    ) != ne.failure_fingerprint("/auth/callback/azure-ad-v2", "cors-missing-on-error")

    huge = ne.Finding(
        "/api/big",
        "console-error",
        "https://staging.example.test/api/big",
        "X" * 50000,
        network_summary="N" * 50000,
    )
    assert len(ne.format_issue_body(huge)) < 12000

    root = _setup_repo(
        tmp_path,
        "r7-file",
        extra_gates={
            "nightly_e2e": {
                "url": "https://staging.example.test",
                "max_issues_per_run": 1,
            }
        },
    )
    bin_dir = tmp_path / "r7-gh"
    gh_log = _write_stub_forge(
        bin_dir,
        "gh",
        [
            {
                "number": 10,
                "body": f"Fingerprint: {ne.failure_fingerprint('/api/dup', 'console-error')}\n",
                "created_at": "TODAY",
            }
        ],
    )
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    dup_f = tmp_path / "r7-dup.json"
    dup_f.write_text(
        json.dumps(
            {
                "findings": [
                    {
                        "route": "/api/dup",
                        "kind": "console-error",
                        "url": "https://staging.example.test/api/dup",
                        "detail": "Boom",
                        "confirmed": True,
                    }
                ]
            }
        )
    )
    assert (
        nwf.run_nightly_command(
            root, Namespace(action="file-issues", findings=[str(dup_f)])
        )
        == 1
    )
    calls = [json.loads(ln) for ln in gh_log.read_text().splitlines()]
    assert not any(c[:2] == ["issue", "create"] for c in calls)


def test_round7_scrubbing_filing_outage_partial_and_revert_subject(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans
    import project_files
    from conftest import plan_document, ready_plan
    from test_nightly_e2e import _write_stub_forge

    _assert_round7_scrubbing_and_filing(tmp_path, monkeypatch)

    root = _setup_repo(
        tmp_path,
        "r7-rf",
        extra_gates={"nightly_e2e": {"url": "https://staging.example.test"}},
    )
    (root / "bad.txt").write_text("bad\n")
    commit(root, "Bad staging deploy")
    bad_sha = git(root, "rev-parse", "HEAD").strip()

    fail_bin = tmp_path / "r7-fail"
    _write_stub_forge(fail_bin, "gh", [], fail=True)
    monkeypatch.setenv("PATH", f"{fail_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    project_files.NIGHTLY_CONFIGS.clear()
    project_files.NIGHTLY_UNCONFIGURED[0] = None
    (root / "PLAN.md").write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: release status: "preview freeze"\n'
    )
    with pytest.raises(ValueError, match="could not check open"):
        plans.validate_plans(root, bad_sha, "Ready")

    open_bin = tmp_path / "r7-open"
    _stub_issues(open_bin, (42,))
    monkeypatch.setenv("PATH", f"{open_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    (root / "PLAN.md").write_text(ready_plan(plan_document()))
    (root / "a.py").write_text("A = 1\n")
    commit(root, "Fix #42 (not complete)")
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, bad_sha, "Ready")

    (root / "b.py").write_text("B = 1\n")
    commit(root, "Revert staging timeout change (Closes #42)")
    assert plans.validate_plans(root, bad_sha, "Ready") == "Ready"

    rev_root = _setup_repo(
        tmp_path,
        "r7-rev-subj",
        extra_gates={"nightly_e2e": {"url": "https://staging.example.test"}},
    )
    (rev_root / "bad.txt").write_text("bad\n")
    commit(rev_root, "Bad deploy")
    rev_bad = git(rev_root, "rev-parse", "HEAD").strip()
    (rev_root / "PLAN.md").write_text(ready_plan(plan_document()))
    subprocess.run(
        ["git", "revert", "--no-commit", rev_bad],
        cwd=rev_root,
        check=True,
        capture_output=True,
        text=True,
    )
    subprocess.run(
        [
            "git",
            "commit",
            "-m",
            'Revert "Bad deploy" (Closes #42)',
            "-m",
            f"This reverts commit {rev_bad}.",
        ],
        cwd=rev_root,
        check=True,
        capture_output=True,
        text=True,
    )
    assert plans.validate_plans(rev_root, rev_bad, "Ready") == "Ready"
