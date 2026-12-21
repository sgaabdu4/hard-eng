"""Prove a local full check leaves the tests, security and performance gates to CI when the remote base leaves the check there."""

import re
import sys
from collections.abc import Callable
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
Project = Callable[[str, list[str]], Pushed]


def marker_gate(marks: Path, name: str) -> dict[str, object]:
    gate: dict[str, object] = {
        "name": name,
        "role": HEAVY[name],
        "command": [
            sys.executable,
            *("-c", RECORD_CODE.format(marks=str(marks)), name),
        ],
    }
    if HEAVY[name] == "performance":
        gate["report"] = BUDGET
    return gate


@pytest.fixture
def project(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> Project:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    shipping_policy["pre_push_mutation_seconds"] = 0.0

    def make(key: str, names: list[str]) -> Pushed:
        shipping_policy["pre_push_checks"] = key
        marks = tmp_path.parent / f"{tmp_path.name}-marks.txt"
        gates = [HISTORY_SCAN, *WORKFLOW_GATES]
        gates += [marker_gate(marks, name) for name in names]
        pushed = Pushed(runner, tmp_path, shipping_policy, gates, FILES)
        pushed.task()
        return pushed

    return make


def marks_file(pushed: Pushed) -> Path:
    return pushed.root.parent / f"{pushed.root.name}-marks.txt"


def started(pushed: Pushed) -> list[str]:
    marks = marks_file(pushed)
    return marks.read_text().split() if marks.exists() else []


def scheduled(output: str) -> set[str]:
    return set(re.findall(r"^CHECK \./(\w+)$", output, re.MULTILINE)) & set(HEAVY)


def test_a_local_complete_check_leaves_the_heavy_gates_to_ci(
    project: Project, capfd: pytest.CaptureFixture[str]
) -> None:
    pushed = project("ci", list(HEAVY))
    assert pushed.check("--plan-stage", "Complete") == 0
    output = capfd.readouterr().out
    lines = [line for line in output.splitlines() if CI_LINE in line]
    assert len(lines) == 1
    assert all(name in lines[0] for name in HEAVY)
    assert "CI runs them on the PR" in lines[0]
    assert scheduled(output) == set()
    assert pushed.runs() == 1


OWED = "Hard Eng: no gate failed here; owed to CI: suite, scan, speed."
READY_FOR_SHIP = "Hard Eng: build checks passed — ready for ship; remote delivery is not verified by this check."


@pytest.mark.parametrize(
    ("key", "names", "problem"),
    [
        ("ci", list(HEAVY), False),
        ("ci", list(HEAVY), True),
        ("local", ["speed"], False),
    ],
)
def test_the_check_names_the_gates_owed_to_ci(
    project: Project,
    capfd: pytest.CaptureFixture[str],
    key: str,
    names: list[str],
    problem: bool,
) -> None:
    import failures

    pushed = project(key, names)
    if problem:
        failures.add_problem(pushed.root, "credential", "no signing key")
    assert pushed.check("--plan-stage", "Complete") == 0
    lines = capfd.readouterr().out.splitlines()
    readiness = [line for line in lines if "ready for ship" in line]
    if key == "local":
        assert lines[-1] == READY_FOR_SHIP
        assert not [line for line in lines if "owed to CI" in line]
        return
    assert lines.count(OWED) == 1
    assert readiness == []
    assert ("  1 [credential] no signing key" in lines) is problem


@pytest.mark.parametrize(
    ("stage", "ran", "failed", "tail"),
    [
        (
            "Ready",
            3,
            False,
            [
                "Hard Eng: planning checks passed — ready for build within the authorized scope.",
                "Hard Eng: no gate failed here; owed to CI: suite.",
            ],
        ),
        (None, 3, False, ["Hard Eng: no gate failed here; owed to CI: suite."]),
        (
            "Complete",
            0,
            False,
            [
                "Hard Eng: 0 gates ran; no gate verified this change.",
                "Hard Eng: no gate failed here; owed to CI: suite.",
            ],
        ),
        (
            "Complete",
            3,
            True,
            [
                "Hard Eng: every failure of this run (1):",
                "  gate failed: lint",
                "Hard Eng: verification failed in lint; the next stage is blocked.",
            ],
        ),
    ],
)
def test_each_stage_line_keeps_its_words_and_the_owed_line_follows(
    capsys: pytest.CaptureFixture[str],
    stage: str | None,
    ran: int,
    failed: bool,
    tail: list[str],
) -> None:
    import gate_schedule
    import plans
    from gate_config import Gate, Group
    from reports import leave_to_ci

    suite: Gate = {"name": "suite", "role": "tests", "command": ["true"]}
    groups: list[Group] = [{"path": ".", "checks": [suite]}]
    gate_schedule.CI_LEAVES.set()
    try:
        assert leave_to_ci(groups) == [{"path": ".", "checks": []}]
        capsys.readouterr()
        plans.report_stage(failed, stage, ["lint"], ran=ran)
    finally:
        gate_schedule.CI_LEAVES.clear()
    assert capsys.readouterr().out.splitlines() == tail


def test_a_ci_owned_local_check_starts_no_heavy_gate(project: Project) -> None:
    pushed = project("ci", ["speed"])
    assert pushed.check() == 0
    assert started(pushed) == []
    assert pushed.runs() == 1
    assert not pushed.record().exists()
    assert pushed.check("--full") == 0
    assert started(pushed) == ["speed"]
    assert pushed.record().exists()


def test_full_runs_every_gate_under_a_ci_owned_base(
    project: Project, capfd: pytest.CaptureFixture[str]
) -> None:
    pushed = project("ci", list(HEAVY))
    pushed.check("--full")
    output = capfd.readouterr().out
    assert scheduled(output) == set(HEAVY)
    assert CI_LINE not in output
    assert pushed.runs() == 1


def test_a_branch_cannot_switch_its_own_check_to_ci(project: Project) -> None:
    pushed = project("local", ["speed"])
    pushed.policy["pre_push_checks"] = "ci"
    pushed.write_config()
    pushed.task("turn the key on")
    assert pushed.check() == 0
    assert started(pushed) == ["speed"]
    git(pushed.root, "push", "-q", "origin", "feature/pass:main")
    marks_file(pushed).unlink()
    assert pushed.check() == 0
    assert started(pushed) == []


def test_a_ci_run_under_a_ci_owned_base_runs_every_gate(project: Project) -> None:
    pushed = project("ci", ["speed"])
    assert pushed.check() == 0
    assert started(pushed) == []
    assert pushed.check(env={"GITHUB_ACTIONS": "true"}) == 0
    assert started(pushed) == ["speed"]


@pytest.mark.parametrize(
    "url",
    [
        pytest.param(["origin", "missing.git"], id="missing-remote"),
        pytest.param(["--push", "origin", "no-push"], id="release-canary-no-push"),
    ],
)
def test_an_unreadable_remote_base_runs_the_whole_check(
    project: Project, url: list[str]
) -> None:
    pushed = project("ci", ["speed"])
    assert pushed.check() == 0
    assert started(pushed) == []
    git(pushed.root, "remote", "set-url", *url)
    assert pushed.check() == 0
    assert started(pushed) == ["speed"]


@pytest.mark.parametrize(
    ("language", "reader", "kept_role"),
    [
        ("javascript", "fallow", "format-lint"),
        ("dart", "dart-decimate", "format"),
    ],
)
def test_a_gate_that_reads_coverage_is_left_to_ci_with_the_tests(
    language: str, reader: str, kept_role: str
) -> None:
    from conftest import SOURCE
    from gate_config import Group, parse_config
    from reports import leave_to_ci

    template = SOURCE / f".agents/skills/he/templates/hard-eng.{language}.json"
    config = parse_config(template.read_text())
    groups: list[Group] = [
        *config.get("packages", []),
        {"path": ".", "checks": config["shared"]},
    ]
    every = [gate for group in groups for gate in group["checks"]]
    assert any(gate.get("report", {}).get("type") == reader for gate in every)
    kept = [gate for group in leave_to_ci(groups) for gate in group["checks"]]
    assert kept and all(
        gate.get("report", {}).get("type") != reader
        and gate.get("role") not in {"tests", "security", "performance"}
        for gate in kept
    )
    assert kept_role in {gate.get("role") for gate in kept}


def test_a_ci_owned_push_on_a_hook_python_without_pyyaml_does_not_crash(
    project: Project, monkeypatch: pytest.MonkeyPatch
) -> None:
    pushed = project("ci", [])
    first = git(pushed.root, "rev-parse", "HEAD").strip()
    git(pushed.root, "push", "-q", "origin", "HEAD:feature/pass")
    second = pushed.task("second")
    assert pushed.check("--full") == 0
    assert pushed.record().exists()
    monkeypatch.setitem(sys.modules, "yaml", None)
    assert pushed.push(monkeypatch, second, first) == 0


@pytest.mark.parametrize(
    ("quick", "left"), [(False, True), (False, False), (True, False)]
)
def test_the_run_that_leaves_gates_to_ci_is_marked_for_the_types_gate(
    quick: bool, left: bool
) -> None:
    import gate_schedule
    from conftest import SOURCE
    from reports import quick_groups

    (gate_schedule.CI_LEAVES.clear if left else gate_schedule.CI_LEAVES.set)()
    quick_groups(SOURCE, [], quick, ci_owned=left)
    assert gate_schedule.CI_LEAVES.is_set() == left
    gate_schedule.CI_LEAVES.clear()
