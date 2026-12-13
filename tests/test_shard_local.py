"""A plain local check of a gate with shards makes the refusals of a shard job."""

import sys
import threading
from argparse import Namespace
from pathlib import Path
from types import ModuleType
from typing import cast

import gate_config
import pytest
import test_shards
import tool_setup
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
    assert options == [{"dependents": True, "workflow_checked": True}]
    options.clear()
    monkeypatch.delenv("GITHUB_ACTIONS")
    assert runner.check(base="0" * 40, plan_stage="Complete", shard="merge") == 0
    assert options == [{"dependents": True, "workflow_checked": False}]
    options.clear()
    assert runner.check(base="0" * 40, plan_stage="Complete", shard="rest") == 0
    assert options[0] == {"dependents": True, "workflow_checked": False}


@pytest.mark.parametrize(("actions", "provided"), [("true", False), ("", True)])
def test_only_a_merge_inside_the_workflow_skips_the_python_runtime_setup(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, actions: str, provided: bool
) -> None:
    started: list[str] = []
    monkeypatch.setattr(
        tool_setup, "ensure_python_runtime", lambda: started.append("runtime")
    )

    def checked(**_options: object) -> int:
        return 0

    def no_filter(_arguments: Namespace) -> list[str]:
        return []

    monkeypatch.setattr(runner, "check", checked)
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
    monkeypatch.setattr(runner, "language_filter", no_filter)
    assert runner.check_command(arguments) == 0
    assert bool(started) is provided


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
