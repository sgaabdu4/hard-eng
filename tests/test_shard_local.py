"""A plain local check of a gate with shards makes the refusals of a shard job."""

import importlib.util
import os
import sys
import threading
from argparse import Namespace
from collections.abc import Iterator
from pathlib import Path
from types import ModuleType
from typing import cast

import gate_config
import pytest
import test_shards
from conftest import configure
from gate_config import Gate, Group
from test_shards import add_to_settings, log_lines, pytest_group, shard_gate

shard_project = test_shards.shard_project


def run_plain(runner: ModuleType, command: list[str], shards: int | None = 2) -> bool:
    check = {**shard_gate(shards), "command": command}
    group = pytest_group(".", [cast(Gate, check)])
    return runner.run_gate(group, group["checks"][0], 300, threading.Lock(), [group])


PLAIN_REFUSALS = [
    (
        [sys.executable, "-m", "pytest", "tests"],
        None,
        './tests: the command names the path "tests", so every shard would run it whole.',
    ),
    (
        [sys.executable, "-m", "pytest"],
        'addopts = "-q tests"\n',
        './tests: addopts in pyproject.toml names the path "tests", so every shard would run it whole.',
    ),
    (
        [sys.executable, "-m", "pytest", "--cov-config=c.cfg"],
        None,
        "the tests command gives --cov-config, which moves the pytest or coverage.py settings.",
    ),
    (
        [sys.executable, "-m", "pytest"],
        'addopts = "-c other.ini"\n',
        "addopts in pyproject.toml gives -c, which moves the pytest or coverage.py settings.",
    ),
    (
        [sys.executable, "-m", "pytest"],
        'addopts = "--config-file=other.ini"\n',
        "addopts in pyproject.toml gives --config-file, which moves the pytest or coverage.py settings.",
    ),
]


@pytest.mark.parametrize(("command", "settings", "printed"), PLAIN_REFUSALS)
def test_a_local_check_of_a_shard_gate_refuses_what_tracked_files_hold(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    command: list[str],
    settings: str | None,
    printed: str,
) -> None:
    if settings:
        add_to_settings(shard_project, settings)
    assert run_plain(runner, command) is True
    assert printed in capsys.readouterr().out
    assert log_lines(shard_project) == []


@pytest.mark.parametrize("name", ["PYTEST_ADDOPTS", "COVERAGE_RCFILE"])
def test_a_local_check_reads_no_variable_and_no_gate_without_shards(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    name: str,
) -> None:
    command = [sys.executable, "-m", "pytest"]
    monkeypatch.setenv(name, "-q")
    run_plain(runner, command)
    printed = capsys.readouterr().out
    assert "moves the pytest or coverage.py settings" not in printed
    assert "run" in log_lines(shard_project)
    monkeypatch.delenv(name)
    for unsharded in ([*command, "tests"], [*command, "--cov-config=c.cfg"]):
        run_plain(runner, unsharded, None)
        printed = capsys.readouterr().out
        assert "every shard would run it whole" not in printed
        assert "moves the pytest or coverage.py settings" not in printed
        assert "run" in log_lines(shard_project)


def test_only_a_merge_inside_the_workflow_skips_the_workflow_check(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    options: list[dict[str, object]] = []

    def load_groups(*_arguments: object, **given: object) -> list[Group]:
        options.append(given)
        return []

    configure(runner.ROOT, [])
    monkeypatch.setattr(gate_config, "load_groups", load_groups)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.check(base="0" * 40, plan_stage="Complete", shard="merge") == 0
    assert options == [
        {"dependents": True, "workflow_checked": True, "all_groups": False}
    ]
    options.clear()
    monkeypatch.delenv("GITHUB_ACTIONS")
    assert runner.check(base="0" * 40, plan_stage="Complete", shard="merge") == 0
    assert options == [
        {"dependents": True, "workflow_checked": False, "all_groups": False}
    ]
    options.clear()
    assert runner.check(base="0" * 40, plan_stage="Complete", shard="rest") == 0
    assert options[0] == {
        "dependents": True,
        "workflow_checked": False,
        "all_groups": False,
    }


@pytest.mark.parametrize(("actions", "provided"), [("true", False), ("", True)])
def test_only_a_merge_inside_the_workflow_skips_the_python_runtime_setup(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, actions: str, provided: bool
) -> None:
    started: list[list[str]] = []

    def no_yaml(_name: str) -> None:
        return None

    def restart(program: str, arguments: list[str]) -> None:
        assert program == "uv"
        started.append(arguments[:3])

    monkeypatch.setattr(importlib.util, "find_spec", no_yaml)
    monkeypatch.setattr(os, "execvp", restart)

    def checked(**_options: object) -> int:
        return 0

    def no_filter(_arguments: Namespace) -> list[str]:
        return []

    monkeypatch.setattr(runner, "check", checked)
    monkeypatch.setattr(os, "environ", os.environ.copy())
    monkeypatch.setenv("CODEX_SANDBOX_NETWORK_DISABLED", "1")
    monkeypatch.setenv("UV_CACHE_DIR", "chosen-cache")
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.setenv("HARD_ENG_RESTARTED", "")
    monkeypatch.setenv("GITHUB_ACTIONS", actions)
    arguments = Namespace(
        shard="merge",
        commit_secrets=False,
        base=None,
        plan_stage=None,
        without_dependents=False,
        related_tests=False,
        quick=False,
        static=False,
        full=False,
    )
    monkeypatch.setattr(runner.ci_jobs, "language_filter", no_filter)
    assert runner.check_command(arguments) == 0
    assert started == ([["uv", "run", "--offline"]] if provided else [])


@pytest.mark.parametrize(
    ("shard", "expected_screens", "expected_settings", "expected_provision"),
    [
        ("1", None, False, True),
        ("12", None, False, True),
        ("rest", True, True, True),
        (None, True, True, True),
        ("merge", False, False, False),
    ],
)
def test_a_numeric_shard_skips_rule_and_settings_checks_while_rest_runs_them(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    shard: str | None,
    expected_screens: bool | None,
    expected_settings: bool,
    expected_provision: bool,
) -> None:
    import debt
    import gitleaks_entries

    configure(runner.ROOT, [])
    (runner.ROOT / ".gitleaksignore").write_text("stale.py:generic-api-key:1\n")
    monkeypatch.setattr(gate_config, "load_groups", test_shards.serve([]))
    seen_rules: list[bool] = []
    seen_changed: list[set[str]] = []
    seen_settings: list[str | None] = []
    seen_provision: list[str | None] = []

    def fake_checked_rules(
        _root: Path,
        _base: str | None,
        screens: bool,
        _quick: bool,
        _stage: str | None,
    ) -> tuple[set[str], list[str]]:
        seen_rules.append(screens)
        return set(), []

    def fake_changed(changed: set[str], _quick: bool, _verify: bool) -> None:
        seen_changed.append(changed)

    def fake_settings(*_args: object) -> None:
        seen_settings.append(shard)

    def fake_provision(*_args: object) -> None:
        seen_provision.append(shard)

    def forbid_gitleaks(_timeout: float) -> None:
        raise AssertionError("numeric shard must not install gitleaks")

    monkeypatch.setattr(debt, "checked_rules", fake_checked_rules)
    monkeypatch.setattr(runner, "changed_file_rules", fake_changed)
    monkeypatch.setattr(runner, "provision_tools", fake_provision)
    monkeypatch.setattr(gitleaks_entries, "ensure_gitleaks", forbid_gitleaks)
    if expected_settings:
        monkeypatch.setattr(runner, "judge_settings", fake_settings)

    assert runner.check(base="0" * 40, verify_plan=False, shard=shard) == 0
    assert seen_rules == ([] if expected_screens is None else [expected_screens])
    assert bool(seen_changed) is (expected_screens is not None)
    assert bool(seen_settings) is expected_settings
    assert bool(seen_provision) is expected_provision


def test_stdlib_discovery_matches_pytest_collection_and_falls_back_when_ambiguous(
    shard_project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import shard_discovery
    import shards

    group = pytest_group(".", [shard_gate(2)])
    every = [group, pytest_group("tests/child", [shard_gate(None)])]
    for rel, body in (
        ("web/integration/test_api.py", "def test_api():\n    assert True\n"),
        (".ci/tests/test_ci.py", "def test_ci():\n    assert True\n"),
    ):
        (shard_project / rel).parent.mkdir(parents=True)
        (shard_project / rel).write_text(body)
    orig_pyproject = (shard_project / "pyproject.toml").read_text()
    (shard_project / "pyproject.toml").write_text(
        orig_pyproject.replace(
            'testpaths = ["tests"]',
            'testpaths = ["tests", "web/integration", ".ci/tests"]',
        )
    )
    base_cmd = [
        sys.executable,
        "-m",
        "pytest",
        f"--ignore={shard_project / 'tests/child'}",
        "--junitxml=j.xml",
    ]
    old_base, old_sizes = shards.collected(
        shard_project, group, group["checks"][0], base_cmd, 300
    )
    assert {"web/integration/test_api.py", ".ci/tests/test_ci.py"} <= set(old_sizes)
    assert log_lines(shard_project) == ["collect"]
    old_split = shards.split(
        shards.shard_weights(shard_project, group, old_base, old_sizes), 2
    )

    def forbid_collect(*_args: object) -> tuple[Path, dict[str, int]]:
        raise AssertionError("unambiguous shard must not run pytest --collect-only")

    with monkeypatch.context() as patch:
        patch.setattr(shards, "collected", forbid_collect)
        new_split = []
        for part in ("1", "2"):
            chosen = shards.shard_groups(every, part)[0]
            run_cmd, _ = shards.part_command(
                shard_project, chosen, chosen["checks"][0], base_cmd, None, 300
            )
            listed = (
                shard_project / "coverage/shards" / part / "shard-files.txt"
            ).read_text()
            new_split.append(listed.splitlines())
            assert run_cmd[-len(listed.splitlines()) :] == [
                str(old_base / name) for name in listed.splitlines()
            ]
    assert new_split == old_split
    assert log_lines(shard_project) == []

    (shard_project / "pyproject.toml").write_text(orig_pyproject)
    chosen_1 = shards.shard_groups(every, "1")[0]
    assert (
        shard_discovery.discovered_files(
            shard_project, group, [*base_cmd, "-p", "no:cacheprovider"]
        )
        is not None
    )

    (shard_project / "yaml_plugin.py").write_text("")
    fallback_cases: list[tuple[list[str], str, str]] = [
        ([*base_cmd, "--doctest-modules"], orig_pyproject, ""),
        ([*base_cmd, "-p", "yaml_plugin"], orig_pyproject, ""),
        (base_cmd, orig_pyproject + 'norecursedirs = ["extra"]\n', ""),
        (
            base_cmd,
            orig_pyproject.replace('"check_*.py"', '"sub/spec_*.py"'),
            "",
        ),
        (base_cmd, orig_pyproject, 'collect_ignore = ["tests/check_c.py"]\n'),
        (
            base_cmd,
            orig_pyproject,
            "def pytest_collect_file(file_path, parent): return None\n",
        ),
        (base_cmd, orig_pyproject, 'pytest_plugins = ["yaml_plugin"]\n'),
        ([*base_cmd, "-o", "python_files=test_*.py"], orig_pyproject, ""),
    ]
    orig_conftest = (shard_project / "conftest.py").read_text()
    for cmd, toml_text, extra_conftest in fallback_cases:
        (shard_project / "pyproject.toml").write_text(toml_text)
        (shard_project / "conftest.py").write_text(orig_conftest + extra_conftest)
        shards.part_command(
            shard_project, chosen_1, chosen_1["checks"][0], cmd, None, 300
        )
        assert log_lines(shard_project) == ["collect"]
    (shard_project / "pyproject.toml").write_text(orig_pyproject)
    (shard_project / "conftest.py").write_text(orig_conftest)

    nested_tests = shard_project / "packages/api/tests"
    nested_tests.mkdir(parents=True)
    (nested_tests / "test_nested.py").write_text("def test_nested():\n    assert 1\n")
    assert (
        shard_discovery.discovered_files(
            shard_project, pytest_group("packages/api", [shard_gate(2)]), base_cmd
        )
        is None
    )

    (shard_project / "tests/fixtures").mkdir()
    (shard_project / "tests/fixtures/test_sample.py").write_text(
        "def test_sample():\n    assert 1\n"
    )
    _, dart_sizes, dart_ambiguous = shard_discovery.discover_files(shard_project, group)
    assert not dart_ambiguous
    assert "tests/fixtures/test_sample.py" not in dart_sizes
    assert shard_discovery.discovered_files(shard_project, group, base_cmd) is None


def test_stdlib_discovery_prunes_excluded_dirs_before_descending(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import os

    import shard_discovery

    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/test_a.py").write_text("def test_a():\n    assert True\n")
    (tmp_path / ".venv/lib/site-packages").mkdir(parents=True)
    (tmp_path / ".venv/lib/site-packages/test_pkg.py").write_text(
        "def test_pkg():\n    assert True\n"
    )
    visited: list[Path] = []
    real_walk = os.walk

    def track_walk(top: Path) -> Iterator[tuple[str, list[str], list[str]]]:
        for root_str, dirnames, filenames in real_walk(top):
            visited.append(Path(root_str))
            yield root_str, dirnames, filenames

    monkeypatch.setattr(os, "walk", track_walk)
    found = shard_discovery.discovered_files(
        tmp_path, pytest_group(".", [shard_gate(2)]), ["pytest"]
    )
    assert found is not None
    assert list(found[1]) == ["tests/test_a.py"]
    assert not any(".venv" in path.parts for path in visited)


def test_hard_eng_tests_gate_uses_locked_pytest_environment() -> None:
    import json
    import tomllib

    from conftest import SOURCE

    pyproject = tomllib.loads((SOURCE / "pyproject.toml").read_text())
    dev = pyproject["dependency-groups"]["dev"]
    assert any(dep.startswith("pytest-xdist") for dep in dev)
    gates = json.loads((SOURCE / "hard-eng.gates.json").read_text())
    tests_gate = next(
        g for g in gates["packages"][0]["checks"] if g.get("role") == "tests"
    )
    assert "--upgrade-package" not in tests_gate["command"]
    assert "--with" not in tests_gate["command"]
    assert tests_gate["command"][:4] == ["uv", "run", "--no-sync", "pytest"]
