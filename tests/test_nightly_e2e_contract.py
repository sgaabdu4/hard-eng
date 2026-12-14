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
        '          python3 .hooks/hard-eng.py e2e-cleanup >"$log" 2>&1\n          rc=$?\n',
        '          python3 .hooks/hard-eng.py e2e-cleanup >"$log" 2>&1\n          cat "$log"\n          rc=$?\n',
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
        nightly_e2e_command,
        validate_nightly_config,
    )
    from nightly_e2e_workflow import (
        nightly_workflow_hits,
        render_nightly_workflow,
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
        nightly_e2e_command(root, Namespace(action="validate-workflow", write=False))
        == 0
    )

    monkeypatch.setenv("GITHUB_EVENT_NAME", "schedule")
    monkeypatch.setenv(
        "GITHUB_WORKFLOW_REF",
        "org/app/.github/workflows/old-nightly.yml@refs/heads/main",
    )
    assert (
        nightly_e2e_command(root, Namespace(action="validate-workflow", write=False))
        == 1
    )
    monkeypatch.delenv("GITHUB_EVENT_NAME", raising=False)
    monkeypatch.delenv("GITHUB_WORKFLOW_REF", raising=False)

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
                "      - name: Verify no tagged E2E leftovers remain\n",
                "      - name: Verify no tagged E2E leftovers remain\n        env:\n          HARD_ENG_E2E_RUN_ID: other\n",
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

    def counting_loads(s: str, *a: object, **k: object) -> object:
        nonlocal calls
        calls += 1
        return orig_loads(s, *a, **k)

    monkeypatch.setattr(project_files.json, "loads", counting_loads)
    project_files.parse_project_text(
        (dis_repo / "hard-eng.gates.json").read_text(),
        "hard-eng.gates.json",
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
    from nightly_e2e import load_nightly_config, nightly_e2e_command
    from nightly_e2e_workflow import (
        nightly_workflow_hits,
        render_nightly_workflow,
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
        nightly_e2e_command(root, Namespace(action="validate-workflow", write=False))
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
        "          nightly-e2e\n          validate-workflow\n"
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
