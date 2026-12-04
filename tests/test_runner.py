"""Exercise real command exits, ordering, documents and coverage boundaries."""

import fcntl
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path
from types import ModuleType

import pytest
import tool_setup
from conftest import (
    SOURCE,
    configure,
    copy_product_docs,
    default_policy,
    gate,
    init,
    use_installed_mise,
)
from gate_config import (
    GateConfig,
    Group,
    load_groups,
    validate_file_sizes,
)
from project_files import SIZED_SUFFIXES, sized_source
from shipping import ShippingPolicy, git


def test_file_size_boundary_and_narrow_exceptions(
    runner: ModuleType, tmp_path: Path
) -> None:
    """HE-FILE-LENGTH: a 1001-line file fails unless a narrow exception covers it."""
    path = tmp_path / "src/large.py"
    path.parent.mkdir()
    path.write_text("value = 1\n" * 1000)
    validate_file_sizes(tmp_path, {})
    path.write_text("value = 1\n" * 1001)
    with pytest.raises(ValueError, match="1001"):
        validate_file_sizes(tmp_path, {})
    with pytest.raises(ValueError, match="reason and evidence"):
        validate_file_sizes(
            tmp_path, {"*.py": {"reason": "broad", "evidence": "invalid"}}
        )
    validate_file_sizes(
        tmp_path, {"src/large.py": {"reason": "fixture", "evidence": "exact-file test"}}
    )
    (tmp_path / ".gitattributes").write_text("src/large.py linguist-generated=true\n")
    validate_file_sizes(tmp_path, {})


@pytest.mark.parametrize(
    "name",
    [
        "src/..py",
        "..py",
        "src/...py",
        "src/a..py",
        "src/.py",
        "src/.hidden.py",
        "src/.hidden",
        "src/a.",
        "src/a.py.",
        "src/a.PY",
        "src/a.Ts",
        "src/Makefile",
        "src/a.b.tsx",
        "src.py/Makefile",
        "src.py/a",
        "a.d.ts",
        "run.sh",
        "x.cts",
    ],
)
def test_the_file_size_rule_reads_a_suffix_as_pathlib_does(name: str) -> None:
    """HE-FILE-LENGTH: a name counts as source exactly when pathlib reads one of the source suffixes."""
    assert sized_source(name) == (Path(name).suffix in SIZED_SUFFIXES)


def native_gate_fixture(root: Path, installer: ModuleType, language: str) -> GateConfig:
    name, content, source = {
        "python": (
            "pyproject.toml",
            '[project]\nname="fixture"\nversion="1.0.0"\n',
            "src/app.py",
        ),
        "javascript": (
            "package.json",
            '{"scripts":{"test:coverage":"node tests.js","test:performance":"node performance.js"}}',
            "src/app.js",
        ),
        "dart": (
            "pubspec.yaml",
            'name: fixture\nenvironment:\n  sdk: ">=3.0.0 <4.0.0"\n',
            "lib/app.dart",
        ),
    }[language]
    (root / name).write_text(content)
    (root / "bun.lock").touch()
    (root / "uv.lock").touch()
    (root / source).parent.mkdir(parents=True, exist_ok=True)
    (root / source).write_text("# fixture\n")
    config: GateConfig = installer.gate_config(root)
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    load_groups(root)
    return config


@pytest.mark.parametrize(
    "language,role",
    [
        (language, role)
        for language, roles in {
            "python": "format lint complexity types annotations tests performance dead-code duplicates dependencies lockfiles vulnerabilities security",
            "javascript": "format-lint focused-tests types typing-style tests performance dead-code-duplicates lockfiles vulnerabilities security",
            "dart": "format types tests performance dead-code-duplicates boundaries lockfiles vulnerabilities security",
        }.items()
        for role in roles.split()
    ],
)
def test_removing_package_baseline_fails_before_execution(
    runner: ModuleType, installer: ModuleType, tmp_path: Path, language: str, role: str
) -> None:
    config = native_gate_fixture(tmp_path, installer, language)
    package = config["packages"][0]
    if role != "performance":
        package["performance_exception"] = "Reviewed fixture: no product workload."
    package["checks"] = [
        check
        for check in package["checks"]
        if check.get("role") not in {role, "performance"}
    ]
    if language == "dart" and role == "boundaries":
        for check in package["checks"]:
            if check.get("role") == "dead-code-duplicates":
                check["command"].append("--no-boundary-violations")
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    with pytest.raises(ValueError, match=role):
        runner.check()
    if role == "performance":
        package["performance_exception"] = "Reviewed fixture: no product workload."
        (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
        assert load_groups(tmp_path)[0] == package


@pytest.mark.parametrize("role", ["secrets-files", "secrets-history"])
def test_removing_shared_security_fails(
    runner: ModuleType, installer: ModuleType, tmp_path: Path, role: str
) -> None:
    config = native_gate_fixture(tmp_path, installer, "python")
    config["shared"] = [gate for gate in config["shared"] if gate.get("role") != role]
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    with pytest.raises(ValueError, match=role):
        load_groups(tmp_path)


@pytest.mark.parametrize("value", [False, "false", 0, None])
def test_turning_off_the_history_scan_is_refused(
    runner: ModuleType, installer: ModuleType, tmp_path: Path, value: object
) -> None:
    """HE-NO-SWITCH-OFF: `scan_git_history` is refused in any value but true, and the refusal names the entry route."""
    config = native_gate_fixture(tmp_path, installer, "python")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({**config, "scan_git_history": value})
    )
    with pytest.raises(
        ValueError, match=r"HE-NO-SWITCH-OFF.*scan_git_history"
    ) as error:
        load_groups(tmp_path)
    assert ".gitleaksignore" in str(error.value)
    config["shared"] = [
        g for g in config["shared"] if g.get("role") != "secrets-history"
    ]
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({**config, "scan_git_history": value})
    )
    with pytest.raises(ValueError, match="scan_git_history"):
        load_groups(tmp_path)


@pytest.mark.parametrize(
    "filename,role",
    [
        (".github/workflows/build.yml", "workflows"),
        ("helper.sh", "shell"),
        ("Dockerfile", "deployment"),
    ],
)
def test_new_repository_inputs_require_applicable_gates(
    runner: ModuleType, installer: ModuleType, tmp_path: Path, filename: str, role: str
) -> None:
    native_gate_fixture(tmp_path, installer, "python")
    path = tmp_path / filename
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("fixture\n")
    with pytest.raises(ValueError, match=role):
        load_groups(tmp_path)
    if role == "shell":
        gates = tmp_path / "hard-eng.gates.json"
        config = json.loads(gates.read_text())
        installer.configure_shellcheck(tmp_path, config)
        gates.write_text(json.dumps(config))
        load_groups(tmp_path)
        (tmp_path / "scripts").mkdir()
        (tmp_path / "scripts/added.sh").write_text("echo added\n")
        with pytest.raises(ValueError, match="shellcheck omits scripts/added.sh"):
            load_groups(tmp_path)
        installer.configure_shellcheck(tmp_path, config)
        gates.write_text(json.dumps(config))
        load_groups(tmp_path)


def test_omitting_package_or_language_cannot_remove_baseline(
    runner: ModuleType, installer: ModuleType, tmp_path: Path
) -> None:
    config = native_gate_fixture(tmp_path, installer, "python")
    package = config["packages"].pop()
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    with pytest.raises(ValueError, match="package is missing"):
        load_groups(tmp_path)
    package.pop("language")
    config["packages"].append(package)
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    with pytest.raises(ValueError, match="package language"):
        load_groups(tmp_path)
    package["language"] = "python"
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    (tmp_path / "package.json").write_text('{"private":true}')
    with pytest.raises(ValueError, match="javascript package is missing"):
        load_groups(tmp_path)


@pytest.mark.parametrize(
    "feature,role",
    [
        ("build", "build"),
        ("test:integration", "integration"),
        ("test:ui", "ui"),
        ("check:generated", "generated"),
        ("react", "react"),
        ("imports", "imports"),
    ],
)
def test_package_features_require_their_checks(
    runner: ModuleType, installer: ModuleType, tmp_path: Path, feature: str, role: str
) -> None:
    language = "python" if feature == "imports" else "javascript"
    native_gate_fixture(tmp_path, installer, language)
    if language == "python":
        (tmp_path / "src/library").mkdir()
        (tmp_path / "src/library/__init__.py").touch()
        (tmp_path / "src/library/api.py").touch()
    else:
        path = tmp_path / "package.json"
        manifest = json.loads(path.read_text())
        if feature == "react":
            manifest["dependencies"] = {"react": "19.0.0"}
        else:
            manifest["scripts"][feature] = "node fixture.js"
        path.write_text(json.dumps(manifest))
    with pytest.raises(ValueError, match=role):
        load_groups(tmp_path)


def test_workspace_cannot_cover_unrelated_packages_or_child_security(
    runner: ModuleType, installer: ModuleType, tmp_path: Path
) -> None:
    native_gate_fixture(tmp_path, installer, "javascript")
    manifest = json.loads((tmp_path / "package.json").read_text())
    child = tmp_path / "packages/app"
    (child / "src").mkdir(parents=True)
    (child / "package.json").write_text(json.dumps(manifest))
    (tmp_path / "package.json").write_text(
        json.dumps({**manifest, "workspaces": ["packages/*"]})
    )
    (child / "src/app.js").write_text("export const value = 1;\n")
    config: GateConfig = installer.gate_config(tmp_path)
    config["packages"][0]["depends_on"] = []
    config["packages"][1]["depends_on"] = ["."]
    path = tmp_path / "hard-eng.gates.json"
    path.write_text(json.dumps(config))
    load_groups(tmp_path)
    app = next(group for group in config["packages"] if group["path"] == "packages/app")
    assert not {"lockfiles", "vulnerabilities"} & {
        gate.get("role") for gate in app["checks"]
    }
    security = next(gate for gate in app["checks"] if gate.get("role") == "security")
    app["checks"].remove(security)
    path.write_text(json.dumps(config))
    with pytest.raises(ValueError, match="security"):
        load_groups(tmp_path)
    app["checks"].append(security)
    path.write_text(json.dumps(config))
    (tmp_path / "package.json").write_text(json.dumps({**manifest, "workspaces": []}))
    (child / "bun.lock").touch()
    with pytest.raises(ValueError, match="lockfiles"):
        load_groups(tmp_path)


@pytest.mark.parametrize(("ci", "budget"), [("true", 2700.0), ("", 900.0)])
def test_each_gate_may_use_the_configured_budget(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    ci: str,
    budget: float,
) -> None:
    policy = default_policy() | {"ci_seconds": 2700.0, "pre_push_seconds": 900.0}
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {"packages": [], "shared": [gate("tests", "pass")], "shipping": policy}
        )
    )
    monkeypatch.setenv("CI", ci)
    timeouts: list[float] = []

    def run_gate(_group: object, _gate: object, timeout: float, *_rest: object) -> bool:
        timeouts.append(timeout)
        return False

    monkeypatch.setattr(runner, "run_gate", run_gate)
    assert runner.check() == 0
    assert timeouts == [budget]


def test_command_failure_survives_later_pass(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    configure(
        tmp_path, [gate("fails", "raise SystemExit(2)"), gate("passes", "print('ok')")]
    )
    assert runner.check() == 1
    failing = capsys.readouterr().out
    assert failing.splitlines()[-1] == (
        "Hard Eng: verification failed in ./fails; the next stage is blocked."
    )
    configure(tmp_path, [gate("passes", "print('ok')")])
    assert runner.check() == 0
    passing = capsys.readouterr().out
    assert "failed in" not in passing
    output = failing + passing
    assert "FAIL fails (exit 2; elapsed " in output
    assert "PASS passes (exit 0; elapsed " in output


def test_dart_test_failure_surfaces_machine_context(
    runner: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    (runner.ROOT / "lib").mkdir()
    (runner.ROOT / "lib" / "fixture.dart").write_text("void main() {}\n")
    events = (
        '{"type":"testStart","test":{"id":1,"name":"rejects malformed input"}}\n'
        '{"type":"error","testID":1,"error":"Expected valid input"}\n'
        '{"type":"testDone","testID":1,"result":"failure"}\n'
        '{"type":"done","success":false}'
    )
    check = gate(
        "tests",
        f"import sys;print({events!r});raise SystemExit(1)",
        role="tests",
        report={
            "type": "dart-tests",
            "tests": "coverage/tests.jsonl",
            "coverage": "coverage/lcov.info",
        },
    )
    assert runner.run_gate(
        {"path": ".", "language": "dart", "sources": ["lib"]},
        check,
        5,
        threading.Lock(),
    )
    output = capsys.readouterr().out
    assert "Dart test failure: rejects malformed input: Expected valid input" in output


def test_missing_command_and_timeout_fail(
    runner: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    missing = {"name": "missing", "command": ["/nonexistent/hard-eng-check"]}
    assert runner.run_gate({"path": "."}, missing, 1, threading.Lock()) is True
    assert (
        runner.run_gate(
            {"path": "."},
            gate("timeout", "import time;time.sleep(5)"),
            0.02,
            threading.Lock(),
        )
        is True
    )
    assert capsys.readouterr().out.count("; elapsed ") == 2


@pytest.mark.parametrize(
    "inputs",
    [
        "schema.json",
        [""],
        ["."],
        ["/schema"],
        ["../schema"],
        ["a/../b"],
        ["a/*"],
        ["a/[b]"],
        ["a\\b"],
        [4],
    ],
)
def test_impact_inputs_reject_ambiguous_paths(
    runner: ModuleType, tmp_path: Path, inputs: object
) -> None:
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [{"path": ".", "checks": [], "impact_inputs": inputs}],
                "shared": [gate("unreached", "raise SystemExit(8)")],
            }
        )
    )
    with pytest.raises(ValueError, match="impact_inputs"):
        runner.check()
    with pytest.raises(ValueError, match="impact_inputs"):
        runner.impact("HEAD")


@pytest.mark.parametrize("response", ["raise SystemExit(2)", "print('{}')"])
def test_tool_setup_failure_prevents_gate_execution(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, response: str
) -> None:
    executable = tmp_path / "bin/bun"
    executable.parent.mkdir()
    executable.write_text(f"#!{sys.executable}\n{response}\n")
    executable.chmod(0o755)
    monkeypatch.setenv("PATH", str(executable.parent) + os.pathsep + os.environ["PATH"])
    configure(
        tmp_path,
        [
            {"name": "scanner", "command": ["gitleaks", "version"]},
            gate("application", "from pathlib import Path;Path('ran').touch()"),
        ],
    )
    with pytest.raises((subprocess.CalledProcessError, TypeError)):
        runner.check()
    assert not (tmp_path / "ran").exists()


def test_lock_setup_runs_first_and_blocks_on_failure(
    runner: ModuleType, tmp_path: Path
) -> None:
    ordinary = gate(
        "check",
        "from pathlib import Path;assert Path('ready').exists();Path('ran').touch()",
    )
    setup = gate(
        "setup", "from pathlib import Path;Path('ready').touch()", role="lockfiles"
    )
    configure(tmp_path, [ordinary, setup])
    assert runner.check() == 0
    assert (tmp_path / "ran").exists()
    (tmp_path / "ran").unlink()
    configure(
        tmp_path,
        [ordinary, gate("broken-setup", "raise SystemExit(1)", role="lockfiles")],
    )
    assert runner.check() == 1
    assert not (tmp_path / "ran").exists()


def test_parallel_checks_overlap_up_to_the_cpu_count(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(runner.os, "cpu_count", lambda: 2)
    code = (
        "from pathlib import Path;import time;Path('{name}.start').write_text(str(time.monotonic()))\n"
        "deadline = time.monotonic() + 60\n"
        "while {wait} and time.monotonic() < deadline: time.sleep(0.02)\n"
        "Path('{name}.end').write_text(str(time.monotonic()))"
    )
    configure(
        tmp_path,
        [
            gate(name, code.format(name=name, wait=wait), parallel=True)
            for name, wait in (
                ("slow", "not Path('third.end').exists()"),
                ("quick", "False"),
                ("third", "False"),
            )
        ],
    )
    assert runner.check() == 0
    times = {path.name: float(path.read_text()) for path in tmp_path.glob("*.start")}
    times.update(
        {path.name: float(path.read_text()) for path in tmp_path.glob("*.end")}
    )
    assert times["quick.start"] < times["slow.end"]
    assert times["third.start"] >= times["quick.end"]
    assert times["third.end"] < times["slow.end"]
    for path in tmp_path.glob("*.start"):
        path.unlink()
    monkeypatch.setattr(runner.os, "cpu_count", lambda: 3)
    together = "from pathlib import Path;import time;Path('{name}.start').touch();end = time.monotonic() + 30\nwhile len(list(Path().glob('*.start'))) < 3: assert time.monotonic() < end; time.sleep(0.02)"
    configure(
        tmp_path,
        [
            gate(name, together.format(name=name), parallel=True)
            for name in ("first", "second", "third")
        ],
    )
    assert runner.check() == 0


@pytest.mark.parametrize("document", ["PRODUCT.md", "DESIGN.md"])
@pytest.mark.parametrize(
    ("content", "message"),
    [
        ("", "is empty"),
        ("# Title\n[TODO: fill]", "unfilled template prompts"),
        ("# Title\n", "needs a filled"),
        (
            (
                "# T\n## Problem\nx\n## Users\nx\n## Product Purpose\nx\n## Boundaries\nx\n"
                "## Components\nx\n## Overview\nx\n## Do's and Don'ts\nx\n"
            ),
            "template order",
        ),
    ],
)
def test_invalid_documents_prevent_commands(
    runner: ModuleType, tmp_path: Path, document: str, content: str, message: str
) -> None:
    (tmp_path / document).write_text(content)
    configure(
        tmp_path, [gate("side-effect", "from pathlib import Path;Path('ran').touch()")]
    )
    with pytest.raises(ValueError, match=message):
        runner.check()
    assert not (tmp_path / "ran").exists()


@pytest.mark.parametrize(
    "checks",
    [
        [],
        [{"name": "bad", "command": []}],
        [{"name": "bad", "command": ["true"], "parallel": "yes"}],
    ],
)
def test_invalid_manifest_fails_before_commands(
    runner: ModuleType, tmp_path: Path, checks: list[dict[str, object]]
) -> None:
    configure(tmp_path, checks)
    with pytest.raises((ValueError, TypeError)):
        runner.check()


def test_report_collision_rejected(runner: ModuleType, tmp_path: Path) -> None:
    configure(
        tmp_path,
        [gate(name, "pass", report={"path": "same.json"}) for name in ("a", "b")],
    )
    with pytest.raises(ValueError, match="distinct"):
        runner.check()


@pytest.mark.parametrize(
    "language,command",
    [
        ("python", ["pytest", "-k", "one"]),
        ("python", ["pytest", "tests/a.py::test_one"]),
        ("javascript", ["vitest", "--testNamePattern=x"]),
        ("dart", ["flutter", "test", "--plain-name=x"]),
        ("python", ["pytest", "--ignore=tests/slow"]),
        ("python", ["pytest", "--ignore-glob", "tests/*_slow.py"]),
        ("javascript", ["vitest", "run", "--shard=1/3"]),
        ("javascript", ["vitest", "run", "--project", "unit"]),
        ("javascript", ["jest", "--selectProjects", "unit"]),
        ("dart", ["flutter", "test", "--total-shards=3", "--shard-index=0"]),
    ],
)
def test_suite_filters_are_rejected(
    runner: ModuleType, tmp_path: Path, language: str, command: list[str]
) -> None:
    with pytest.raises(ValueError, match="Focused"):
        runner.reject_test_filters(command, tmp_path, language)


def test_nested_package_script_filter_rejected(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps(
            {
                "scripts": {
                    "test:coverage": "bun run unit",
                    "unit": "vitest --testNamePattern=x",
                }
            }
        )
    )
    with pytest.raises(ValueError, match="Focused"):
        runner.reject_test_filters(
            ["bun", "run", "test:coverage"], tmp_path, "javascript"
        )


@pytest.mark.parametrize("reason", [None, 0, "", " \n "])
def test_performance_exception_requires_a_nonblank_reason(
    runner: ModuleType, tmp_path: Path, reason: object
) -> None:
    check = gate(
        "performance",
        "pass",
        role="performance",
        report={"type": "performance-junit", "path": "result.xml"},
    )
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [
                    {"path": ".", "performance_exception": reason, "checks": [check]}
                ],
                "shared": [],
            }
        )
    )
    with pytest.raises(ValueError, match="performance_exception"):
        runner.check()


@pytest.mark.parametrize(
    ("report", "exit_code", "expected"),
    [
        ("<testcase/>", 0, False),
        ("<testcase/>", 2, True),
        ("<testcase><failure/></testcase>", 0, True),
    ],
)
def test_performance_exception_keeps_configured_native_failures(
    runner: ModuleType, tmp_path: Path, report: str, exit_code: int, expected: bool
) -> None:
    check = gate(
        "budget",
        f"print('<testsuite>{report}</testsuite>');raise SystemExit({exit_code})",
        role="performance",
        report={"type": "performance-junit", "path": "result.xml", "stdout": True},
    )
    assert (
        runner.run_gate(
            {"path": ".", "performance_exception": "Reviewed fixture."},
            check,
            5,
            threading.Lock(),
        )
        is expected
    )
    assert (
        tmp_path / "result.xml"
    ).read_text().strip() == f"<testsuite>{report}</testsuite>"


def test_source_files_include_unexecuted_modules(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "src").mkdir()
    for name in ("used.ts", "unused.ts", "types.d.ts", "used.test.ts"):
        (tmp_path / "src" / name).write_text("export const value = 1;\n")
    files = runner.production_files(
        tmp_path, {"language": "javascript", "sources": ["src"]}
    )
    assert {path.name for path in files} == {"used.ts", "unused.ts"}
    typed = runner.production_files(
        tmp_path, {"language": "javascript", "sources": ["src"]}, include_tests=True
    )
    assert {path.name for path in typed} == {"used.ts", "unused.ts", "used.test.ts"}
    for name in ("lib/app.dart", "integration_test/journey.dart"):
        (tmp_path / name).parent.mkdir()
        (tmp_path / name).write_text("void main() {}\n")
    dart = {"language": "dart", "sources": ["lib", "integration_test"]}
    assert {path.name for path in runner.production_files(tmp_path, dart)} == {
        "app.dart"
    }
    assert {
        path.name
        for path in runner.production_files(tmp_path, dart, include_tests=True)
    } == {"app.dart", "journey.dart"}


def test_a_listed_root_tool_config_keeps_its_coverage_demand(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "src").mkdir()
    (tmp_path / "src/used.ts").write_text("export const value = 1;\n")
    (tmp_path / "next.config.ts").write_text("export default {};\n")
    (tmp_path / "postcss.config.mjs").write_text("export default {};\n")
    group = {"language": "javascript", "sources": ["src", "next.config.ts"]}
    files = runner.production_files(tmp_path, group)
    assert {path.name for path in files} == {"used.ts", "next.config.ts"}


def test_coverage_excludes_native_generated_and_vendor_attributes(
    runner: ModuleType, tmp_path: Path
) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    (tmp_path / ".gitattributes").write_text(
        "src/generated.py linguist-generated=true\nsrc/external.py linguist-vendored=true\n"
    )
    (tmp_path / "src").mkdir()
    for name in ("app.py", "src/generated.py", "src/external.py"):
        (tmp_path / name).write_text("value = 1\n")
    group = {"language": "python", "sources": ["."]}
    assert {p.name for p in runner.production_files(tmp_path, group)} == {"app.py"}
    assert len(runner.production_files(tmp_path, group, include_tests=True)) == 3


def test_wrapped_actionlint_and_decimate_use_latest_packages(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    use_installed_mise(tmp_path, monkeypatch)
    commands: list[list[str]] = []
    environments: list[object] = []

    def run(command: list[str], **_kwargs: object) -> subprocess.CompletedProcess[str]:
        commands.append(command)
        environments.append(_kwargs["env"])
        return subprocess.CompletedProcess(command, 0, json.dumps({"PATH": ""}), "")

    monkeypatch.setattr(subprocess, "run", run)
    monkeypatch.setattr(tool_setup.tempfile, "gettempdir", lambda: str(tmp_path))
    monkeypatch.setenv("PATH", "")
    group: Group = {
        "path": ".",
        "checks": [
            {"name": "workflows", "command": ["node", "adapter.mjs", "actionlint"]},
            {"name": "dart", "command": ["dart-decimate", "."]},
        ],
    }
    tool_setup.provision_tools(tmp_path, [group], 30)
    assert "aqua:rhysd/actionlint@latest" in commands[0]
    assert (
        'npm:dart-decimate[bun_args="--minimum-release-age=172800"]@latest'
        in commands[0]
    )
    assert len(commands) == 2
    assert "install" in commands[0] and "--json" in commands[1]
    assert all("MISE_NPM_PACKAGE_MANAGER=bun" in command for command in commands)
    assert all("MISE_MINIMUM_RELEASE_AGE=2d" in command for command in commands)
    for environment in environments:
        assert isinstance(environment, dict)
        assert "BUN_INSTALL_CACHE_DIR" in environment


@pytest.mark.parametrize(
    "name,content",
    [
        ("pytest.ini", "[pytest]\naddopts = -k selected\n"),
        ("pyproject.toml", '[tool.pytest.ini_options]\naddopts = "-m selected"\n'),
        ("pytest.toml", '[pytest]\naddopts = ["--last-failed"]\n'),
        ("setup.cfg", "[tool:pytest]\naddopts = --deselect=tests/test_app.py\n"),
    ],
)
def test_pytest_configuration_cannot_filter_the_required_suite(
    runner: ModuleType, tmp_path: Path, name: str, content: str
) -> None:
    (tmp_path / name).write_text(content)
    with pytest.raises(ValueError, match="Focused test selection"):
        runner.reject_test_filters(["pytest"], tmp_path, "python")


def test_pytest_empty_priority_config_does_not_inherit_unused_filters(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "pytest.ini").write_text("")
    (tmp_path / "pyproject.toml").write_text(
        '[tool.pytest.ini_options]\naddopts="-k selected"\n'
    )
    runner.reject_test_filters(["pytest"], tmp_path, "python")


@pytest.mark.parametrize("covered,expected", [(7, False), (6, True)])
def test_real_runner_coverage_threshold(
    runner: ModuleType, tmp_path: Path, covered: int, expected: bool
) -> None:
    """HE-COVERAGE-MIN: coverage below the minimum fails the test gate."""
    (tmp_path / "main.py").write_text("value = 1\n")
    report = {
        "files": {
            "main.py": {"summary": {"covered_lines": covered, "num_statements": 10}}
        }
    }
    code = f"from pathlib import Path;Path('coverage/junit.xml').write_text('<testsuite><testcase name=\"ok\"/></testsuite>');Path('coverage/coverage.json').write_text({json.dumps(report)!r})"
    check = gate(
        "tests",
        code,
        role="tests",
        report={
            "type": "python-tests",
            "tests": "coverage/junit.xml",
            "coverage": "coverage/coverage.json",
        },
    )
    assert (
        runner.run_gate(
            {"path": ".", "language": "python", "sources": ["main.py"]},
            check,
            5,
            threading.Lock(),
        )
        is expected
    )


def test_stale_report_cannot_pass(runner: ModuleType, tmp_path: Path) -> None:
    (tmp_path / "old.xml").write_text(
        '<testsuite tests="1"><testcase name="t"/></testsuite>'
    )
    check = gate(
        "performance-junit",
        "pass",
        report={"type": "performance-junit", "path": "old.xml"},
    )
    assert runner.run_gate({"path": "."}, check, 5, threading.Lock()) is True


def test_pre_push_tests_committed_code(
    installer: ModuleType,
    tmp_path: Path,
    completed_plan: str,
    shipping_policy: ShippingPolicy,
) -> None:
    root, receiver = tmp_path / "project", tmp_path / "receiver"
    root.mkdir()
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    subprocess.run(["git", "init", "--bare", "-q", str(receiver)], check=True)
    (root / "package.json").write_text('{"private":true}')
    (root / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    installer.install(root)
    (root / "PLAN.md").write_text(completed_plan)
    # This fixture tests the Git boundary with an ad-hoc command, not an app suite.
    (root / "package.json").unlink()
    copy_product_docs(root)
    config: dict[str, object] = {
        "packages": [],
        "shared": [gate("committed-check", "raise SystemExit(1)")],
        "shipping": shipping_policy,
    }
    path = root / "hard-eng.gates.json"
    path.write_text(json.dumps(config))
    git(root, "add", ".")
    git(
        root,
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "-qm",
        "fixture",
    )
    git(receiver, "fetch", str(root), "HEAD:refs/heads/main")
    git(root, "remote", "add", "origin", str(receiver))
    config["shared"] = [gate("local-repair", "pass")]
    path.write_text(json.dumps(config))
    result = subprocess.run(
        ["git", "push", "origin", "HEAD:refs/heads/task"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode != 0
    assert "FAIL committed-check" in result.stdout
    assert "local-repair" in (root / "hard-eng.gates.json").read_text()
    assert not (receiver / "refs/heads/task").exists()
    assert (
        len(
            subprocess.check_output(
                ["git", "worktree", "list", "--porcelain"], cwd=root, text=True
            ).split("worktree ")
        )
        == 2
    )


@pytest.mark.parametrize(
    ("role", "existing", "seen", "cloud"),
    [
        ("ci-security", None, "from-gh", False),
        ("ci-security", "set", "set", False),
        ("ci-security", "set", "", True),
        ("tests", None, "", False),
    ],
)
def test_only_the_ci_security_gate_borrows_the_gh_token(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    role: str,
    existing: str | None,
    seen: str,
    cloud: bool,
) -> None:
    """The cloud agent proxy rejects its own token on GitHub git reads that zizmor makes."""
    from gitleaks_scan import run_gate_command

    (tmp_path / "gh").write_text("#!/bin/sh\necho from-gh\n")
    (tmp_path / "gh").chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.delenv("CCR_AGENT_PROXY_ENABLED", raising=False)
    if cloud:
        monkeypatch.setenv("CCR_AGENT_PROXY_ENABLED", "true")
    if existing:
        monkeypatch.setenv("GH_TOKEN", existing)
    show = [sys.executable, "-c", "import os; print(os.environ.get('GH_TOKEN', ''))"]
    with (tmp_path / "log").open("w+") as log:
        run_gate_command(role, show, tmp_path, 30, log, log)
        log.seek(0)
        assert log.read().strip() == seen


@pytest.mark.parametrize("quick", [None, False, True])
@pytest.mark.parametrize("workflow", [False, True])
def test_ci_security_passes_only_when_no_workflows_exist_to_collect(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, workflow: bool, quick: bool | None
) -> None:
    from gitleaks_scan import run_gate_command

    project = tmp_path / "project"
    init(project)
    if workflow:
        (project / ".github/workflows").mkdir(parents=True)
        (project / ".github/workflows/ci.yml").write_text("on: push\n")
    zizmor = tmp_path / "bin/zizmor"
    zizmor.parent.mkdir()
    zizmor.write_text(f"#!{sys.executable}\nraise SystemExit(3)\n")
    zizmor.chmod(0o755)
    command = [str(zizmor)]
    if quick is not None:
        monkeypatch.setattr(tool_setup, "SCANNER_VERSIONS", {"zizmor": "1.2.3"})
        monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check", *["--quick"][:quick]])
        uvx = zizmor.with_name("uvx")
        zizmor.rename(uvx)
        command = [str(uvx), *tool_setup.managed_command(["zizmor", "."])[1:]]
    with (tmp_path / "log").open("w+") as log:
        result = run_gate_command("ci-security", command, project, 30, log, log)
        log.seek(0)
        output = log.read()
    assert result.returncode == (3 if workflow else 0)
    assert ("No GitHub workflows to audit" in output) != workflow


def test_check_output_survives_a_non_blocking_pipe(
    runner: ModuleType, tmp_path: Path
) -> None:
    shutil.copytree(SOURCE / ".hooks", tmp_path / ".hooks")
    (tmp_path / ".gitignore").write_text("__pycache__/\n")
    configure(tmp_path, [gate("noisy", "print('x' * 2_000_000)")])
    git(tmp_path, "add", ".")
    identity = ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.test"]
    git(tmp_path, *identity, "commit", "-qm", "fixture")
    read, write = os.pipe()
    os.set_blocking(write, False)
    command = [sys.executable, str(tmp_path / ".hooks/hard-eng.py"), "check"]
    check = subprocess.Popen(command, cwd=tmp_path, stdout=write, stderr=write)
    os.close(write)
    time.sleep(2)
    with os.fdopen(read, "rb") as output:
        lines = output.read().decode().splitlines()
    assert check.wait() == 0
    assert any(line.startswith("PASS noisy (exit 0; elapsed ") for line in lines)


def test_second_check_waits_for_the_first_in_the_same_checkout(
    runner: ModuleType, tmp_path: Path
) -> None:
    configure(tmp_path, [gate("reports", "open('ran', 'w').close()")])
    lock = tmp_path / ".git/hard-eng-check.lock"
    results: list[int] = []
    with lock.open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        second = threading.Thread(target=lambda: results.append(runner.check()))
        second.start()
        time.sleep(1)
        assert not (tmp_path / "ran").exists()
    second.join(timeout=60)
    assert results == [0]
    assert (tmp_path / "ran").is_file()


def test_fixture_git_ignores_the_developers_global_config(tmp_path: Path) -> None:
    init(tmp_path / "repo")
    found = subprocess.run(
        ["git", "config", "--global", "--list"],
        cwd=tmp_path / "repo",
        capture_output=True,
        text=True,
        check=False,
    )
    assert found.stdout == "user.useconfigonly=true\n"


def test_fixture_git_guesses_no_commit_name_from_the_account(tmp_path: Path) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    made = subprocess.run(
        ["git", "commit", "--allow-empty", "-qm", "x"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert made.returncode != 0
    assert "auto-detection is disabled" in made.stderr
