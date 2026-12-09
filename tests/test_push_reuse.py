"""A push to an existing branch reuses a full pass from an earlier branch point, and still runs every rule that reads the push base."""

import json
import sys
from pathlib import Path
from types import ModuleType

import pytest
from conftest import PASSED_AT, freeze_pass_clock, git, record_challenge, secrets_gates
from shipping import ShippingPolicy
from test_push_check import (
    Pushed,
    git_starts,
    prepared,
    recorded_runs,
)


def earlier_base_checks(starts: list[list[str]]) -> int:
    return len([command for command in starts if "--end-of-options" in command])


@pytest.fixture
def pushed(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> Pushed:
    return prepared(runner, tmp_path, shipping_policy, monkeypatch)


def test_a_push_to_an_existing_branch_reuses_a_pass_from_its_earlier_branch_point(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0
    assert pushed.runs() == 1
    capsys.readouterr()
    starts = git_starts(lambda: pushed.push(monkeypatch, second, first))
    assert pushed.runs() == 1
    assert "the full check passed on this exact commit from an earlier base" in (
        capsys.readouterr().out
    )
    assert earlier_base_checks(starts) == 1


@pytest.mark.parametrize("mutation_seconds", [0.0, 30.0])
def test_a_reused_push_still_checks_debt_against_the_push_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    mutation_seconds: float,
) -> None:
    def debt(count: int, prs: int) -> str:
        lines = {"./lint": {"a": count}}
        plans = [{"total": 20, "prs": prs}]
        return json.dumps({"version": 1, "schedules": plans, "gates": lines})

    pushed = prepared(
        runner,
        tmp_path,
        shipping_policy,
        monkeypatch,
        {"hard-eng.debt.json": debt(20, 0)},
        mutation_seconds,
    )
    (pushed.root / "hard-eng.debt.json").write_text(debt(10, 1))
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    (pushed.root / "hard-eng.debt.json").write_text(debt(18, 1))
    second = pushed.task("second")
    assert pushed.check() == 0
    capfd.readouterr()
    assert pushed.push(monkeypatch, second, first) != 0
    assert "HE-DEBT-SHRINK-ONLY: hard-eng.debt.json grew for ./lint" in (
        capfd.readouterr().err
    )


@pytest.mark.parametrize("mutation_seconds", [0.0, 30.0])
def test_a_reused_push_still_runs_the_comment_rules_against_the_push_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    mutation_seconds: float,
) -> None:
    pushed = prepared(
        runner, tmp_path, shipping_policy, monkeypatch, None, mutation_seconds
    )
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0
    calls = recorded_runs(monkeypatch)
    runs = pushed.runs()
    assert pushed.push(monkeypatch, second, first) == 0
    assert pushed.runs() == runs
    assert calls[0] == ["check", "--base", first, "--quick"]


def test_a_pass_whose_base_is_not_an_ancestor_of_the_push_base_runs_the_full_check(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    side = git(
        pushed.root,
        "commit-tree",
        f"{pushed.base}^{{tree}}",
        "-p",
        pushed.base,
        "-m",
        "side",
    )
    assert pushed.check(base=side) == 0
    assert pushed.runs() == 1
    starts = git_starts(lambda: pushed.push(monkeypatch, second, first))
    assert pushed.runs() == 2
    assert earlier_base_checks(starts) == 1


SECRET_SCAN = [[".", "secrets-files"], [".", "secrets-history"]]
EVERY_GATE = [
    *SECRET_SCAN,
    [".", "shared-check"],
    ["pkg", "pkg-check"],
    ["pkg", "pkg-locks"],
    ["pkg", "pkg-vulnerabilities"],
]


def package_files(policy: ShippingPolicy) -> dict[str, str]:
    package = {
        "path": "pkg",
        "checks": [
            {"name": name, "role": role, "command": [sys.executable, "-c", f"# {name}"]}
            for name, role in (
                ("pkg-check", "format"),
                ("pkg-locks", "lockfiles"),
                ("pkg-vulnerabilities", "vulnerabilities"),
            )
        ],
        "depends_on": [],
    }
    shared = [
        *secrets_gates(),
        {
            "name": "shared-check",
            "role": "docs",
            "command": [sys.executable, "-c", "pass"],
        },
    ]
    config = {"packages": [package], "shipping": policy, "shared": shared}
    return {"hard-eng.gates.json": json.dumps(config), "pkg/code.txt": "one"}


def commit_files(pushed: Pushed, files: dict[str, str]) -> str:
    for name, text in files.items():
        (pushed.root / name).write_text(text)
    git(pushed.root, "add", ".")
    git(pushed.root, "commit", "-qm", "change")
    revision = git(pushed.root, "rev-parse", "HEAD").strip()
    record_challenge(pushed.root, revision, pushed.base)
    return revision


def push_after_pass(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    first: str,
    second: str,
    ran: list[list[str]] | None,
) -> list[str]:
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    freeze_pass_clock(monkeypatch)
    record = {"head": second, "base": pushed.base, "time": PASSED_AT}
    pushed.record().write_text(
        json.dumps(record if ran is None else {**record, "gates": ran})
    )
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, second, first) == 0
    return calls[0]


@pytest.mark.parametrize(
    ("second_files", "ran", "reused"),
    [
        pytest.param(
            {"pkg/code.txt": "one", "notes.md": "notes"},
            SECRET_SCAN,
            False,
            id="a revert that selects a package gate the pass never ran",
        ),
        pytest.param(
            {"notes.md": "notes"},
            EVERY_GATE,
            True,
            id="a documentation change whose gates the pass ran",
        ),
        pytest.param(
            {"notes.md": "notes"},
            None,
            False,
            id="a pass record without its gate names",
        ),
    ],
)
def test_an_earlier_base_pass_covers_a_push_only_when_it_ran_every_gate_the_push_selects(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    second_files: dict[str, str],
    ran: list[list[str]] | None,
    reused: bool,
) -> None:
    pushed = prepared(
        runner, tmp_path, shipping_policy, monkeypatch, package_files(shipping_policy)
    )
    first = commit_files(pushed, {"pkg/code.txt": "two"})
    second = commit_files(pushed, second_files)
    checked = push_after_pass(pushed, monkeypatch, first, second, ran)
    assert checked[:3] == ["check", "--base", first]
    assert ("--quick" in checked) is reused


def test_a_push_on_a_python_without_pyyaml_runs_the_check_instead_of_reusing_an_earlier_base_pass(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import gate_config

    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0

    def no_yaml(*_: object, **__: object) -> None:
        raise ModuleNotFoundError("No module named 'yaml'", name="yaml")

    monkeypatch.setattr(gate_config, "load_groups", no_yaml)
    pushed.push(monkeypatch, second, first)
    assert pushed.runs() == 2
