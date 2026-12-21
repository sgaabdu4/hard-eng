"""Cross-check failure handling against validation and the faults planted in plans."""

import json
from itertools import combinations
from pathlib import Path
from types import ModuleType
from unittest.mock import patch

import branch_cache
import gate_config
import gate_schedule
import plans
import process_group
import project_files
import pytest
import regression_red
import run_recap
from conftest import commit, git, init
from gate_config import Gate, GateConfig, Group
from gate_times import gate_key
from plan_order import RegressionCandidate
from test_failure_recap import BLOCK, TWO, _checked
from test_plan_order import ROW, plan
from test_regression_red import _python_group, _write_py_report
from test_regression_red_round10 import _bun_group
from test_swift import app_config, flutter_app, monorepo_app, write

PYTHON = {"pyproject.toml": '[project]\nname="app"\n', "src/main.py": "x = 1\n"}
JS = {
    "package.json": '{"packageManager":"bun@1.3.0","scripts":{"test:coverage":"bun test"}}',
    "src/main.ts": "export const x = 1;\n",
}
TEST_PATH = {
    "python": "tests/test_x.py",
    "javascript": "tests/x.test.ts",
    "dart": "test/x_test.dart",
    "swift": "RunnerTests/RunnerTests.swift",
}


def _layout(root: Path, installer: ModuleType, layout: str) -> GateConfig:
    if layout == "flutter":
        flutter_app(root)
    elif layout == "dart-workspace":
        monorepo_app(root)
        write(root, {"pubspec.yaml": "name: mono\nworkspace:\n  - apps/mobile\n"})
    else:
        init(root)
        if layout == "uv-workspace":
            write(
                root,
                {
                    "pyproject.toml": '[tool.uv.workspace]\nmembers=["packages/*"]\n',
                    "uv.lock": "",
                },
            )
            write(root / "packages/app", PYTHON)
        elif layout == "bun-workspace":
            write(
                root,
                {
                    "package.json": '{"packageManager":"bun@1.3.0","workspaces":["packages/*"]}',
                    "bun.lock": "",
                },
            )
            for member in ("app", "lib"):
                write(root / "packages" / member, JS)
        else:
            write(root, PYTHON | {"uv.lock": ""})
            if layout != "shared":
                folder = root if layout == "same-folder" else root / "web"
                write(folder, JS | {"bun.lock": ""})
    config = app_config(installer, root)
    for group in config["packages"]:
        group["depends_on"] = []
    if layout in {"uv-workspace", "shared"}:
        checks = config["packages"][0]["checks"]
        lock = next(g for g in checks if g["role"] == "lockfiles")
        if layout == "shared":
            checks.remove(lock)
            config["shared"].append(lock)
        else:
            lock["command"] = ["sh", "-c", "uv sync --locked --all-packages"]
    return config


def _loses_install(
    root: Path, config: GateConfig, owner: Group, lock: Gate
) -> list[Group]:
    packages = config["packages"]
    manifests = dict(
        gate_config.package_manifests(root, gate_config.repository_files(root))
    )
    by_directory = {
        (root / g["path"], g.get("language") or manifests.get(g["path"], "")): g
        for g in packages
    }
    missing = []
    index = owner["checks"].index(lock)
    owner["checks"].pop(index)
    try:
        shared = {g.get("role", "") for g in config["shared"]}
        for group in packages:
            try:
                gate_config.validate_package_services(
                    root, group, by_directory, manifests, shared, packages
                )
            except ValueError as error:
                assert "lockfiles" in str(error)
                missing.append(group)
    finally:
        owner["checks"].insert(index, lock)
    return missing


@pytest.mark.parametrize(
    "layout",
    [
        "flutter",
        "dart-workspace",
        "shared",
        "uv-workspace",
        "bun-workspace",
        "nested",
        "same-folder",
    ],
)
def test_validated_install_grants(
    tmp_path: Path, installer: ModuleType, layout: str
) -> None:
    root = tmp_path / "repo"
    config = _layout(root, installer, layout)
    groups = gate_config.config_groups(config)
    locks = [
        (g, gt) for g in groups for gt in g["checks"] if gt.get("role") == "lockfiles"
    ]
    assert len(locks) == (2 if layout in {"nested", "same-folder"} else 1)
    for owner, lock in locks:
        missing = _loses_install(root, config, owner, lock)
        with project_files.keeping("references"):
            gate_config.validate_required_checks(root, config)
            _compare_stops(root, groups, owner, lock, missing)


def _compare_stops(
    root: Path, groups: list[Group], owner: Group, lock: Gate, missing: list[Group]
) -> None:
    paths = {}
    checks = []
    ran = set()
    for group in groups:
        tests = [gt for gt in group["checks"] if gt.get("role") == "tests"]
        if tests:
            paths[id(group)] = (
                Path(group["path"]) / TEST_PATH[group["language"]]
            ).as_posix()
            generate: Gate = {
                "role": "generated",
                "command": ["generate"],
                "name": "generate",
            }
            checks.extend([(group, generate), (group, tests[0])])
        checks.extend(
            (group, gt) for gt in group["checks"] if gt.get("role") == "lockfiles"
        )
    assert paths

    def run(group: Group, gate: Gate) -> bool:
        if gate["role"] != "lockfiles":
            ran.add((paths[id(group)], gate["role"]))
        return gate is lock

    assert gate_schedule.run_checks(checks, run, groups, report_root=root) is None
    tally = run_recap.Tally()
    candidates = [
        RegressionCandidate(path, "x", "x", frozenset({"value"}), "fix")
        for path in paths.values()
    ]
    with (
        patch.object(regression_red, "supported_runner", return_value=True),
        patch.object(regression_red, "resolve_head_node", return_value="x"),
        patch.object(regression_red, "_parent_commit", return_value="base"),
    ):
        chosen = regression_red._targets(
            root,
            "base",
            groups,
            [gate_key(owner, lock, None)],
            None,
            None,
            candidates=candidates,
            tally=tally,
        )
    owed = {paths[id(g)] for g in missing if id(g) in paths}
    free = set(paths.values()) - owed
    assert owed
    assert (
        ran,
        {t.path for t in chosen},
        {key[0] for key in tally.owed.get(run_recap.LOCKFILE, {})},
    ) == (
        {(path, role) for path in free for role in ("generated", "tests")},
        free,
        owed,
    )


def test_only_the_broken_test_gate_owes_a_proof(
    runner: ModuleType,
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    bun, failing = _bun_group("api")
    py = _python_group("api")
    groups = [_python_group(), bun, py]
    for group in groups:
        group["depends_on"] = []
        command = ["bun", "install"] if group is bun else ["uv", "sync"]
        group["checks"].insert(
            0, {"name": "lockfile", "role": "lockfiles", "command": command}
        )
    python = "api/tests/test_x.py"
    js = "api/tests/x.test.ts"
    write(
        repository,
        {
            "hard-eng.gates.json": json.dumps({"packages": groups, "shared": []}),
            "api/value.py": "x = 0\n",
            python: "from value import x\n\ndef test_x(): assert x == 1\n",
            js: 'test("test_x", () => {});\n',
            "uv.lock": "",
            "api/bun.lock": "",
            "api/uv.lock": "",
        },
    )
    commit(repository, "failing value test")
    write(repository, {"api/value.py": "x = 1\n"})
    fix = commit(repository, "fix")
    monkeypatch.setattr(runner, "ROOT", repository)
    monkeypatch.setattr(process_group, "INSTALLS", {})
    monkeypatch.setattr(regression_red, "INSTALLS", process_group.INSTALLS)

    def run(group: Group, gate: Gate, *_args: object) -> bool:
        if group is py and gate["role"] == "tests":
            _write_py_report(repository, python, ["test_x"], pkg="api")
        return group is groups[0] or gate is failing

    monkeypatch.setattr(runner, "run_limited_gate", run)
    with project_files.keeping("references"):
        assert runner.run_gates(groups, 30, None) is None
        assert gate_key(bun, failing, None) == "javascript:api/tests"
        assert gate_key(py, py["checks"][-1], None) == "python:api/tests"
        project_files.KEPT["references"][
            ("regression_targets", str(repository), fix)
        ] = [
            RegressionCandidate(
                path, "test_x", "test_x", frozenset({"api/value.py"}), fix
            )
            for path in (python, js)
        ]
        capsys.readouterr()
        assert (
            regression_red.check_regressions(
                repository, fix, groups, runner.FAILED_GATES, None
            )
            == []
        )
        assert capsys.readouterr().out.splitlines() == [
            (
                "Hard Eng: regression proof owed: its tests gate javascript:api/tests failed in this check; "
                f"a check in which it passes proves it: `{js}::test_x`."
            ),
            "Hard Eng: regression proofs: 1 proved, 0 failed, 1 owed.",
        ]


FAULTS = {
    "risks": (
        "## Risks + recovery",
        "",
        "plan needs one filled '## Risks + recovery' section",
    ),
    "title": ("# Fixture command behavior", "", "plan needs a title"),
    "placeholder": (
        "One test actor.",
        "TBD",
        "plan contains unfilled template placeholders",
    ),
    "bare": (
        "Verify fixture command exits; no product release.",
        "N/A",
        "plan N/A needs an inline reason",
    ),
    "parent": (
        "## Outcome",
        "Parent:\n## Outcome",
        "'Parent:' needs the parent plan's path",
    ),
    "logic": (
        ROW,
        ROW + "\n- [ ] Logic: missing test",
        "Acceptance + steps line needs a `path::test name`",
    ),
    "blockers": (
        "Blockers: None",
        "Blockers: pending",
        "ready/complete plan has unresolved Blockers",
    ),
    "result": (
        "Result: Passed",
        "Result: Failed",
        "Baseline + execution: plan Result 'Failed'",
    ),
    "evidence": (
        "Evidence: Controlled",
        "Controlled",
        "Baseline + execution: plan needs one 'Evidence:' field",
    ),
    "e2e": ("E2E: Passed", "E2E: Invalid", "Verification: plan E2E needs"),
    "service": (
        "Real service:",
        "Service:",
        "Verification: plan needs one 'Real service:' field",
    ),
    "source": ("Single source:", "Owner:", "plan needs one 'Single source:' field"),
    "pin": (
        ROW,
        ROW + "\n- [ ] Pin: N/A — no file",
        "a Pin row needs an acceptance row",
    ),
    "regression": (
        "Same cause: N/A",
        "Same cause: Fix",
        "the Same cause line names a fix",
    ),
    "status": ("Status: Ready", "", "plan needs one 'Status:' field, found 0"),
    "stage": (
        "Status: Ready",
        "Status: Unknown",
        "plan Status must be Draft, Ready or Complete",
    ),
}
HEADERS = {"stage", "status"}
STRUCTURE = {"risks", "title", "placeholder", "parent", "bare"}


def _pairs() -> list[tuple[str, str, bool]]:
    return [
        (first, second, same)
        for first, second in combinations(FAULTS, 2)
        for same in (True, False)
        if not same or second not in HEADERS or first in STRUCTURE
    ]


@pytest.mark.parametrize("cached", [False, True], ids=["full", "cached"])
@pytest.mark.parametrize(("first", "second", "same"), _pairs())
def test_each_fault_has_one_entry(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    first: str,
    second: str,
    same: bool,
    cached: bool,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    a, b = "features/a/PLAN.md", "features/b/PLAN.md"
    content = {}
    expected = []
    for name, kind in ((a, first), (a if same else b, second)):
        before, after, fault = FAULTS[kind]
        content[name] = content.get(name, plan()).replace(before, after, 1)
        expected.append(f"{name}: {fault}")
    write(repository, content)
    commit(repository, "two plan faults")
    if cached:
        key = branch_cache.state_key(repository, base, plans.plan_files(repository))
        branch_cache.remember(key)
        assert branch_cache.passed(key)
    failed, lines, _ = _checked(repository, base, [], capsys)
    assert failed
    assert f"{BLOCK} (2):" in lines, lines
    entries = lines[-3:-1]
    for fault in expected:
        assert sum(fault in entry for entry in entries) == 1, entries
    assert TWO in lines[-1]
