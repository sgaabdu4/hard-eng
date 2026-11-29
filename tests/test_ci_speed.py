"""Tests for CI scheduling, Semgrep scaling, shard configuration and parallel ship checks."""

from __future__ import annotations

import json
import os
import threading
from pathlib import Path

import gate_schedule
import hot_paths
import pytest
import shipping
from conftest import init
from gate_config import Gate, Group
from test_shipping import FakeGitHub, _check, _fixture, _pull

ROOT = Path(__file__).resolve().parents[1]


def test_deployment_scans_and_jscpd_do_not_stall_parallel_scheduling() -> None:
    app: Group = {"path": "app", "checks": []}
    shared: Group = {"path": ".", "checks": []}
    tests: Gate = {"name": "tests", "role": "tests", "command": ["pytest"]}
    deployment: Gate = {
        "name": "deployment",
        "role": "deployment",
        "parallel": True,
        "command": ["trivy", "config", "."],
    }
    container: Gate = {
        "name": "containers",
        "role": "container-vulnerabilities",
        "parallel": True,
        "command": ["osv-scanner", "scan", "image"],
    }
    security: Gate = {
        "name": "security",
        "role": "security",
        "parallel": True,
        "command": ["semgrep", "scan", "."],
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    workflows: Gate = {
        "name": "actionlint",
        "role": "workflows",
        "parallel": True,
        "command": ["actionlint"],
    }
    jscpd: Gate = {
        "name": "duplicates",
        "role": "duplicates",
        "parallel": True,
        "command": ["jscpd", "src"],
        "report": {"type": "jscpd", "path": "coverage/jscpd/jscpd-report.json"},
    }
    jscpd_default: Gate = {
        "name": "duplicates",
        "role": "duplicates",
        "command": ["jscpd", "src"],
        "report": {"type": "jscpd", "path": "coverage/jscpd/jscpd-report.json"},
    }
    dart_decimate: Gate = {
        "name": "dead-code-duplicates",
        "role": "dead-code-duplicates",
        "command": ["dart-decimate", "check", "."],
        "report": {"type": "dart-decimate", "path": "coverage/dart-decimate.json"},
    }
    fallow: Gate = {
        "name": "dead-code-duplicates",
        "role": "dead-code-duplicates",
        "command": ["fallow"],
        "report": {"type": "fallow", "path": "coverage/fallow.json"},
    }
    custom_ro: Gate = {
        "name": "repo-sync",
        "role": "custom-sync",
        "writes": False,
        "command": ["python3", "sync.py"],
    }
    root_js: Group = {"path": ".", "language": "javascript", "checks": []}
    root_js_slash: Group = {"path": "./", "language": "javascript", "checks": []}
    assert not gate_schedule.writes(deployment)
    assert not gate_schedule.writes(container)
    assert not gate_schedule.writes(custom_ro)
    assert not gate_schedule.waits((app, tests), (shared, deployment), {})
    assert not gate_schedule.waits((app, tests), (shared, container), {})
    ordered_root_js = gate_schedule.gate_order(
        [
            (root_js, tests),
            (shared, deployment),
            (shared, security),
            (shared, workflows),
        ]
    )
    assert [gate["name"] for _, gate in ordered_root_js] == [
        "tests",
        "security",
        "actionlint",
        "deployment",
    ]
    assert gate_schedule.waits((root_js, tests), (shared, deployment), {})
    assert gate_schedule.waits((root_js_slash, tests), (shared, deployment), {})
    assert gate_schedule.waits((root_js_slash, tests), (shared, security), {})
    nested_js: Group = {"path": "apps/web", "language": "javascript", "checks": []}
    nested_scan: Gate = {**security, "name": "web-security"}
    ordered_nested = gate_schedule.gate_order(
        [(nested_js, tests), (nested_js, nested_scan), (shared, workflows)]
    )
    assert [gate["name"] for _, gate in ordered_nested] == [
        "actionlint",
        "tests",
        "web-security",
    ]
    ordered = gate_schedule.gate_order(
        [(app, tests), (shared, custom_ro), (shared, deployment), (shared, security)]
    )
    assert [gate["name"] for _, gate in ordered] == [
        "security",
        "tests",
        "repo-sync",
        "deployment",
    ]
    assert not gate_schedule.waits((app, tests), (app, jscpd), {})
    assert gate_schedule.waits((app, tests), (app, dart_decimate), {})
    assert gate_schedule.waits((app, tests), (app, fallow), {})
    parallel_writer: Gate = {
        "name": "codegen",
        "role": "codegen",
        "parallel": True,
        "command": ["python3", "gen.py"],
    }
    assert not gate_schedule.parallel_gate(jscpd_default)
    assert gate_schedule.waits((app, tests), (app, jscpd_default), {})
    assert gate_schedule.waits((app, parallel_writer), (app, jscpd_default), {})
    writing_scan: Gate = {**security, "writes": True}
    perf: Gate = {"name": "performance", "role": "performance", "command": ["pytest"]}
    assert gate_schedule.writes(writing_scan)
    assert not gate_schedule.early_scan(writing_scan)
    ordered_writer = gate_schedule.gate_order(
        [(app, tests), (shared, writing_scan), (app, perf), (shared, security)]
    )
    assert [gate["name"] for _, gate in ordered_writer] == [
        "tests",
        "security",
        "performance",
        "security",
    ]
    for name in (
        "hard-eng.gates.json",
        ".agents/skills/he/templates/hard-eng.python.json",
        ".agents/skills/he/templates/hard-eng.swift.json",
        ".agents/skills/he/templates/hard-eng.deno.json",
    ):
        config = json.loads((ROOT / name).read_text())
        duplicates = [
            gate
            for pkg in config["packages"]
            for gate in pkg["checks"]
            if gate.get("role") == "duplicates"
        ]
        assert duplicates and all(gate.get("parallel") is True for gate in duplicates)


def test_heavy_gate_budget_scales_to_four_on_eight_cores(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(os, "cpu_count", lambda: 8)
    barrier = threading.Barrier(4, timeout=5)
    packages: list[Group] = [
        {
            "path": f"pkg-{i}",
            "depends_on": [],
            "checks": [{"name": "tests", "role": "tests", "command": ["x"]}],
        }
        for i in range(4)
    ]
    checks = [(pkg, pkg["checks"][0]) for pkg in packages]

    def run(_group: Group, _gate: Gate) -> bool:
        barrier.wait()
        return False

    assert gate_schedule.run_checks(checks, run, packages) is False


def test_semgrep_options_scales_default_jobs_with_cpu_count(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "repo"
    init(root)
    group: Group = {"path": ".", "checks": []}
    default_gate: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan", "--jobs", "2", "."],
    }
    equals_gate: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan", "--jobs=2", "."],
    }
    custom_gate: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan", "--jobs", "1", "."],
    }
    monkeypatch.setattr(os, "cpu_count", lambda: 8)
    scaled = hot_paths.semgrep_options(
        root, group, default_gate, default_gate["command"]
    )
    assert scaled[scaled.index("--jobs") + 1] == "6"
    scaled_eq = hot_paths.semgrep_options(
        root, group, equals_gate, equals_gate["command"]
    )
    assert "--jobs=6" in scaled_eq
    custom = hot_paths.semgrep_options(root, group, custom_gate, custom_gate["command"])
    assert custom[custom.index("--jobs") + 1] == "1"


def test_ship_ready_runs_independent_queries_in_parallel(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "no-ui").mkdir()
    fixture = _fixture(tmp_path / "no-ui", ui_paths=[])
    fake = FakeGitHub(
        _pull(fixture), [_check(fixture.head)], files=[{"filename": "source.txt"}]
    )
    ready_pair = threading.Barrier(2, timeout=5)

    def synchronized(root: Path, *args: str) -> str:
        endpoint = args[-1]
        if (
            args[:2] == ("api", "graphql") and "reviewThreads" in endpoint
        ) or "/compare/" in endpoint:
            ready_pair.wait()
        return fake(root, *args)

    monkeypatch.setattr(shipping, "gh", synchronized)
    shipment = shipping.verify(
        fixture.root, fixture.plan, "https://github.com/acme/widget/pull/1", "ready"
    )
    assert shipment.head_sha == fixture.head

    (tmp_path / "with-ui").mkdir()
    ui_fixture = _fixture(tmp_path / "with-ui", ui_paths=["web/**"])
    ui_fake = FakeGitHub(
        _pull(ui_fixture), [_check(ui_fixture.head)], files=[{"filename": "source.txt"}]
    )
    import ship_scope

    def fail_checks_during_ui(*_args: object, **_kwargs: object) -> None:
        ui_fake.check_payload = [
            {
                "total_count": 1,
                "check_runs": [_check(ui_fixture.head, conclusion="failure")],
            }
        ]

    monkeypatch.setattr(shipping, "gh", ui_fake)
    monkeypatch.setattr(ship_scope, "_ui_evidence", fail_checks_during_ui)
    with pytest.raises(
        shipping.ShippingError, match="required check is not successful"
    ):
        shipping.verify(
            ui_fixture.root,
            ui_fixture.plan,
            "https://github.com/acme/widget/pull/1",
            "ready",
        )


def test_hard_eng_ci_uses_twelve_worksteal_shards() -> None:
    config = json.loads((ROOT / "hard-eng.gates.json").read_text())
    tests_gate = next(
        gate for gate in config["packages"][0]["checks"] if gate.get("role") == "tests"
    )
    assert tests_gate["shards"] == 12
    assert "--dist=worksteal" in tests_gate["command"]
    workflow = (ROOT / ".github/workflows/hard-eng.yml").read_text()
    assert "shard: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]" in workflow


def test_clears_reports_tracks_report_directory_and_places_each_scan_right_after_its_cleaner() -> (
    None
):
    root_js: Group = {"path": ".", "language": "javascript", "checks": []}
    admin_js: Group = {"path": "apps/admin", "language": "javascript", "checks": []}
    shared: Group = {"path": ".", "checks": []}
    root_tests: Gate = {"name": "root-tests", "role": "tests", "command": ["vitest"]}
    admin_tests: Gate = {"name": "admin-tests", "role": "tests", "command": ["vitest"]}
    fallow: Gate = {
        "name": "root-fallow",
        "role": "dead-code",
        "command": ["fallow"],
        "report": {"type": "fallow", "path": "coverage/fallow.json"},
    }
    secrets: Gate = {
        "name": "secrets-history",
        "role": "secrets-history",
        "parallel": True,
        "command": ["gitleaks"],
    }
    admin_semgrep: Gate = {
        "name": "admin-semgrep",
        "role": "security",
        "parallel": True,
        "command": ["semgrep"],
        "report": {"type": "semgrep", "path": "apps/admin/coverage/semgrep.json"},
    }
    custom_tests: Gate = {
        "name": "custom-tests",
        "role": "tests",
        "command": ["vitest"],
        "report": {"type": "coverage", "coverage": "test-results/coverage/lcov.info"},
    }
    custom_semgrep: Gate = {
        "name": "custom-semgrep",
        "role": "security",
        "parallel": True,
        "command": ["semgrep"],
        "report": {
            "type": "semgrep",
            "path": "apps/admin/test-results/coverage/semgrep.json",
        },
    }
    nested_py: Group = {"path": "services/api", "language": "python", "checks": []}
    py_tests: Gate = {
        "name": "py-tests",
        "role": "tests",
        "command": ["pytest", "--cov-report=json:coverage/coverage.json"],
        "report": {"type": "coverage", "coverage": "coverage/coverage.json"},
    }
    assert gate_schedule.waits((admin_js, admin_tests), (shared, admin_semgrep), {})
    assert gate_schedule.waits((admin_js, custom_tests), (shared, custom_semgrep), {})
    assert not gate_schedule.waits((root_js, root_tests), (nested_py, py_tests), {})
    assert not gate_schedule.waits((admin_js, admin_tests), (shared, secrets), {})
    ordered = gate_schedule.gate_order(
        [
            (root_js, root_tests),
            (root_js, fallow),
            (admin_js, admin_tests),
            (shared, secrets),
            (shared, admin_semgrep),
        ]
    )
    assert [gate["name"] for _, gate in ordered] == [
        "root-tests",
        "secrets-history",
        "root-fallow",
        "admin-tests",
        "admin-semgrep",
    ]
