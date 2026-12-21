"""Cross-check failure handling against validation and the faults planted in plans."""

import json
import re
import sys
from itertools import combinations
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock, patch

import branch_cache
import debt
import gate_config
import gate_memory
import gate_schedule
import gate_times
import plans
import process_group
import project_files
import pytest
import regression_red
import run_recap
from conftest import commit, git, init, plan_document
from gate_config import Gate, GateConfig, Group
from gate_times import gate_key
from plan_order import RegressionCandidate, order_problem
from plan_parent import fault_entries
from test_debt import ruff_lint
from test_failure_recap import BLOCK, TWO, _checked
from test_plan_order import FIX, PLAN, REGRESSION, ROW, TEST, fix_plan, plan
from test_regression_red import _python_group, _write_py_report
from test_regression_red_round10 import _bun_group
from test_single_gate_coverage import (
    MAP,
    OTHER,
    SCAN,
    SCAN_RUN,
    TESTS,
    ci_owned,
    entry_point,
    fallow_runs,
    old_map,
    project,
    verdict,
)
from test_swift import app_config, flutter_app, monorepo_app, write

import proof_owner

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
    if layout in {"uv-workspace", "shared", "shared-nested"}:
        checks = config["packages"][0]["checks"]
        lock = next(g for g in checks if g["role"] == "lockfiles")
        if layout != "uv-workspace":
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
        "shared-nested",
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
    assert len(locks) == (
        2 if layout in {"nested", "same-folder", "shared-nested"} else 1
    )
    for owner, lock in locks:
        missing = _loses_install(root, config, owner, lock)
        if layout == "shared-nested":
            if owner["checks"] is config["shared"]:
                assert [g["path"] for g in missing] == ["."]
                missing = config["packages"]
            else:
                assert not missing
                missing = [owner]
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


def test_shared_lint_keeps_the_recorded_package_path(
    runner: ModuleType, repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    lint, py = ruff_lint()
    py.update(language="python", depends_on=[])
    shell = {"name": "lint", "role": "shell", "command": ["shellcheck"]}
    config = {"packages": [py], "shared": [shell]}
    write(repository, {"hard-eng.gates.json": json.dumps(config)})
    monkeypatch.setattr(runner, "ROOT", repository)
    monkeypatch.setattr(runner, "run_limited_gate", Mock(return_value=True))
    with project_files.keeping("references"):
        assert runner.run_gates([py], 30, None)
        output = {gate_key(py, lint, None): "a.py:1 x\nb.py:1 y\n"}
        assert debt.record(repository, [py], set(runner.FAILED_GATES), output) == 0
    base = commit(repository, "record lint findings")
    path = repository / debt.DEBT_FILE
    record = json.loads(path.read_text())
    del next(iter(record["gates"].values()))["a.py:N x"]
    path.write_text(json.dumps(record))
    assert debt.changed_gate_paths(repository, base) == {"."}
    assert debt.shared_names(repository, base, {debt.DEBT_FILE}) == {debt.DEBT_FILE}


def test_same_folder_tests_keep_the_project_peak(
    runner: ModuleType,
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    bun, _ = _bun_group("api")
    groups = [bun, _python_group("api")]
    for group in groups:
        group["depends_on"] = []
    write(
        repository,
        {
            "hard-eng.gates.json": json.dumps({"packages": groups, "shared": []}),
            gate_times.PEAKS_FILE: '{"api/tests":8192}',
        },
    )
    monkeypatch.setattr(runner, "ROOT", repository)
    monkeypatch.setattr(runner, "run_limited_gate", Mock(return_value=False))
    with project_files.keeping("references"):
        assert not runner.run_gates(groups, 30, None)
        peak = gate_times.gate_peaks(repository, None)
        measured = {
            gate_key(g, g["checks"][0], None): 7168 * gate_times.MIB for g in groups
        }
        monkeypatch.setattr(gate_memory.SAMPLER, "peaks", measured)
        monkeypatch.setattr(gate_memory, "measurable", Mock(return_value=True))
        capsys.readouterr()
        gate_memory.report_peaks(repository, None)
        assert [peak(g, g["checks"][0]) for g in groups] == [8192 * gate_times.MIB] * 2
        assert capsys.readouterr().out == ""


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
    monkeypatch.setattr(proof_owner, "INSTALLS", process_group.INSTALLS)

    def run(group: Group, gate: Gate, *_args: object) -> bool:
        if group is py and gate["role"] == "tests":
            _write_py_report(repository, python, ["test_x"], pkg="api")
        return group is groups[0] or gate is failing

    monkeypatch.setattr(runner, "run_limited_gate", run)
    with project_files.keeping("references"):
        assert runner.run_gates(groups, 30, None) is None
        assert gate_key(bun, failing, None) == "api/tests"
        assert gate_key(py, py["checks"][-1], None) == "api/tests"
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
            proof_owner.check_regressions(
                repository, fix, groups, runner.FAILED_GATES, None
            )
            == []
        )
        assert capsys.readouterr().out.splitlines() == [
            (
                "Hard Eng: regression proof owed: its tests gate api/tests failed in this check; "
                f"a check in which it passes proves it: `{js}::test_x`."
            ),
            "Hard Eng: regression proofs: 1 proved, 0 failed, 1 owed.",
        ]


def test_progress_skips_a_moved_historical_plan(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    old = repository / "features/old"
    write(old, {"PLAN.md": "# Historical plan\n"})
    base = commit(repository, "plan before stages")
    old.rename(repository / "features/archive")
    write(repository, {PLAN: plan()})
    commit(repository, "archive the old plan alongside a current plan")
    failed, lines, _ = _checked(repository, base, [], capsys)
    assert not failed, lines


def _remember_push(repository: Path, base: str) -> None:
    key = branch_cache.state_key(repository, base, plans.plan_files(repository))
    branch_cache.remember(key)
    assert branch_cache.passed(key)


@pytest.mark.parametrize("cached", [False, True], ids=["full", "cached"])
def test_two_rows_for_one_late_test_count_once(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    cached: bool,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    other = "src/total.py"
    write(
        repository, {PLAN: fix_plan(f"{REGRESSION}\n{REGRESSION.replace(FIX, other)}")}
    )
    commit(repository, "one regression test covers two files")
    write(repository, {FIX: "x = 1\n", other: "y = 1\n"})
    commit(repository, "fix both files")
    write(repository, {TEST: "def test_tax():\n    assert True\n"})
    commit(repository, "late regression test")
    if cached:
        _remember_push(repository, base)
    failed, lines, _ = _checked(repository, base, [], capsys)
    assert failed
    assert f"{BLOCK} (1):" in lines, lines
    category = "regression proof failed" if cached else "plan fault"
    assert f"  {category}: {PLAN}: regression first" in lines[-2]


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
        _remember_push(repository, base)
    failed, lines, _ = _checked(repository, base, [], capsys)
    assert failed
    assert f"{BLOCK} (2):" in lines, lines
    entries = lines[-3:-1]
    for fault in expected:
        assert sum(fault in entry for entry in entries) == 1, entries
    assert TWO in lines[-1]


def _api(text: str) -> str:
    return text.replace(TEST, f"api/{TEST}").replace(FIX, f"api/{FIX}")


def test_one_default_check_reports_three_unrelated_faults(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(process_group, "leaves_full_check_to_ci", ci_owned)
    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    monkeypatch.setattr(gate_config, "require_roles", Mock())
    (web / "calls.txt").write_text("0")
    old_map(web)
    config = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    api = _python_group("api")
    config["packages"].append(
        {**api, "depends_on": [], "performance_exception": "fixture"}
    )
    write(
        tmp_path,
        {
            "hard-eng.gates.json": json.dumps(config),
            ".gitignore": "coverage/\n__pycache__/\n",
            f"api/{FIX}": "def total(x: int) -> int:\n    return x\n",
            "api/pyproject.toml": '[project]\nname="api"\n',
        },
    )
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "the project before the change")
    other = _api(plan()).replace("## Risks + recovery", "", 1)
    write(tmp_path, {PLAN: _api(fix_plan()), "features/other/PLAN.md": other})
    commit(tmp_path, "two plans")
    body = "def test_works():\n    assert True\n\ndef test_tax():\n    assert True\n"
    write(tmp_path, {f"api/{TEST}": body})
    before = commit(tmp_path, "a regression test that passes before the fix")
    write(
        tmp_path,
        {
            f"api/{FIX}": "def total(x: int) -> int:\n    return x + 1\n",
            "web/src/grade.ts": "export function grade(score: number): string {\n"
            "  return score > 6 ? 'A' : 'F';\n}\n",
        },
    )
    commit(tmp_path, "fix")
    capsys.readouterr()
    check = [".hooks/hard-eng.py", "check", "--base", base]
    assert entry_point(runner, monkeypatch, check) == 1
    out = capsys.readouterr().out.splitlines()
    proof = (
        f"`api/{TEST}::test_tax` passes on the code before the fix at "
        f"`{before[:12]}`; it does not reproduce the bug."
    )
    assert (
        "Hard Eng: the full check is left to CI. These gates did not run here: "
        "tests, dead-code-duplicates. CI runs them on the PR. Use --full to run "
        "them here."
    ) in out
    assert out[-4:] == [
        f"{BLOCK} (2):",
        (
            "  plan fault: features/other/PLAN.md: plan needs one filled "
            "'## Risks + recovery' section"
        ),
        f"  regression proof failed: {proof}",
        f"Hard Eng: verification failed; {TWO}; the next stage is blocked.",
    ]
    assert f"FAIL {proof}" in out
    assert "Hard Eng: regression proofs: 0 proved, 1 failed, 0 owed." in out
    assert "CHECK web/tests" not in out
    assert (fallow_runs(tmp_path), (web / MAP).stat().st_mtime) == ([], 1)
    assert entry_point(runner, monkeypatch, [*check[:2], "--full", *check[2:]]) == 1
    assert verdict(capsys.readouterr().out)[-1] == "FAIL dead-code-duplicates"
    assert SCAN_RUN in fallow_runs(tmp_path)


TAX_TEST = "def test_tax():\n    assert True\n"
WORDS = {
    "changed": [FIX],
    "name": ["total"],
    "mixed": [FIX, "total"],
    "unchanged": ["src/old.py"],
}


def _word_case(
    root: Path, monkeypatch: pytest.MonkeyPatch, words: str, test: str, mode: str
) -> list[str]:
    write(
        root, {"src/old.py": "x = 0\n"} | ({TEST: TAX_TEST} if test == "base" else {})
    )
    base = commit(root, "base")
    named = ", ".join(f"`{word}`" for word in WORDS[words])
    write(
        root,
        {
            PLAN: fix_plan(
                f"- [ ] Regression: the total skips tax; {named} → `{TEST}::test_tax`"
            )
        },
    )
    commit(root, "plan")
    steps = [(FIX, "x = 1\n"), (TEST, TAX_TEST)]
    for name, text in steps if test == "late" else [(TEST, TAX_TEST), (FIX, "x = 1\n")]:
        if not (name == TEST and test == "base"):
            write(root, {name: text})
            commit(root, name)
    if mode == "push":
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/tax")
    else:
        monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    try:
        order_problem(root, base)
    except ValueError as error:
        return sorted(
            re.sub(r"commit [0-9a-f]{12}", "commit <sha>", e)
            for e in fault_entries(error)
        )
    return []


def _unchanged(*words: str) -> str:
    named = ", ".join(f"`{word}`" for word in words)
    return (
        f"{PLAN}: the Regression row of `{TEST}::test_tax` names {named}, which no "
        "commit of this branch changes; name each fixed file by its path"
    )


@pytest.mark.parametrize("words", ["name", "mixed"])
def test_a_regression_word_that_no_commit_changes_is_a_plan_problem(
    repository: Path, monkeypatch: pytest.MonkeyPatch, words: str
) -> None:
    assert _word_case(repository, monkeypatch, words, "before", "full") == [
        _unchanged("total")
    ]


WORD_FAMILIES = [
    f"{words}-{test}-{mode}"
    for words in WORDS
    for test in ("before", "late", "base")
    for mode in ("full", "push")
]


LATE = (
    f"{PLAN}: regression first — `{TEST}::test_tax` was added in commit <sha>, with "
    "or after the fix in commit <sha>; commit the failing test first: rebuild the "
    "branch so that this commit comes first, then push it again"
)
BASE_WORDS = {family: list[str]() for family in WORD_FAMILIES} | {
    "changed-late-full": [LATE],
    "changed-late-push": [LATE],
    "mixed-late-full": [LATE],
    "mixed-late-push": [LATE],
}
NEW_WORDS = {
    f"{words}-{test}-{mode}": [_unchanged(word)]
    for words, word in (
        ("name", "total"),
        ("mixed", "total"),
        ("unchanged", "src/old.py"),
    )
    for test in ("before", "late")
    for mode in ["full"]
}


def test_the_word_rule_keeps_every_base_result_without_a_fault(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for family in WORD_FAMILIES:
        root = tmp_path / family
        init(root)
        wanted = sorted(BASE_WORDS[family] + NEW_WORDS.get(family, []))
        assert _word_case(root, monkeypatch, *family.split("-")) == wanted, family


COVERED = "Sources: one issue, read in full; one note, read in full\nReviewer: found nothing\nDeliverables: None\n"
QUESTION = "keep part {n} out"
ROW_FORMS = {
    "answered": "- item {n}: Proposal — keep part {n} out; yes — user, chat of 1 Dec",
    "proposal": "- item {n}: Proposal — keep part {n} out",
    "open": "- item {n}: Open — keep part {n} out",
    "in-scope": "- item {n}: In scope — The app works",
    "later": "- item {n}: Later — client, call of 1 Dec",
}


def _asked_plan(status: str, form: str, asks: bool, count: int = 1) -> str:
    text = plan_document() if status == "Complete" else plan()
    rows = "\n".join(ROW_FORMS[form].format(n=n) for n in range(count))
    if status == "Complete":
        rows = rows.replace("The app works", "Observe the configured command exit")
    asked = " ".join(f"{QUESTION.format(n=n)}?" for n in range(count))
    text = text.replace(
        "Sources: N/A — the request is the only source.", COVERED + rows
    )
    text = text.replace(
        "Blockers: None", f"Blockers: {asked}" if asks else "Blockers: None"
    )
    return text.replace("Status: Ready", f"Status: {status}")


@pytest.mark.parametrize("argv", ["check", "stop"])
def test_a_ready_plan_reports_blockers_and_the_rows_that_wait_on_them(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    argv: str,
) -> None:
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", argv])
    base = git(repository, "rev-parse", "HEAD")
    write(repository, {PLAN: _asked_plan("Ready", "proposal", True, 30)})
    commit(repository, "a Ready plan whose proposals wait in Blockers")
    failed, lines, _ = _checked(repository, base, [], capsys)
    entries = [line for line in lines if line.startswith("  plan fault: ")]
    text = "\n".join(entries)
    assert failed
    assert "ready/complete plan has unresolved Blockers" in entries[0]
    assert len(entries) == (31 if argv == "check" else 1)
    for n in range(30):
        assert (
            f"row 'item {n}: Proposal — keep part {n} out' is a proposal with no answer"
            in text
        )


QUESTION_FAMILIES = [
    f"{status}:{form}:{asks}"
    for status in ("Draft", "Ready", "Complete")
    for form in ROW_FORMS
    for asks in ("asked", "none")
]
SHOWN = {
    "approval handoff prepared; authorization": "H",
    "decisions to resolve: keep part 0 out?": "D",
    "ready/complete plan has unresolved Block": "B",
    "Sources + coverage: row 'item 0: Proposa": "P",
    "Sources + coverage: row 'item 0: Open — ": "O",
}
BASE_QUESTIONS = {
    "Draft:answered:asked": "HD",
    "Draft:answered:none": "H",
    "Draft:proposal:asked": "HD",
    "Draft:proposal:none": "P",
    "Draft:open:asked": "HD",
    "Draft:open:none": "O",
    "Draft:in-scope:asked": "HD",
    "Draft:in-scope:none": "H",
    "Draft:later:asked": "HD",
    "Draft:later:none": "H",
    "Ready:answered:asked": "B",
    "Ready:answered:none": "",
    "Ready:proposal:asked": "B",
    "Ready:proposal:none": "P",
    "Ready:open:asked": "B",
    "Ready:open:none": "O",
    "Ready:in-scope:asked": "B",
    "Ready:in-scope:none": "",
    "Ready:later:asked": "B",
    "Ready:later:none": "",
    "Complete:answered:asked": "B",
    "Complete:answered:none": "",
    "Complete:proposal:asked": "B",
    "Complete:proposal:none": "P",
    "Complete:open:asked": "B",
    "Complete:open:none": "O",
    "Complete:in-scope:asked": "B",
    "Complete:in-scope:none": "",
    "Complete:later:asked": "B",
    "Complete:later:none": "",
}
NEW_QUESTIONS = {
    "Ready:proposal:asked": "P",
    "Ready:open:asked": "O",
    "Complete:proposal:asked": "P",
    "Complete:open:asked": "O",
}


def _question_case(root: Path, family: str) -> str:
    status, form, asks = family.split(":")
    path = root / f"{status}-{form}-{asks}.md"
    path.write_text(_asked_plan(status, form, asks == "asked"))
    if status == "Draft":
        found = plans._draft_errors(path.read_text())[0]
    else:
        try:
            plans.validate_plan(path)
            found = list[str]()
        except ValueError as error:
            found = fault_entries(error)
    return "".join(SHOWN[entry[:40]] for entry in found)


def test_the_question_rule_keeps_every_base_result_without_a_fault(
    tmp_path: Path,
) -> None:
    for family in QUESTION_FAMILIES:
        wanted = BASE_QUESTIONS[family] + NEW_QUESTIONS.get(family, "")
        assert _question_case(tmp_path, family) == wanted, family
