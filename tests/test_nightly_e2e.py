"""Opt-in nightly staging E2E: config, fingerprinting, confirm retry, scrubbing, CORS error checks, workflow CLI, and repair-first gate."""

from __future__ import annotations

import json
import os
import shutil
import stat
import subprocess
import sys
import urllib.error
import urllib.request
from email.message import Message
from io import BytesIO
from pathlib import Path

import pytest
from conftest import (
    SOURCE,
    commit,
    copy_product_docs,
    draft_plan,
    git,
    init,
    plan_document,
    ready_plan,
)


def _base_gates(extra: dict[str, object] | None = None) -> dict[str, object]:
    config: dict[str, object] = {
        "packages": [],
        "shared": [{"name": "ok", "command": [sys.executable, "-c", "pass"]}],
    }
    if extra:
        config.update(extra)
    return config


def _setup_repo(
    tmp_path: Path, name: str, *, extra_gates: dict[str, object] | None = None
) -> Path:
    root = tmp_path / name
    init(root)
    copy_product_docs(root)
    (root / "hard-eng.gates.json").write_text(json.dumps(_base_gates(extra_gates)))
    (root / "README.md").write_text("# Fixture\n")
    commit(root, "Initial fixture")
    return root


def _write_stub_forge(
    bin_dir: Path, name: str, issues: list[dict[str, object]], *, fail: bool = False
) -> Path:
    bin_dir.mkdir(parents=True, exist_ok=True)
    log = bin_dir / f"{name}-calls.jsonl"
    issues_file = bin_dir / f"{name}-issues.json"
    issues_file.write_text(json.dumps(issues))
    script = bin_dir / name
    code = (
        f"#!{sys.executable}\n"
        "import json, sys\n"
        "from pathlib import Path\n"
        f"log = Path({str(log)!r})\n"
        f"issues_path = Path({str(issues_file)!r})\n"
        f"fail = {fail!r}\n"
        "argv = sys.argv[1:]\n"
        'with log.open("a") as fh:\n'
        '    fh.write(json.dumps(argv) + "\\n")\n'
        "if fail:\n"
        '    print("auth error", file=sys.stderr)\n'
        "    raise SystemExit(1)\n"
        'if argv[:2] == ["issue", "list"]:\n'
        "    print(issues_path.read_text())\n"
        "    raise SystemExit(0)\n"
        'if argv[:2] == ["issue", "create"]:\n'
        "    existing = json.loads(issues_path.read_text())\n"
        "    num = 100 + len(existing) + 1\n"
        '    url = f"https://example.test/org/app/issues/{num}"\n'
        '    existing.append({"number": num, "title": "created", "url": url, "body": ""})\n'
        "    issues_path.write_text(json.dumps(existing))\n"
        "    print(url)\n"
        "    raise SystemExit(0)\n"
        "raise SystemExit(1)\n"
    )
    script.write_text(code)
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    return log


def _run_cli(
    root: Path, *args: str, env: dict[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    hooks = root / ".hooks"
    if not hooks.exists():
        shutil.copytree(SOURCE / ".hooks", hooks)
    return subprocess.run(
        [sys.executable, str(hooks / "hard-eng.py"), *args],
        cwd=root,
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )


def _assert_invalid_configs() -> None:
    from nightly_e2e import validate_nightly_config

    secret_token = "sk_" + "live_" + "1234567890abcdefghij"
    bad_cases: list[tuple[object, str]] = [
        ("not-a-dict", "object"),
        ({"url": "https://staging.example.test", "bogus": 1}, "unknown"),
        ({"enabled": "yes", "url": "https://staging.example.test"}, "enabled"),
        ({"url": "http://localhost:3000"}, "hosted"),
        ({"url": "https://localhost:3000"}, "localhost"),
        ({"url": "http://127.0.0.1:8080"}, "hosted"),
        ({"url": "http://staging.example.test"}, "https://"),
        ({"url": f"https://staging.example.test/?token={secret_token}"}, "secret"),
        ({"url": "https://staging.example.test", "max_issues_per_run": 0}, "1"),
        ({"url": "https://staging.example.test", "max_issues_per_run": 21}, "20"),
        ({"url": "https://staging.example.test", "max_issues_per_run": True}, "whole"),
        ({"url": "https://staging.example.test", "confirm_retries": 4}, "confirm"),
        ({"url": "https://staging.example.test", "schedule": "bad cron"}, "cron"),
        ({"url": "https://staging.example.test", "label": "x" * 51}, "50"),
        (
            {"url": "https://staging.example.test", "workflow": "nightly.yml"},
            ".github/workflows/",
        ),
        ({"url": "https://staging.example.test", "routes": ["no-slash"]}, "/"),
        ({"url": "https://staging.example.test", "command": [""]}, "command"),
        ({"url": "https://staging.example.test", "routes": "not-list"}, "lists"),
        (
            {"url": "https://staging.example.test", "cors_error_endpoints": [123]},
            "strings or objects",
        ),
        (
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [{"path": "/a", "method": "TRACE"}],
            },
            "method",
        ),
        (
            {
                "url": "https://staging.example.test",
                "cors_error_endpoints": [{"path": "/a", "expected_statuses": [200]}],
            },
            "400..599",
        ),
    ]
    for payload, expected in bad_cases:
        with pytest.raises((TypeError, ValueError), match=expected):
            validate_nightly_config(payload)


def test_nightly_config_opt_in_and_validation(tmp_path: Path) -> None:
    import gate_config
    from nightly_e2e import (
        DEFAULT_CONFIRM_RETRIES,
        DEFAULT_LABEL,
        DEFAULT_MAX_ISSUES_PER_RUN,
        DEFAULT_SCHEDULE,
        DEFAULT_WORKFLOW,
        load_nightly_config,
        validate_nightly_config,
    )
    from project_files import NIGHTLY_CONFIGS

    absent = _setup_repo(tmp_path, "absent")
    assert load_nightly_config(absent) is None
    gate_config.load_groups(absent, starting=True)
    assert absent not in NIGHTLY_CONFIGS

    disabled = _setup_repo(
        tmp_path, "disabled", extra_gates={"nightly_e2e": {"enabled": False}}
    )
    assert validate_nightly_config({"enabled": False}) is None
    assert load_nightly_config(disabled) is None
    gate_config.load_groups(disabled, starting=True)
    assert disabled not in NIGHTLY_CONFIGS

    enabled_cfg = {
        "url": "https://staging.example.test",
        "command": ["bun", "run", "test:e2e:nightly"],
        "routes": ["/dashboard", "/settings"],
        "cors_error_endpoints": [
            "/api/items/missing",
            {
                "path": "/api/rate-limit",
                "method": "POST",
                "origin": "https://app.example.test",
                "expected_statuses": [429],
            },
        ],
        "environment": "staging",
    }
    enabled = _setup_repo(tmp_path, "enabled", extra_gates={"nightly_e2e": enabled_cfg})
    parsed = load_nightly_config(enabled)
    assert parsed is not None
    assert parsed["url"] == "https://staging.example.test"
    assert parsed["schedule"] == DEFAULT_SCHEDULE
    assert parsed["label"] == DEFAULT_LABEL
    assert parsed["max_issues_per_run"] == DEFAULT_MAX_ISSUES_PER_RUN
    assert parsed["confirm_retries"] == DEFAULT_CONFIRM_RETRIES
    assert parsed["workflow"] == DEFAULT_WORKFLOW
    assert parsed["repair_first"] is True
    assert len(parsed["cors_error_endpoints"]) == 2
    gate_config.load_groups(enabled, starting=True)
    assert enabled in NIGHTLY_CONFIGS
    NIGHTLY_CONFIGS.pop(enabled, None)

    _assert_invalid_configs()


def test_fingerprint_dedup_confirm_retry_and_send_limit_cap() -> None:
    from nightly_e2e import (
        Finding,
        OpenIssue,
        confirm_findings,
        extract_fingerprints,
        failure_fingerprint,
        plan_issue_filings,
    )

    fp_a = failure_fingerprint(
        "https://staging.example.test/api/orders/?page=2#top", "CORS Missing On Error"
    )
    fp_b = failure_fingerprint("/api/orders", "cors_missing_on_error")
    assert fp_a == fp_b
    assert fp_a.startswith("nightly-e2e:")
    assert extract_fingerprints(f"Fingerprint: {fp_a}\n") == frozenset({fp_a})

    blip = Finding(
        route="/checkout",
        kind="console-error",
        url="https://staging.example.test/checkout",
        detail="Transient console error",
        screenshot=".hard-eng/browser/blip.png",
    )
    real = Finding(
        route="/items",
        kind="delete-reload-resurrection",
        url="https://staging.example.test/items",
        detail="Deleted item reappeared after reload",
        screenshot=".hard-eng/browser/items-red.png",
    )
    infra = Finding(
        route="/health",
        kind="timeout",
        url="https://staging.example.test/health",
        detail="Gateway timeout",
        category="infra",
    )
    retries_seen: list[str] = []

    def rerun(item: Finding) -> Finding | None:
        retries_seen.append(item.route)
        return None if item.route == "/checkout" else item

    confirmed = confirm_findings([blip, real, infra], rerun, retries=1)
    assert retries_seen == ["/checkout", "/items", "/health"]
    assert confirmed.transient_blips == [blip]
    assert confirmed.confirmed == [real]
    assert confirmed.infra_failures == [infra]

    existing_fp = failure_fingerprint("/items", "delete-reload-resurrection")
    open_issues = [
        OpenIssue(
            number=14,
            title="[nightly-e2e] /items delete-reload-resurrection",
            url="https://example.test/org/app/issues/14",
            body=f"Fingerprint: {existing_fp}\n",
            fingerprints=frozenset({existing_fp}),
        )
    ]
    batch = [
        real,
        Finding(
            route="/a",
            kind="cors-missing-on-error",
            url="https://staging.example.test/a",
            detail="Missing ACAO",
        ),
        Finding(
            route="/a?dup=1",
            kind="cors-missing-on-error",
            url="https://staging.example.test/a?dup=1",
            detail="Duplicate within run",
        ),
        *(
            Finding(
                route=f"/r{n}",
                kind="duplicate-mutation-call",
                url=f"https://staging.example.test/r{n}",
                detail="Double POST on save",
            )
            for n in range(6)
        ),
    ]
    plan = plan_issue_filings(batch, open_issues, max_new=5)
    assert len(plan.to_file) == 5
    assert len(plan.skipped_duplicates) == 2
    assert plan.skipped_duplicates[0][2] == 14
    assert plan.skipped_duplicates[1][2] == 0
    assert len(plan.deferred_by_cap) == 2


def test_scrubbed_evidence_strips_secrets_pii_and_keeps_confirmed_screenshot() -> None:
    from nightly_e2e import Finding, format_issue_body, scrub_text, scrub_url

    fake_stripe = "sk_" + "live_" + "abcdefghijklmnopqrstuv"
    fake_gh = "gh" + "p_" + "1234567890abcdefghijklmnop"
    fake_jwt = ".".join(
        [
            "eyJ" + "hbGciOiJIUzI1NiJ9",
            "eyJ" + "zdWIiOiIxMjM0NTY3ODkwIn0",
            "abcdefghijklmnop",
        ]
    )
    raw_url = (
        f"https://alice:topsecret@staging.example.test/api/save"
        f"?token={fake_gh}&email=user@example.com&page=1"
    )
    cleaned_url = scrub_url(raw_url)
    assert "alice" not in cleaned_url
    assert "topsecret" not in cleaned_url
    assert fake_gh not in cleaned_url
    assert "user@example.com" not in cleaned_url
    assert "page=1" in cleaned_url

    finding = Finding(
        route="/api/save",
        kind="cors-missing-on-error",
        url=raw_url,
        status=429,
        cors_headers={"vary": "Origin"},
        console_errors=[
            f"TypeError: Failed to fetch for alice@example.org +44 7700 900123 Bearer {fake_jwt}",
            f"Key leak {fake_stripe} at /Users/developer/work/app.ts:12",
        ],
        network_summary="POST /api/save fired 2x on 1 click (quota charged 2 units)",
        screenshot=".hard-eng/browser/save-429-red.png",
        detail="429 error response lacks Access-Control-Allow-Origin header",
    )
    body = format_issue_body(finding, confirmed=True)
    for forbidden in (
        fake_stripe,
        fake_gh,
        fake_jwt,
        "alice@example.org",
        "7700 900123",
        "topsecret",
        "/Users/developer",
    ):
        assert forbidden not in body
    assert "Fingerprint: nightly-e2e:" in body
    assert "HTTP status: 429" in body
    assert "Access-Control-Allow-Origin missing" in body
    assert "POST /api/save fired 2x" in body
    assert ".hard-eng/browser/save-429-red.png" in body

    unconfirmed_body = format_issue_body(finding, confirmed=False)
    assert ".hard-eng/browser/save-429-red.png" not in unconfirmed_body
    assert "[redacted-secret]" in scrub_text(f"Authorization: Bearer {fake_jwt}")
    assert scrub_url("") == ""
    assert "[redacted-email]" in scrub_url("/relative/path?u=user@example.com")
    assert "alice@example.com" not in scrub_url(
        "https://staging.example.test/users/alice@example.com/profile"
    )
    no_status = Finding(
        route="/ok",
        kind="layout-overflow",
        url="https://staging.example.test/ok",
        detail="Overflow",
        cors_headers={"vary": "Origin"},
    )
    assert "CORS headers: vary: Origin" in format_issue_body(no_status, confirmed=True)


def test_cors_error_response_check_live_and_offline(tmp_path: Path) -> None:
    from nightly_e2e import (
        CorsProbeSpec,
        evaluate_cors_response,
        probe_cors_error_endpoint,
    )

    origin = "https://app.example.test"
    missing = evaluate_cors_response(
        "https://api.example.test/items/missing",
        origin,
        404,
        {"content-type": "application/json"},
        serves_cors=True,
    )
    assert missing is not None
    assert missing.kind == "cors-missing-on-error"
    assert missing.status == 404

    mismatch = evaluate_cors_response(
        "https://api.example.test/items/rate",
        origin,
        429,
        {"Access-Control-Allow-Origin": "https://other.example.test"},
        serves_cors=True,
    )
    assert mismatch is not None
    assert mismatch.kind == "cors-invalid-on-error"

    wildcard_creds = evaluate_cors_response(
        "https://api.example.test/items/err",
        origin,
        500,
        {
            "Access-Control-Allow-Origin": "*",
            "Access-Control-Allow-Credentials": "true",
        },
        serves_cors=True,
    )
    assert wildcard_creds is not None

    assert (
        evaluate_cors_response(
            "https://api.example.test/items/missing",
            origin,
            404,
            {"Access-Control-Allow-Origin": origin},
            serves_cors=True,
        )
        is None
    )
    assert (
        evaluate_cors_response(
            "https://api.example.test/internal",
            origin,
            500,
            {},
            serves_cors=False,
        )
        is None
    )

    def fake_opener(
        request: urllib.request.Request, _timeout: float
    ) -> tuple[int, dict[str, str]]:
        if request.get_method() == "OPTIONS":
            return 204, {"Access-Control-Allow-Origin": origin}
        hdrs = Message()
        hdrs["Content-Type"] = "application/json"
        raise urllib.error.HTTPError(
            request.full_url, 429, "Too Many Requests", hdrs, BytesIO(b"{}")
        )

    spec: CorsProbeSpec = {
        "path": "/api/quota",
        "method": "POST",
        "origin": origin,
    }
    probed = probe_cors_error_endpoint(
        "https://api.example.test", spec, opener=fake_opener
    )
    assert probed is not None
    assert probed.status == 429
    assert probed.kind == "cors-missing-on-error"

    def ok_200_opener(
        request: urllib.request.Request, _timeout: float
    ) -> tuple[int, dict[str, str]]:
        if request.get_method() == "OPTIONS":
            return 204, {"Access-Control-Allow-Origin": origin}
        return 200, {"Access-Control-Allow-Origin": origin}

    unexpected = probe_cors_error_endpoint(
        "https://api.example.test/subpath",
        {"path": "/api/quota", "expected_statuses": [429], "body": "{}"},
        opener=ok_200_opener,
    )
    assert unexpected is not None
    assert unexpected.kind == "cors-probe-unexpected-status"

    def non_cors_opener(
        request: urllib.request.Request, _timeout: float
    ) -> tuple[int, dict[str, str]]:
        return (204, {}) if request.get_method() == "OPTIONS" else (500, {})

    assert (
        probe_cors_error_endpoint(
            "https://api.example.test", {"path": "/internal"}, opener=non_cors_opener
        )
        is None
    )

    def broken_opener(
        _request: urllib.request.Request, _timeout: float
    ) -> tuple[int, dict[str, str]]:
        raise OSError("connection refused")

    infra = probe_cors_error_endpoint(
        "https://api.example.test", {"path": "/down"}, opener=broken_opener
    )
    assert infra is not None and infra.category == "infra"

    root = _setup_repo(tmp_path, "cors-cli")
    responses_file = tmp_path / "responses.json"
    out_file = tmp_path / "findings.json"
    responses_file.write_text(
        json.dumps(
            [
                {
                    "url": "https://api.example.test/v1/fail",
                    "status": 502,
                    "headers": {"content-type": "text/plain"},
                    "origin": origin,
                    "serves_cors": True,
                },
                {
                    "url": "https://api.example.test/v1/ok404",
                    "status": 404,
                    "headers": {"Access-Control-Allow-Origin": origin},
                    "origin": origin,
                    "serves_cors": True,
                },
            ]
        )
    )
    run = _run_cli(
        root,
        "nightly-e2e",
        "cors-check",
        "--responses",
        str(responses_file),
        "--out",
        str(out_file),
    )
    assert run.returncode == 1
    saved = json.loads(out_file.read_text())
    assert len(saved["findings"]) == 1
    assert saved["findings"][0]["status"] == 502

    from argparse import Namespace

    from nightly_e2e import nightly_e2e_command

    pass_file = tmp_path / "pass-responses.json"
    pass_file.write_text(
        json.dumps(
            {
                "responses": [
                    {
                        "url": "https://api.example.test/v1/ok",
                        "status": 404,
                        "headers": {"Access-Control-Allow-Origin": origin},
                        "origin": origin,
                    }
                ]
            }
        )
    )
    assert (
        nightly_e2e_command(
            root,
            Namespace(
                action="cors-check",
                responses=pass_file,
                url=None,
                origin=origin,
                out=None,
            ),
        )
        == 0
    )
    assert (
        nightly_e2e_command(
            root,
            Namespace(
                action="cors-check",
                responses=responses_file,
                url=None,
                origin=origin,
                out=tmp_path / "inproc-findings.json",
            ),
        )
        == 1
    )


def test_workflow_template_render_validate_and_cli_filing(tmp_path: Path) -> None:
    from e2e_cleanup import e2e_cleanup_hits
    from nightly_e2e import (
        failure_fingerprint,
        load_nightly_config,
        validate_nightly_workflow,
    )

    nightly_cfg = {
        "url": "https://staging.example.test",
        "schedule": "30 2 * * *",
        "label": "nightly-e2e",
        "max_issues_per_run": 3,
        "command": ["bun", "run", "test:e2e:nightly"],
        "cors_error_endpoints": ["/api/missing"],
        "environment": "staging",
    }
    root = _setup_repo(
        tmp_path,
        "wf-cli",
        extra_gates={
            "nightly_e2e": nightly_cfg,
            "e2e": {"leftovers": [sys.executable, "-c", "print(0)"]},
        },
    )
    rendered = _run_cli(root, "nightly-e2e", "render-workflow", "--write")
    assert rendered.returncode == 0, rendered.stderr
    wf_path = root / ".github/workflows/nightly-e2e.yml"
    assert wf_path.is_file()
    wf_text = wf_path.read_text()
    assert 'cron: "30 2 * * *"' in wf_text
    assert "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1" in wf_text
    assert "python3 .hooks/hard-eng.py e2e-cleanup" in wf_text
    assert "if: always()" in wf_text
    assert "HARD_ENG_E2E_RUN_ID" in wf_text
    assert e2e_cleanup_hits(root, {".github/workflows/nightly-e2e.yml": wf_text}) == []

    validated = _run_cli(root, "nightly-e2e", "validate-workflow")
    assert validated.returncode == 0, validated.stderr
    cfg = load_nightly_config(root)
    assert cfg is not None
    assert validate_nightly_workflow(root, cfg, "name: bad\non: [push]\njobs: {}\n")

    existing_fp = failure_fingerprint("/api/missing", "cors-missing-on-error")
    bin_dir = tmp_path / "bin"
    gh_log = _write_stub_forge(
        bin_dir,
        "gh",
        [
            {
                "number": 7,
                "title": "[nightly-e2e] /api/missing cors-missing-on-error",
                "url": "https://example.test/org/app/issues/7",
                "body": f"Fingerprint: {existing_fp}\n",
            }
        ],
    )
    findings_file = tmp_path / "nightly-findings.json"
    findings_file.write_text(
        json.dumps(
            {
                "findings": [
                    {
                        "route": "/api/missing",
                        "kind": "cors-missing-on-error",
                        "url": "https://staging.example.test/api/missing",
                        "status": 404,
                        "detail": "Duplicate already open",
                        "confirmed": True,
                    },
                    {
                        "route": "/orders",
                        "kind": "delete-reload-resurrection",
                        "url": "https://staging.example.test/orders",
                        "detail": "Deleted order came back after reload",
                        "screenshot": ".hard-eng/browser/orders-red.png",
                        "confirmed": True,
                    },
                    {
                        "route": "/flaky",
                        "kind": "console-error",
                        "url": "https://staging.example.test/flaky",
                        "detail": "Passed on confirm retry",
                        "retry_passed": True,
                    },
                ]
            }
        )
    )
    env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}"}
    filed = _run_cli(
        root,
        "nightly-e2e",
        "file-issues",
        "--findings",
        str(findings_file),
        env=env,
    )
    assert filed.returncode == 0, filed.stderr
    calls = [json.loads(line) for line in gh_log.read_text().splitlines()]
    created = [c for c in calls if c[:2] == ["issue", "create"]]
    assert len(created) == 1
    assert "--label" in created[0] and "nightly-e2e" in created[0]

    gl_root = _setup_repo(
        tmp_path,
        "gl-cli",
        extra_gates={
            "nightly_e2e": {"url": "https://staging.example.test"},
            "shipping": {"forge": "gitlab"},
        },
    )
    gl_log = _write_stub_forge(bin_dir, "glab", [])
    gl_run = _run_cli(
        gl_root,
        "nightly-e2e",
        "file-issues",
        "--findings",
        str(findings_file),
        env=env,
    )
    assert gl_run.returncode == 0, gl_run.stderr
    gl_calls = [json.loads(line) for line in gl_log.read_text().splitlines()]
    assert any(c[:2] == ["issue", "create"] for c in gl_calls)
    _assert_inproc_workflow_cli(tmp_path, root, bin_dir, findings_file)


def _assert_inproc_workflow_cli(
    tmp_path: Path, root: Path, bin_dir: Path, findings_file: Path
) -> None:
    from argparse import Namespace

    from nightly_e2e import (
        load_nightly_config,
        nightly_e2e_command,
        validate_nightly_workflow,
    )

    wf_path = root / ".github/workflows/nightly-e2e.yml"
    cfg = load_nightly_config(root)
    assert cfg is not None
    old_path = os.environ.get("PATH", "")
    os.environ["PATH"] = f"{bin_dir}{os.pathsep}{old_path}"
    try:
        assert (
            nightly_e2e_command(root, Namespace(action="render-workflow", write=False))
            == 0
        )
        assert (
            nightly_e2e_command(root, Namespace(action="render-workflow", write=True))
            == 0
        )
        assert nightly_e2e_command(root, Namespace(action="validate-workflow")) == 0
        assert (
            nightly_e2e_command(
                root,
                Namespace(action="file-issues", findings=findings_file, dry_run=True),
            )
            == 0
        )
        assert nightly_e2e_command(root, Namespace(action="status")) == 0
        assert (
            nightly_e2e_command(
                _setup_repo(tmp_path, "disabled-status"), Namespace(action="status")
            )
            == 0
        )
        with pytest.raises(ValueError, match="--findings"):
            nightly_e2e_command(
                root, Namespace(action="file-issues", findings=None, dry_run=False)
            )
        wf_path.write_text("name: bad\non: [push]\njobs: {}\n")
        assert nightly_e2e_command(root, Namespace(action="validate-workflow")) == 1
        wf_path.unlink()
        assert validate_nightly_workflow(root, cfg)
        assert validate_nightly_workflow(root, cfg, ":\n  - [bad")
        assert validate_nightly_workflow(root, cfg, "- list-not-map\n")
        unpinned = "on:\n  schedule:\n    - cron: '0 3 * * *'\npermissions: write-all\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n"
        assert len(validate_nightly_workflow(root, cfg, unpinned)) == 3
        with pytest.raises(ValueError, match="https://"):
            nightly_e2e_command(
                root,
                Namespace(
                    action="cors-check",
                    responses=None,
                    url="http://staging.example.test/api",
                    origin=None,
                    out=None,
                ),
            )
    finally:
        os.environ["PATH"] = old_path


def _assert_zero_overhead_when_unconfigured(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import agent_hooks
    import gate_config
    import plans
    from project_files import NIGHTLY_CONFIGS

    root = _setup_repo(tmp_path, "plain-repo")
    (root / "PLAN.md").write_text(ready_plan(plan_document()))
    commit(root, "Add ready plan")
    sys.modules.pop("nightly_e2e", None)
    NIGHTLY_CONFIGS.clear()

    guard_bin = tmp_path / "guard-bin"
    gh_log = _write_stub_forge(guard_bin, "gh", [], fail=True)
    glab_log = _write_stub_forge(guard_bin, "glab", [], fail=True)
    monkeypatch.setenv("PATH", f"{guard_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    gate_config.load_groups(root, starting=True)
    status = agent_hooks.gate_status(root)
    assert "Gates: ok." in status
    assert "nightly_e2e" not in sys.modules
    assert plans.validate_plans(root, "HEAD~1", "Ready") == "Ready"
    assert "nightly_e2e" not in sys.modules
    assert not gh_log.exists()
    assert not glab_log.exists()


def _assert_repair_gate_edge_states(
    tmp_path: Path, root: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import agent_hooks
    import plans
    from nightly_e2e import repair_first_problem
    from project_files import NIGHTLY_CONFIGS

    fail_bin = tmp_path / "fail-bin"
    _write_stub_forge(fail_bin, "gh", [], fail=True)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.setenv("PATH", f"{fail_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    degraded = agent_hooks.gate_status(root)
    assert "Gates: ok." in degraded
    assert "could not check open" in degraded
    with pytest.raises(ValueError, match="could not check open"):
        plans.validate_plans(root, "HEAD", "Ready")

    empty_bin = tmp_path / "empty-bin"
    _write_stub_forge(empty_bin, "gh", [])
    monkeypatch.setenv("PATH", f"{empty_bin}{os.pathsep}{os.environ.get('PATH', '')}")
    assert agent_hooks.gate_status(root) == "Gates: ok."
    assert plans.validate_plans(root, "HEAD", "Ready") == "Ready"

    no_repair_cfg = NIGHTLY_CONFIGS[root].copy()
    no_repair_cfg["repair_first"] = False
    assert repair_first_problem(root, no_repair_cfg, [], "HEAD", "Ready") is None
    NIGHTLY_CONFIGS.pop(root, None)


def test_repair_first_gate_and_session_surfacing_zero_overhead_when_unconfigured(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import agent_hooks
    import gate_config
    import plans

    _assert_zero_overhead_when_unconfigured(tmp_path, monkeypatch)

    root = _setup_repo(
        tmp_path,
        "nightly-repo",
        extra_gates={"nightly_e2e": {"url": "https://staging.example.test"}},
    )
    base_sha = git(root, "rev-parse", "HEAD").strip()
    bin_dir = tmp_path / "forge-bin"
    _write_stub_forge(
        bin_dir,
        "gh",
        [
            {
                "number": 42,
                "title": "[nightly-e2e] /checkout cors-missing-on-error",
                "url": "https://example.test/org/app/issues/42",
                "body": "Fingerprint: nightly-e2e:abcdef012345\n",
            }
        ],
    )
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ.get('PATH', '')}")
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)

    status = agent_hooks.gate_status(root)
    assert "#42" in status
    assert "nightly-e2e" in status

    plan_path = root / "PLAN.md"
    plan_path.write_text(ready_plan(plan_document()))
    commit(root, "Start new feature without fixing nightly issue")
    gate_config.load_groups(root, starting=True)
    with pytest.raises(ValueError, match="#42"):
        plans.validate_plans(root, base_sha, "Ready")

    plan_path.write_text(
        draft_plan(plan_document(), "Clarification", "Defer #42 or fix it first?")
    )
    assert plans.validate_plans(root, base_sha, "Draft") == "Draft"

    plan_path.write_text(
        ready_plan(plan_document())
        + "\nNightly E2E: N/A — user, this session: defer without quote\n"
    )
    with pytest.raises(ValueError, match="quote"):
        plans.validate_plans(root, base_sha, "Ready")

    plan_path.write_text(
        ready_plan(plan_document())
        + '\nNightly E2E: N/A — user, this session: urgent launch first, "Defer nightly issue #42 until after launch."\n'
    )
    assert plans.validate_plans(root, base_sha, "Ready") == "Ready"

    plan_path.write_text(ready_plan(plan_document()) + "\nCloses #42\n")
    assert plans.validate_plans(root, base_sha, "Ready") == "Ready"

    plan_path.write_text(ready_plan(plan_document()))
    (root / "README.md").write_text("# Fixed checkout CORS bug\n")
    commit(root, "Fix checkout CORS bug (Closes #42)")
    assert plans.validate_plans(root, base_sha, "Ready") == "Ready"

    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    plan_path.write_text(ready_plan(plan_document()))
    assert plans.validate_plans(root, "HEAD", "Ready") == "Ready"
    _assert_repair_gate_edge_states(tmp_path, root, monkeypatch)
