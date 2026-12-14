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
