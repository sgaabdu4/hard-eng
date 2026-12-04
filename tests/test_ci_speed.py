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
from test_memory_budget import assert_concurrent_serial_packages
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
        "report": {"type": "trivy", "path": "coverage/trivy.json"},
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
        "actionlint",
        "tests",
        "security",
        "deployment",
    ]
    assert not gate_schedule.waits((root_js, tests), (shared, workflows), {})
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
    assert ordered_writer == [
        (app, tests),
        (shared, writing_scan),
        (shared, security),
        (app, perf),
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
    monkeypatch.setattr(
        gate_schedule, "available_memory_bytes", lambda: 32 * gate_schedule.GIB
    )
    assert_concurrent_serial_packages(4)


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
    monkeypatch.setattr(
        gate_schedule, "available_memory_bytes", lambda: 32 * gate_schedule.GIB
    )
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


def test_semgrep_dedups_covered_child_packages_and_keeps_uncovered_ones(
    tmp_path: Path,
) -> None:
    root = tmp_path / "repo"
    init(root)
    for rel, text in {
        "root_tool.ts": "export const ok = 1;\n",
        "apps/web/src/app.ts": "export const web = 1;\n",
        "apps/web/sub/nested.ts": "export const nested = 1;\n",
        "apps/swift/Runner/App.swift": "let x = 1\n",
        "services/api/main.py": "x = 1\n",
        "packages/bracket[1]/index.ts": "export const b = 1;\n",
    }.items():
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_text(text)

    def sec_gate(*configs: str, targets: list[str] | None = None) -> Gate:
        cfg_args = [part for cfg in configs for part in ("--config", cfg)]
        return {
            "name": "security",
            "role": "security",
            "command": ["semgrep", "scan", *cfg_args, "--json", *(targets or ["."])],
        }

    parent_gate = sec_gate("p/javascript", "p/typescript")
    parent: Group = {"path": ".", "checks": [parent_gate]}
    web: Group = {
        "path": "apps/web",
        "checks": [sec_gate("p/javascript", "p/typescript", "p/react")],
    }
    web_nested: Group = {
        "path": "apps/web/sub",
        "checks": [sec_gate("p/javascript", "p/typescript")],
    }
    narrow_swift: Group = {
        "path": "apps/swift",
        "checks": [
            sec_gate("p/javascript", "p/typescript", targets=["Runner", "RunnerTests"])
        ],
    }
    api_subset: Group = {
        "path": "services/api",
        "checks": [sec_gate("p/python")],
    }
    bracket_child: Group = {
        "path": "packages/bracket[1]",
        "checks": [sec_gate("p/javascript", "p/typescript")],
    }
    every = [parent, web, web_nested, narrow_swift, api_subset, bracket_child]
    cmd = hot_paths.semgrep_options(
        root, parent, parent_gate, parent_gate["command"], every=every, selected=every
    )
    assert "--exclude=/apps/web/" in cmd
    assert "--exclude=/apps/web/sub/" not in cmd
    assert "--exclude=/packages/bracket\\[1\\]/" in cmd
    assert "--exclude=/apps/swift/" not in cmd
    assert "--exclude=/services/api/" in cmd
    # Backwards-compatible default every=None adds no child excludes.
    compat = hot_paths.semgrep_options(
        root, parent, parent_gate, parent_gate["command"]
    )
    assert "--exclude=/apps/web/" not in compat


SECURITY_RULES = ".agents/skills/he/security"


def security_gate(*configs: str) -> Gate:
    return {
        "name": "security",
        "role": "security",
        "command": [
            "semgrep",
            "scan",
            *[part for config in configs for part in ("--config", config)],
            "--json",
            ".",
        ],
    }


def dart_monorepo(root: Path) -> dict[str, Group]:
    init(root)
    for name in (
        "root_tool.ts",
        "app/lib/main.dart",
        "app/lib/deep/part.dart",
        "app/web/index.html",
        "app/pubspec.yaml",
        "pure/lib/main.dart",
        "pure/pubspec.yaml",
    ):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("x\n")
    own = security_gate(f"../{SECURITY_RULES}")
    return {
        "root": {
            "path": ".",
            "checks": [security_gate("p/javascript", "p/typescript", SECURITY_RULES)],
        },
        "app": {"path": "app", "checks": [own]},
        "pure": {"path": "pure", "checks": [own]},
    }


def test_the_root_scan_skips_a_dart_package_that_scans_itself_and_keeps_its_web_files(
    tmp_path: Path,
) -> None:
    groups = dart_monorepo(tmp_path / "repo")
    root = tmp_path / "repo"
    every = list(groups.values())
    parent = groups["root"]["checks"][0]
    command = hot_paths.semgrep_options(
        root, groups["root"], parent, parent["command"], every=every, selected=every
    )
    excludes = [part for part in command if part.startswith("--exclude=")]
    assert excludes == ["--exclude=/app/**/*.dart", "--exclude=/pure/"]
    from test_push_check import git_starts

    def options(**more: list[Group]) -> int:
        assert hot_paths.semgrep_options(
            root, groups["root"], parent, parent["command"], **more
        )
        return 0

    with_children = git_starts(lambda: options(every=every, selected=every))
    without_children = git_starts(lambda: options())
    assert len(with_children) == len(without_children)


def test_the_root_scan_keeps_a_dart_package_that_a_base_check_did_not_select(
    tmp_path: Path,
) -> None:
    groups = dart_monorepo(tmp_path / "repo")
    parent = groups["root"]["checks"][0]
    command = hot_paths.semgrep_options(
        tmp_path / "repo",
        groups["root"],
        parent,
        parent["command"],
        every=list(groups.values()),
        selected=[groups["root"], groups["pure"]],
    )
    excludes = [part for part in command if part.startswith("--exclude=")]
    assert excludes == ["--exclude=/pure/"]


def root_excludes(
    repo: Path, groups: dict[str, Group], *extra: str, packs: str = "p/javascript"
) -> list[str]:
    gate = security_gate(packs, "p/typescript", SECURITY_RULES)
    gate["command"] = [*gate["command"][:-1], *extra, "."]
    groups["root"]["checks"] = [gate]
    every = list(groups.values())
    command = hot_paths.semgrep_options(
        repo, groups["root"], gate, gate["command"], every=every, selected=every
    )
    return [part for part in command if part.startswith("--exclude=")]


def test_the_root_scan_keeps_every_file_that_a_missing_pack_may_scan(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    groups = dart_monorepo(repo)
    assert root_excludes(repo, groups, "--config", "custom.yaml") == []
    assert root_excludes(repo, groups, "--no-git-ignore") == []
    (repo / "app/lib/helper.ts").write_text("x\n")
    assert root_excludes(repo, groups) == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]
    (repo / "app/tool").write_text("#!/usr/bin/env python3\n")
    (repo / "app/tool").chmod(0o755)
    (repo / "app/lib/helper.ts").unlink()
    assert root_excludes(repo, groups, "--config", "p/python") == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]
    (repo / "app/lib/legacy.py").write_text("x\n")
    assert root_excludes(repo, groups, "--config", "p/python") == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]


def test_the_root_scan_keeps_an_extensionless_executable_that_a_missing_pack_scans(
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    groups = dart_monorepo(repo)
    for name in ("root_tool.ts", "app/web/index.html"):
        (repo / name).unlink()
    (repo / "app/tool").write_text("#!/usr/bin/env python3\n")
    (repo / "app/tool").chmod(0o755)
    gate = security_gate("p/python", SECURITY_RULES)
    groups["root"]["checks"] = [gate]
    every = list(groups.values())

    def scan(config: Gate) -> list[str]:
        return hot_paths.semgrep_options(
            repo, groups["root"], config, config["command"], every=every, selected=every
        )

    command = scan(gate)
    assert [part for part in command if part.startswith("--exclude=")] == [
        "--exclude=/app/**/*.dart",
        "--exclude=/pure/",
    ]
    assert scan(security_gate("p/javascript", SECURITY_RULES)) == []


@pytest.mark.scan
def test_real_semgrep_scans_the_web_files_of_a_dart_package_that_the_root_keeps(
    tmp_path: Path,
) -> None:
    import subprocess

    from tool_setup import command_uv_env, managed_command

    repo = tmp_path / "repo"
    excludes = root_excludes(repo, dart_monorepo(repo))
    rule = {
        "id": "any",
        "severity": "ERROR",
        "message": "any",
        "pattern-regex": "(?s).+",
    }
    (repo / "rules.yaml").write_text(
        json.dumps(
            {
                "rules": [
                    {**rule, "id": "dart", "languages": ["dart"]},
                    {**rule, "id": "ts", "languages": ["typescript"]},
                    {
                        **rule,
                        "id": "html",
                        "languages": ["generic"],
                        "paths": {"include": ["*.html"]},
                    },
                ]
            }
        )
    )
    subprocess.run(["git", "add", "."], cwd=repo, check=True)
    command = managed_command(["semgrep", "scan", "--config", "rules.yaml"])
    done = subprocess.run(
        [*command, "--metrics=off", "--json", "--output", "out.json", *excludes, "."],
        cwd=repo,
        env=command_uv_env(command),
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 0, done.stderr
    found = {
        item["path"] for item in json.loads((repo / "out.json").read_text())["results"]
    }
    assert found == {"root_tool.ts", "app/web/index.html"}


def test_semgrep_returns_covered_only_when_zero_files_remain_and_children_selected(
    tmp_path: Path,
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "package.json").write_text('{"private": true}\n')
    (root / "README.md").write_text("# Monorepo\n")
    (root / "apps/web/src").mkdir(parents=True)
    (root / "apps/web/src/index.ts").write_text("export const v = 1;\n")
    parent_gate: Gate = {
        "name": "security",
        "role": "security",
        "command": [
            "semgrep",
            "scan",
            "--config",
            "p/javascript",
            "--config",
            "p/typescript",
            "--json",
            ".",
        ],
    }
    parent: Group = {"path": ".", "checks": [parent_gate]}
    child: Group = {"path": "apps/web", "checks": [parent_gate]}
    every = [parent, child]
    assert (
        hot_paths.semgrep_options(
            root,
            parent,
            parent_gate,
            parent_gate["command"],
            every=every,
            selected=every,
        )
        == []
    )
    # If the child is NOT in selected, keep scanning so validate_semgrep gets source content.
    unselected = hot_paths.semgrep_options(
        root,
        parent,
        parent_gate,
        parent_gate["command"],
        every=every,
        selected=[parent],
    )
    assert unselected and "--exclude=/apps/web/" not in unselected


def test_real_semgrep_skips_covered_child_only_and_scans_parent(
    tmp_path: Path,
) -> None:
    import subprocess

    from reports import validate_semgrep

    root = tmp_path / "repo"
    init(root)
    slow = "import re\n\n\ndef slow(text: str) -> list[str]:\n    return re.findall(r'a+', text)\n"
    (root / "workspace/app").mkdir(parents=True)
    (root / "workspace/root_ok.py").write_text(
        "def ok(x: int) -> int:\n    return x + 1\n"
    )
    (root / "workspace/app/slow.py").write_text(slow)
    (root / "workspace/other/app").mkdir(parents=True)
    (root / "workspace/other/app/ok.py").write_text(
        "def ok(x: int) -> int:\n    return x\n"
    )
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": [
            "semgrep",
            "scan",
            "--error",
            "--metrics=off",
            "--time",
            "--json",
            "--output",
            "semgrep.json",
            ".",
        ],
    }
    parent: Group = {"path": "workspace", "checks": [gate]}
    child: Group = {"path": "workspace/app", "checks": [gate]}
    from tool_setup import command_uv_env, managed_command

    cmd = hot_paths.semgrep_options(
        root,
        parent,
        gate,
        managed_command(gate["command"], root / "workspace"),
        every=[parent, child],
        selected=[parent, child],
    )
    assert "--exclude=/workspace/app/" in cmd
    done = subprocess.run(
        cmd,
        cwd=root / "workspace",
        env=command_uv_env(cmd),
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 0, done.stderr
    report = root / "workspace/semgrep.json"
    validate_semgrep(report, root / "workspace")
    scanned = set(json.loads(report.read_text())["paths"]["scanned"])
    assert "root_ok.py" in scanned
    assert "other/app/ok.py" in scanned
    assert "app/slow.py" not in scanned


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
    reported_secrets: Gate = {
        **secrets,
        "name": "secrets-files",
        "role": "secrets-files",
        "report": {"type": "gitleaks", "path": "coverage/gitleaks-files.sarif"},
    }
    assert gate_schedule.waits((admin_js, admin_tests), (shared, admin_semgrep), {})
    assert gate_schedule.waits((admin_js, custom_tests), (shared, custom_semgrep), {})
    assert gate_schedule.waits((root_js, root_tests), (shared, reported_secrets), {})
    assert not gate_schedule.waits((root_js, root_tests), (shared, secrets), {})
    assert not gate_schedule.waits((root_js, root_tests), (nested_py, py_tests), {})
    assert not gate_schedule.waits((admin_js, admin_tests), (shared, secrets), {})
    ordered = gate_schedule.gate_order(
        [
            (root_js, root_tests),
            (root_js, fallow),
            (admin_js, admin_tests),
            (shared, secrets),
            (shared, reported_secrets),
            (shared, admin_semgrep),
        ]
    )
    assert [gate["name"] for _, gate in ordered] == [
        "secrets-history",
        "root-tests",
        "secrets-files",
        "root-fallow",
        "admin-tests",
        "admin-semgrep",
    ]


def test_read_only_roles_metadata_scans_and_sixteen_core_budget(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    for role in (
        "boundaries",
        "project-typecheck",
        "project-types",
        "project-annotations",
        "project-typing-style",
    ):
        assert not gate_schedule.writes({"name": role, "role": role, "command": ["x"]})
    web: Group = {"path": "apps/web", "checks": []}
    api: Group = {"path": "apps/api", "checks": []}
    shared: Group = {"path": ".", "checks": []}
    build: Gate = {"name": "build", "role": "build", "command": ["bun", "run", "build"]}
    codegen: Gate = {"name": "codegen", "role": "codegen", "command": ["gen"]}
    perf: Gate = {"name": "perf", "role": "performance", "command": ["pytest"]}
    sec_web: Gate = {
        "name": "web-sec",
        "role": "security",
        "parallel": True,
        "command": ["semgrep"],
    }
    sec_api: Gate = {
        "name": "api-sec",
        "role": "security",
        "parallel": True,
        "command": ["semgrep"],
    }
    meta: list[Gate] = [
        {"name": role, "role": role, "parallel": True, "command": ["x"]}
        for role in (
            "secrets-history",
            "vulnerabilities",
            "freshness",
            "workflows",
            "ci-security",
        )
    ]
    ordered = gate_schedule.gate_order(
        [
            (web, perf),
            (web, build),
            (web, codegen),
            (web, sec_web),
            (api, sec_api),
            *((shared, gate) for gate in meta),
        ]
    )
    names = [gate["name"] for _, gate in ordered]
    assert names[-1] == "perf"
    assert names.index("api-sec") < names.index("build")
    assert names.index("web-sec") > names.index("codegen")
    for role in (
        "secrets-history",
        "vulnerabilities",
        "freshness",
        "workflows",
        "ci-security",
    ):
        assert not gate_schedule.waits(
            (web, build),
            (shared, {"name": role, "role": role, "parallel": True, "command": ["x"]}),
            {},
        )
    ordered_build_only = gate_schedule.gate_order(
        [(web, build), *((shared, gate) for gate in meta)]
    )
    assert [gate["name"] for _, gate in ordered_build_only] == [
        *(gate["name"] for gate in meta),
        "build",
    ]
    monkeypatch.setattr(os, "cpu_count", lambda: 16)
    monkeypatch.setattr(
        gate_schedule, "available_memory_bytes", lambda: 64 * gate_schedule.GIB
    )
    assert_concurrent_serial_packages(8)


def test_semgrep_does_not_exclude_child_with_narrower_max_target_bytes(
    tmp_path: Path,
) -> None:
    root = tmp_path / "repo"
    init(root)
    (root / "root.py").write_text("x = 1\n")
    for sub in (
        "apps/eq_small",
        "apps/space_small",
        "apps/dataflow_small",
        "apps/bad_limit",
        "apps/unlimited",
        "apps/baseline",
        "apps/default_child",
    ):
        (root / sub).mkdir(parents=True)
        (root / sub / "app.py").write_text("y = 2\n")

    def gate_with(*extra: str) -> Gate:
        return {
            "name": "security",
            "role": "security",
            "command": ["semgrep", "scan", "--config", "p/python", *extra, "."],
        }

    parent_gate = gate_with()
    parent: Group = {"path": ".", "checks": [parent_gate]}
    children: list[Group] = [
        {"path": "apps/eq_small", "checks": [gate_with("--max-target-bytes=10000")]},
        {
            "path": "apps/space_small",
            "checks": [gate_with("--max-target-bytes", "10000")],
        },
        {
            "path": "apps/dataflow_small",
            "checks": [gate_with("--dataflow-traces", "--max-target-bytes=10000")],
        },
        {"path": "apps/bad_limit", "checks": [gate_with("--max-target-bytes=abc")]},
        {"path": "apps/unlimited", "checks": [gate_with("--max-target-bytes=0")]},
        {
            "path": "apps/baseline",
            "checks": [gate_with("--baseline-commit", "origin/main")],
        },
        {"path": "apps/default_child", "checks": [gate_with()]},
    ]
    every = [parent, *children]
    cmd = hot_paths.semgrep_options(
        root, parent, parent_gate, parent_gate["command"], every=every, selected=every
    )
    assert "--exclude=/apps/unlimited/" in cmd
    assert "--exclude=/apps/default_child/" in cmd
    for kept in ("eq_small", "space_small", "dataflow_small", "bad_limit", "baseline"):
        assert f"--exclude=/apps/{kept}/" not in cmd
    unlimited_parent_gate = gate_with("--max-target-bytes=0")
    unlimited_parent: Group = {"path": ".", "checks": [unlimited_parent_gate]}
    unlimited_cmd = hot_paths.semgrep_options(
        root,
        unlimited_parent,
        unlimited_parent_gate,
        unlimited_parent_gate["command"],
        every=[unlimited_parent, *children],
        selected=[unlimited_parent, *children],
    )
    assert "--exclude=/apps/unlimited/" in unlimited_cmd
    assert "--exclude=/apps/default_child/" not in unlimited_cmd


def test_parallel_coverage_reader_writing_outside_coverage_still_waits_for_js_tests() -> (
    None
):
    app: Group = {"path": "apps/web", "language": "javascript", "checks": []}
    tests: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["bun", "test"],
        "report": {
            "type": "js-tests",
            "tests": "coverage/junit.xml",
            "coverage": "coverage/coverage-final.json",
        },
    }
    fallow_cli: Gate = {
        "name": "fallow-cli",
        "role": "dead-code-duplicates",
        "parallel": True,
        "command": [
            "bun",
            "x",
            "fallow@latest",
            "--coverage",
            "coverage/coverage-final.json",
        ],
        "report": {"type": "fallow", "path": "reports/fallow.json"},
    }
    fallow_implicit: Gate = {
        "name": "fallow-implicit",
        "role": "dead-code-duplicates",
        "parallel": True,
        "command": ["bun", "x", "fallow@latest"],
        "report": {"type": "fallow", "path": "reports/fallow-implicit.json"},
    }
    custom_reader: Gate = {
        "name": "coverage-audit",
        "role": "lint",
        "parallel": True,
        "command": ["node", "audit.mjs", "--input=coverage/lcov.info"],
        "report": {"type": "custom", "path": "reports/audit.json"},
    }
    biome: Gate = {
        "name": "lint",
        "role": "lint",
        "parallel": True,
        "command": ["biome", "check", "."],
    }
    assert gate_schedule.waits((app, tests), (app, fallow_cli), {})
    assert gate_schedule.waits((app, fallow_cli), (app, tests), {})
    assert gate_schedule.waits((app, tests), (app, fallow_implicit), {})
    assert gate_schedule.waits((app, tests), (app, custom_reader), {})
    assert not gate_schedule.waits((app, tests), (app, biome), {})


def test_a_project_type_check_before_a_code_generation_gate_keeps_its_configured_order() -> (
    None
):
    package: Group = {"path": "web", "checks": []}
    flags = ["--noEmit", "--strict"]
    project: Gate = {
        "name": "project-types",
        "role": "project-types",
        "command": ["./node_modules/.bin/tsc", *flags],
    }
    generate: Gate = {
        "name": "generate",
        "role": "generate",
        "command": ["npm", "run", "generate"],
    }
    strict: Gate = {"name": "types", "role": "types", "command": ["tsc", *flags]}
    ordered = gate_schedule.gate_order(
        [(package, project), (package, generate), (package, strict)]
    )
    assert [gate["name"] for _, gate in ordered] == [
        "project-types",
        "generate",
        "types",
    ]
