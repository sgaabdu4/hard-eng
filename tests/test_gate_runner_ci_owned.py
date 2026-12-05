"""Prove a local full check leaves the tests, security and performance gates to CI when the remote base leaves the check there."""

import re
import sys
from pathlib import Path
from types import ModuleType

import pytest
from conftest import git
from shipping import ShippingPolicy
from test_push_check import HISTORY_SCAN, WORKFLOW_GATES, Pushed

HEAVY = {"suite": "tests", "scan": "security", "speed": "performance"}
CI_LINE = "the full check is left to CI"
RECORD_CODE = (
    "import json, pathlib, sys\n"
    "pathlib.Path({marks!r}).open('a').write(sys.argv[1] + '\\n')\n"
    "pathlib.Path('coverage').mkdir(exist_ok=True)\n"
    "metric = dict(name='m', unit='ops', actual=1, budget=1)\n"
    "pathlib.Path('coverage/budget.json').write_text(json.dumps(dict(version=1, metrics=[metric])))\n"
)
BUDGET = {"type": "performance-budget", "path": "coverage/budget.json"}
FILES = {
    ".gitignore": "__pycache__/\ninstalled.flag\ncoverage/\n",
    ".github/workflows/hard-eng.yml": (
        "name: hard-eng\non: [pull_request]\npermissions: {}\n"
        "concurrency:\n  group: hard-eng\n  cancel-in-progress: true\n"
        "jobs:\n  check:\n    name: check\n    runs-on: ubuntu-latest\n"
        '    steps:\n      - run: python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        "        env:\n"
        "          BASE_SHA: ${{ github.event.pull_request.base.sha || github.event.before }}\n"
    ),
}


def marker_gates(marks: Path, names: list[str]) -> list[dict[str, object]]:
    return [
        {
            "name": name,
            "role": HEAVY[name],
            "command": [
                sys.executable,
                *("-c", RECORD_CODE.format(marks=str(marks)), name),
            ],
        }
        | ({"report": BUDGET} if HEAVY[name] == "performance" else {})
        for name in names
    ]


def ci_owned(
    runner: ModuleType,
    tmp_path: Path,
    policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    key: str = "ci",
    names: list[str] | None = None,
) -> Pushed:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    policy["pre_push_checks"] = key
    policy["pre_push_mutation_seconds"] = 0.0
    marks = tmp_path.parent / f"{tmp_path.name}-marks.txt"
    gates = [
        HISTORY_SCAN,
        *WORKFLOW_GATES,
        *marker_gates(marks, names or ["speed"]),
    ]
    return Pushed(runner, tmp_path, policy, gates, FILES)


def marks_file(pushed: Pushed) -> Path:
    return pushed.root.parent / f"{pushed.root.name}-marks.txt"


def started(pushed: Pushed) -> list[str]:
    marks = marks_file(pushed)
    return marks.read_text().split() if marks.exists() else []


def scheduled(output: str) -> set[str]:
    return set(re.findall(r"^CHECK \./(\w+)$", output, re.MULTILINE)) & set(HEAVY)


def test_a_local_complete_check_leaves_the_heavy_gates_to_ci(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    pushed = ci_owned(runner, tmp_path, shipping_policy, monkeypatch, names=list(HEAVY))
    pushed.task()
    assert pushed.check("--plan-stage", "Complete") == 0
    output = capfd.readouterr().out
    lines = [line for line in output.splitlines() if CI_LINE in line]
    assert len(lines) == 1
    assert all(name in lines[0] for name in HEAVY)
    assert "CI runs them on the PR" in lines[0]
    assert scheduled(output) == set()
    assert pushed.runs() == 1


def test_a_ci_owned_local_check_starts_no_heavy_gate(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = ci_owned(runner, tmp_path, shipping_policy, monkeypatch)
    pushed.task()
    assert pushed.check() == 0
    assert started(pushed) == []
    assert pushed.runs() == 1
    assert not pushed.record().exists()
    assert pushed.check("--full") == 0
    assert started(pushed) == ["speed"]
    assert pushed.record().exists()


def test_full_runs_every_gate_under_a_ci_owned_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    pushed = ci_owned(runner, tmp_path, shipping_policy, monkeypatch, names=list(HEAVY))
    pushed.task()
    pushed.check("--full")
    output = capfd.readouterr().out
    assert scheduled(output) == set(HEAVY)
    assert CI_LINE not in output
    assert pushed.runs() == 1


def test_a_branch_cannot_switch_its_own_check_to_ci(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = ci_owned(runner, tmp_path, shipping_policy, monkeypatch, key="local")
    pushed.policy["pre_push_checks"] = "ci"
    pushed.write_config()
    pushed.task("turn the key on")
    assert pushed.check() == 0
    assert started(pushed) == ["speed"]
    git(pushed.root, "push", "-q", "origin", "feature/pass:main")
    marks_file(pushed).unlink()
    assert pushed.check() == 0
    assert started(pushed) == []


def test_a_ci_run_under_a_ci_owned_base_runs_every_gate(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = ci_owned(runner, tmp_path, shipping_policy, monkeypatch)
    pushed.task()
    assert pushed.check() == 0
    assert started(pushed) == []
    assert pushed.check(env={"GITHUB_ACTIONS": "true"}) == 0
    assert started(pushed) == ["speed"]


def test_an_unreadable_remote_base_runs_the_whole_check(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = ci_owned(runner, tmp_path, shipping_policy, monkeypatch)
    pushed.task()
    assert pushed.check() == 0
    assert started(pushed) == []
    git(pushed.root, "remote", "set-url", "origin", str(tmp_path / "missing.git"))
    assert pushed.check() == 0
    assert started(pushed) == ["speed"]
