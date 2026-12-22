"""Each regression candidate that a check does not prove is named as owed, with its reason (#1634)."""

import json
import shutil
import subprocess
import sys
import threading
from collections.abc import Callable, Sequence
from functools import partial
from pathlib import Path
from types import ModuleType
from typing import cast

import bun_reach
import gate_schedule
import plans
import process_group
import project_files
import pytest
import regression_red
import test_shards
from conftest import SOURCE, commit, git
from gate_config import Gate, Group
from plan_order import RegressionCandidate, order_problem
from reports import quick_groups
from test_plan_order import PLAN, write
from test_regression_red import (
    _fix_plan,
    _python_group,
    _setup_calc_fix,
    _stub_finish_check,
    _write_py_report,
)
from test_shards import LOG_HOOKS, project_groups

shard_project = test_shards.shard_project
TEST = "tests/test_calc.py"
TAX = f"{TEST}::test_tax"
RATE = f"{TEST}::test_rate"
NO_HEAD = (
    "the report of its tests gate ./tests holds no passing result for it from this "
    "check"
)
Owe = Callable[..., list[str]]


def _cand(
    fix: str, name: str = "test_tax", files: str = "src/calc.py"
) -> RegressionCandidate:
    return RegressionCandidate(TEST, name, name, frozenset({files}), fix)


def _owed(
    repo: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    groups: list[Group],
    cands: Sequence[RegressionCandidate],
    failed: Sequence[str] = (),
    shard: str | None = None,
    *,
    watch: list[list[str]] | None = None,
    fails: bool = False,
    since: float | None = None,
) -> list[str]:
    import proof_owner

    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    base = git(repo, "rev-parse", "HEAD")
    capsys.readouterr()
    with project_files.keeping("references"):
        project_files.KEPT["references"][("regression_targets", str(repo), base)] = (
            list(cands)
        )
        real: Callable[..., object] = subprocess.Popen

        def counting(args: object, *rest: object, **keywords: object) -> object:
            if watch is not None and isinstance(args, list):
                watch.append([str(word) for word in cast(list[object], args)])
            return real(args, *rest, **keywords)

        monkeypatch.setattr(subprocess, "Popen", counting)
        try:
            found = proof_owner.check_regressions(
                repo, base, groups, failed, shard, since
            )
        finally:
            monkeypatch.setattr(subprocess, "Popen", real)
        assert bool(found) is fails
    return capsys.readouterr().out.splitlines()


@pytest.fixture
def owe(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> Owe:
    return partial(_owed, repository, capsys, monkeypatch)


@pytest.fixture
def fix(repository: Path) -> str:
    (repository / "src").mkdir(exist_ok=True)
    (repository / "src/calc.py").write_text("def total(x: int) -> int:\n    return x\n")
    return commit(repository, "fix")


def _expect(reason: str, *names: str) -> list[str]:
    shown = ", ".join(f"`{name}`" for name in names)
    return [
        f"Hard Eng: regression proof owed: {reason}: {shown}.",
        f"Hard Eng: regression proofs: 0 proved, 0 failed, {len(names)} owed.",
    ]


def _bare() -> list[Group]:
    return [cast(Group, {**_python_group(), "checks": []})]


def _one(language: str, command: list[str]) -> list[Group]:
    gate = cast(Gate, {"name": "tests", "role": "tests", "command": command})
    return [cast(Group, {"path": ".", "language": language, "checks": [gate]})]


BunRow = Callable[[int | None, int], tuple[str, int, list[str], list[str]]]
BUN_ROW = "tests/calc.test.ts::tax"
PROVED = "Hard Eng: regression proofs: 1 proved, 0 failed, 0 owed."
FAILED = "Hard Eng: regression proofs: 0 proved, 1 failed, 0 owed."


def _configure(repo: Path, groups: list[Group]) -> None:
    (repo / "hard-eng.gates.json").write_text(
        json.dumps({"packages": groups, "shared": []})
    )


def _ci_check(
    repo: Path,
    base: str,
    groups: list[Group],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> tuple[int, list[str]]:
    report = plans.report_stage
    _stub_finish_check(monkeypatch)
    monkeypatch.setattr(plans, "report_stage", report)
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    with project_files.keeping("references"), (repo / ".git/lock").open("w+") as lock:
        assert order_problem(repo, base) is None
        kept = quick_groups(repo, groups, quick=False, ci_owned=True)
        capsys.readouterr()
        try:
            failed = process_group.finish_check(
                lock,
                repo,
                base,
                (None, frozenset(), 0.0, True),
                (False, "Complete", [], [], []),
                (False, False, None, None, kept),
            )
        finally:
            gate_schedule.CI_LEAVES.clear()
    return int(failed), capsys.readouterr().out.splitlines()


@pytest.fixture
def bun_row(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> BunRow:
    store = repository.parent / "store"
    store.mkdir()
    program = store / "bun"
    program.write_text(
        '#!/bin/sh\nprintf "%s\\n" "$PWD" >> "$0.log"\n'
        'if [ -f calc.ts ]; then exec "$REAL_BUN" "$@"; fi\n'
        '"$REAL_BUN" "$@" || status=$?\n[ "$status" = 1 ] || exit 2\n'
        # Bun versions on PATH differ on whether a load error writes XML.
        'for word in "$@"; do case $word in --reporter-outfile=*)\n'
        '[ -s "${word#*=}" ] && exit 1\n'
        "cat > \"${word#*=}\" <<'XML'\n"
        '<testsuite file="tests/calc.test.ts"><testcase name="(unhandled error)">'
        '<failure type="ResolveMessage" message="Cannot find module &apos;../calc&apos;"/>'
        "</testcase></testsuite>\nXML\n;; esac; done\nexit 1\n"
    )
    program.chmod(0o755)
    log = store / "bun.log"
    monkeypatch.setenv("REAL_BUN", str(shutil.which("bun")))
    monkeypatch.setattr(bun_reach, "pinned_bun", lambda: ("pin", store))
    groups = _one("javascript", ["bun", "test"])
    groups[0]["checks"][0]["report"] = {"type": "lcov-tests", "tests": "suite.xml"}
    _configure(repository, groups)
    (repository / "suite.xml").write_text("keep")

    def run(old: int | None, new: int) -> tuple[str, int, list[str], list[str]]:
        if old is not None:
            write(repository, "calc.ts", f"export const tax = {old};\n")
        base = commit(repository, "base")
        row = f"- [ ] Regression: tax is wrong; `calc.ts` → `{BUN_ROW}`"
        write(repository, PLAN, _fix_plan(row))
        commit(repository, "plan")
        write(
            repository,
            "tests/calc.test.ts",
            'import { expect, test } from "bun:test";\n'
            'import { tax } from "../calc";\n'
            'test("tax", () => { expect(tax).toBe(2); });\n',
        )
        before = commit(repository, "test tax")
        write(repository, "calc.ts", f"export const tax = {new} + 0;\n")
        commit(repository, "fix tax")
        code, out = _ci_check(repository, base, groups, monkeypatch, capsys)
        assert (repository / "suite.xml").read_text() == "keep"
        starts = log.read_text().splitlines() if log.exists() else []
        return before[:12], code, out, starts

    return run


def _refusal(code: int, out: list[str], message: str) -> None:
    assert (code, out) == (
        1,
        [
            f"FAIL {message}",
            FAILED,
            "Hard Eng: every failure of this run (1):",
            f"  regression proof failed: {message}",
            (
                "Hard Eng: verification failed; 1 failure that is not a gate is listed "
                "above; the next stage is blocked."
            ),
        ],
    )


def test_ci_rejects_a_test_that_passes_before_the_fix(bun_row: BunRow) -> None:
    before, code, out, _ = bun_row(2, 2)
    _refusal(
        code,
        out,
        f"`{BUN_ROW}` passes on the code before the fix at `{before}`; "
        "it does not reproduce the bug.",
    )


def test_ci_rejects_a_missing_import_before_the_fix(bun_row: BunRow) -> None:
    _, code, out, _ = bun_row(None, 2)
    assert code == 0
    assert out[:2] == _expect(
        "its tests gate ./tests on the pre-fix tree: its result does not name this test",
        BUN_ROW,
    )


def test_ci_rejects_a_failure_at_the_head(bun_row: BunRow, repository: Path) -> None:
    _, code, out, runs = bun_row(0, 1)
    _refusal(
        code,
        out,
        f"`{BUN_ROW}` fails at the head, so it cannot prove the fix; "
        "make it pass at the head first.",
    )
    assert runs == [str(repository.resolve())]


def test_ci_proves_a_good_row(bun_row: BunRow, repository: Path) -> None:
    _, code, out, runs = bun_row(0, 2)
    assert (code, out[0]) == (0, PROVED)
    assert len(runs) == 2
    assert runs[0] == str(repository.resolve())
    assert runs[1] != runs[0]


def test_local_proof_keeps_its_output_and_starts(
    repository: Path,
    owe: Owe,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    base, _ = _setup_calc_fix(
        repository,
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(1) == 2\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    fix = git(repository, "rev-parse", "HEAD")
    _write_py_report(repository, TEST, ["test_tax"])
    starts: list[list[str]] = []
    assert owe([_python_group()], [_cand(fix)], watch=starts) == [PROVED]
    assert [cmd[0] for cmd in starts] == ["git"] * 4 + [sys.executable, "git"]
    code, out = _ci_check(repository, base, [_python_group()], monkeypatch, capsys)
    assert (code, out[0]) == (0, PROVED)


@pytest.mark.parametrize("xcode", [False, True])
def test_ci_owes_an_unavailable_runner(
    repository: Path, owe: Owe, fix: str, monkeypatch: pytest.MonkeyPatch, xcode: bool
) -> None:
    path = "Tests/TaxTests.swift" if xcode else TEST
    cand = RegressionCandidate(path, "test_tax", "test_tax", frozenset({"tax"}), fix)
    if xcode:
        monkeypatch.setattr(sys, "platform", "linux")
        groups = _one("swift", ["xcodebuild", "test"])
    else:
        groups = _one("python", ["absent-python", "-m", "pytest"])
    _configure(repository, groups)
    gate_schedule.CI_LEAVES.set()
    try:
        out = owe(_bare(), [cand])
    finally:
        gate_schedule.CI_LEAVES.clear()
    reason = (
        "its tests gate ./tests gave no result at the head (no exit code): "
        "[Errno 2] No such file or directory: 'absent-python'"
    )
    if xcode:
        reason = "its tests gate ./tests needs Xcode on macOS"
    assert out == _expect(reason, f"{path}::test_tax")


@pytest.mark.parametrize("groups", [[], [_python_group("other")]])
def test_ci_rejects_an_unprovable_row(
    repository: Path, owe: Owe, fix: str, groups: list[Group]
) -> None:
    _configure(repository, groups)
    gate_schedule.CI_LEAVES.set()
    try:
        out = owe(_bare(), [_cand(fix)], fails=True)
    finally:
        gate_schedule.CI_LEAVES.clear()
    assert out == [
        f"FAIL `{TAX}`: no tests gate of this check runs tests at its path in its language.",
        FAILED,
    ]


def test_ci_reports_each_blocked_candidate_once(
    repository: Path, owe: Owe, fix: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = git(repository, "rev-list", "--max-parents=0", "HEAD")
    write(repository, TEST, "def test_tax():\n    assert 2 > 1\n")
    _write_py_report(repository, TEST, ["test_rate"])
    swift = RegressionCandidate(
        "Tests/Tax.swift", "testTax", "testTax", frozenset({"Package.resolved"}), fix
    )
    groups = [_python_group(), *_one("swift", ["swift", "test"])]
    for group in groups:
        group["depends_on"] = []
    _configure(repository, groups)
    gate_schedule.CI_LEAVES.set()
    try:
        out = owe(
            _bare(), [_cand(root), swift, _cand(fix, "test_rate"), swift], fails=True
        )
        monkeypatch.setitem(process_group.INSTALLS, "python:.", False)
        install = owe(_bare(), [_cand(fix)], fails=True)
    finally:
        gate_schedule.CI_LEAVES.clear()
    assert out == [
        f"FAIL `{TAX}`: its fix commit {root[:12]} has no parent commit.",
        (
            "FAIL `Tests/Tax.swift::testTax`: its fix changes Podfile.lock or "
            "Package.resolved, and Hard Eng does not run a Swift test before such a fix."
        ),
        _expect(
            "its tests gate ./tests at the head: its result does not name this test",
            RATE,
        )[0],
        "Hard Eng: regression proofs: 0 proved, 2 failed, 1 owed.",
    ]
    assert install == [
        (
            f"FAIL `{TAX}`: the install or code generation of . failed in this check; "
            "a check after it passes proves it."
        ),
        FAILED,
    ]


def test_a_check_that_left_tests_to_ci_owes_each_proof_to_the_ci_run(
    owe: Owe, fix: str, repository: Path
) -> None:
    _configure(repository, _one("python", ["absent-python", "-m", "pytest"]))
    gate_schedule.CI_LEAVES.set()
    try:
        out = owe(_bare(), [_cand(fix), _cand(fix, "test_rate")])
    finally:
        gate_schedule.CI_LEAVES.clear()
    reason = (
        "its tests gate ./tests gave no result at the head (no exit code): "
        "[Errno 2] No such file or directory: 'absent-python'"
    )
    assert out == _expect(reason, TAX, RATE)


def test_a_check_with_no_tests_gate_owes_the_proof(owe: Owe, fix: str) -> None:
    assert owe(_bare(), [_cand(fix)]) == _expect("no tests gate ran in this check", TAX)


def test_an_unsupported_language_owes_the_proof(owe: Owe, fix: str) -> None:
    files = frozenset({"src/lib.rs"})
    cand = RegressionCandidate("src/lib.rs", "test_tax", "test_tax", files, fix)
    reason = "Hard Eng has no run before the fix for rust tests of ./tests"
    assert owe(_one("rust", ["cargo", "test"]), [cand]) == _expect(
        reason, "src/lib.rs::test_tax"
    )


def _shard_fix(
    root: Path, groups: list[Group] | None = None
) -> tuple[list[Group], list[Group], str]:
    groups = groups or project_groups(2)
    config = json.dumps({"packages": groups, "shared": []})
    (root / "hard-eng.gates.json").write_text(config)
    with (root / ".git/config").open("a") as settings:
        settings.write("[user]\n\tname = Fixture\n\temail = fixture@example.invalid\n")
    fix = commit(root, "fix")
    return groups, process_group.select_gate(groups, None, "1", groups), fix


def _shard_cands(fix: str, *names: str) -> list[RegressionCandidate]:
    files = frozenset({"lib.py"})
    return [RegressionCandidate(n, "test_it", "test_it", files, fix) for n in names]


def _first_shard(runner: ModuleType, groups: list[Group], chosen: list[Group]) -> bool:
    gate = chosen[0]["checks"][0]
    return runner.run_gate(chosen[0], gate, 300, threading.Lock(), groups)


SHARD_FAILED = (
    "its tests gate ./tests@shard failed in this check; a check in which it passes "
    "proves it"
)


def test_a_gate_of_another_shard_owes_the_proof_to_that_shard(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    groups, chosen, fix = _shard_fix(shard_project)
    names = ["tests/test_b.py", "tests/check_c.py"]
    cands = _shard_cands(fix, *names)
    owed = partial(_owed, shard_project, capsys, monkeypatch, chosen, cands)
    unknown = (
        "the report of its tests gate ./tests@shard holds no passing result for it "
        "from this check"
    )
    assert owed(shard="1") == _expect(unknown, *(f"{n}::test_it" for n in names))
    assert _first_shard(runner, groups, chosen) is False
    assert owed(shard="1") == [
        "Hard Eng: regression proof owed: 2 tests run in shard 2; that job proves them.",
        "Hard Eng: regression proofs: 0 proved, 0 failed, 2 owed.",
    ]
    one = _owed(shard_project, capsys, monkeypatch, chosen, cands[:1], shard="1")
    assert one == [
        "Hard Eng: regression proof owed: 1 test runs in shard 2; that job proves it.",
        "Hard Eng: regression proofs: 0 proved, 0 failed, 1 owed.",
    ]


@pytest.fixture
def failed_shard(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> Owe:
    groups, chosen, fix = _shard_fix(shard_project)
    test_a = shard_project / "tests/test_a.py"
    test_a.write_text(test_a.read_text().replace("pass", "assert False"))
    assert _first_shard(runner, groups, chosen) is True
    assert runner.FAILED_GATES == ["./tests@shard"]

    def owed(*names: str) -> list[str]:
        cands = _shard_cands(fix, *names)
        failed = runner.FAILED_GATES
        return _owed(shard_project, capsys, monkeypatch, chosen, cands, failed, "1")

    return owed


def test_a_failed_shard_keeps_the_split_of_the_other_shard(failed_shard: Owe) -> None:
    assert failed_shard("tests/test_a.py", "tests/test_b.py") == [
        f"Hard Eng: regression proof owed: {SHARD_FAILED}: `tests/test_a.py::test_it`.",
        "Hard Eng: regression proof owed: 1 test runs in shard 2; that job proves it.",
        "Hard Eng: regression proofs: 0 proved, 0 failed, 2 owed.",
    ]


def test_a_failed_gate_whose_split_keeps_every_test_here_prints_no_shard_line(
    failed_shard: Owe,
) -> None:
    assert failed_shard("tests/test_a.py") == _expect(
        SHARD_FAILED, "tests/test_a.py::test_it"
    )


def test_a_failed_gate_with_no_saved_split_owes_each_proof_to_it(
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _, chosen, fix = _shard_fix(shard_project)
    names = ["tests/test_a.py", "tests/test_b.py"]
    cands = _shard_cands(fix, *names)
    failed = ["./tests@shard"]
    out = _owed(shard_project, capsys, monkeypatch, chosen, cands, failed, "1")
    assert out == _expect(SHARD_FAILED, *(f"{n}::test_it" for n in names))


def test_of_two_gates_one_failed_each_test_keeps_its_own_gate_reason(
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _, _, fix = _shard_fix(shard_project)
    cands = _shard_cands(fix, "tests/test_b.py", "tests/child/test_child.py")
    groups = project_groups(None)
    out = _owed(shard_project, capsys, monkeypatch, groups, cands, ["./tests"])
    failed = (
        "its tests gate ./tests failed in this check; a check in which it passes "
        "proves it"
    )
    no_head = (
        "the report of its tests gate tests/child/tests holds no passing result for "
        "it from this check"
    )
    assert out == [
        f"Hard Eng: regression proof owed: {failed}: `tests/test_b.py::test_it`.",
        (
            f"Hard Eng: regression proof owed: {no_head}: "
            "`tests/child/test_child.py::test_it`."
        ),
        "Hard Eng: regression proofs: 0 proved, 0 failed, 2 owed.",
    ]


NESTED, CHILD = "tests/child/test_big.py", "tests/child/test_child.py"
COVERED = json.dumps(
    {"files": {"lib.py": {"summary": {"covered_lines": 1, "num_statements": 1}}}}
)


def _line(reason: str, name: str) -> str:
    return f"Hard Eng: regression proof owed: {reason}: `{name}::test_it`."


def _count(owed: int) -> str:
    return f"Hard Eng: regression proofs: 0 proved, 0 failed, {owed} owed."


def _failed(key: str) -> str:
    return f"its tests gate {key} failed in this check; a check in which it passes proves it"


def _unproved(key: str) -> str:
    return f"the report of its tests gate {key} holds no passing result for it from this check"


OWN_GATE_ROWS = {
    "parent_passes_nested_fails_sharded": (
        2,
        NESTED,
        (".", "tests/child"),
        (NESTED, CHILD),
        [
            _line(_failed("tests/child/tests@shard"), NESTED),
            "Hard Eng: regression proof owed: 1 test runs in shard 2; that job proves it.",
            _count(2),
        ],
    ),
    "parent_passes_nested_fails": (
        None,
        NESTED,
        (".", "tests/child"),
        (NESTED,),
        [_line(_failed("tests/child/tests"), NESTED), _count(1)],
    ),
    "nested_passes_parent_fails_nested_test": (
        None,
        "tests/test_a.py",
        (".",),
        (CHILD,),
        [_line(_unproved("tests/child/tests"), CHILD), _count(1)],
    ),
    "parent_fails_parent_test": (
        None,
        "tests/test_a.py",
        (".",),
        ("tests/test_b.py",),
        [_line(_failed("./tests"), "tests/test_b.py"), _count(1)],
    ),
    "both_pass": (
        None,
        "",
        (),
        ("tests/test_b.py", CHILD),
        [
            _line(_unproved("./tests"), "tests/test_b.py"),
            _line(
                "the reports of its tests gates tests/child/tests, ./tests hold no "
                "passing result for it from this check",
                CHILD,
            ),
            _count(2),
        ],
    ),
}


@pytest.mark.parametrize(
    ("shards", "broken", "ran", "names", "lines"),
    OWN_GATE_ROWS.values(),
    ids=OWN_GATE_ROWS.keys(),
)
def test_an_owed_proof_takes_the_reason_of_the_most_specific_gate_that_ran_the_test(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    shards: int | None,
    broken: str,
    ran: tuple[str, ...],
    names: tuple[str, ...],
    lines: list[str],
) -> None:
    (shard_project / NESTED).write_text(
        f"def test_it() -> None:\n    pass\n# {'x' * 3000}\n"
    )
    log = str(shard_project / "log.txt")
    (shard_project / "conftest.py").write_text(LOG_HOOKS.format(log=log, low=COVERED))
    groups = project_groups(shards)
    groups[1]["checks"] = [test_shards.shard_gate(shards)]
    _, chosen, fix = _shard_fix(shard_project, groups)
    if broken:
        test = shard_project / broken
        test.write_text(test.read_text().replace("pass", "assert False"))
    shard = "1" if shards else None
    chosen = chosen if shards else groups
    for group in [group for group in chosen if group["path"] in ran]:
        runner.run_gate(group, group["checks"][0], 300, threading.Lock(), groups)
    cands = _shard_cands(fix, *names)
    failed = runner.FAILED_GATES
    out = _owed(shard_project, capsys, monkeypatch, chosen, cands, failed, shard)
    assert (len(failed), out) == (int(bool(broken)), lines)


def test_a_failed_install_owes_the_proof(
    owe: Owe, fix: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(process_group.INSTALLS, "python:.", False)
    reason = (
        "the install or code generation of . failed in this check; a check after "
        "it passes proves it"
    )
    assert owe([_python_group()], [_cand(fix)]) == _expect(reason, TAX)


def test_a_failed_tests_gate_owes_the_proof(owe: Owe, fix: str) -> None:
    out = owe([_python_group()], [_cand(fix)], ["./tests"])
    reason = (
        "its tests gate ./tests failed in this check; a check in which it passes "
        "proves it"
    )
    assert out == _expect(reason, TAX)


def test_an_unsupported_runner_owes_the_proof(owe: Owe, fix: str) -> None:
    out = owe([_python_group(cmd=["make", "test"])], [_cand(fix)])
    reason = (
        "its tests gate ./tests starts no test runner that Hard Eng can run on the "
        "code before the fix"
    )
    assert out == _expect(reason, TAX)


def test_a_test_with_no_owner_gate_owes_the_proof(owe: Owe, fix: str) -> None:
    reason = "no tests gate of this check runs tests at its path in its language"
    assert owe([_python_group("sub")], [_cand(fix)]) == _expect(reason, TAX)


def test_a_swift_lock_fix_owes_the_proof(owe: Owe, fix: str) -> None:
    path = "Tests/AppTests/TaxTests.swift"
    files = frozenset({"Package.resolved"})
    cand = RegressionCandidate(path, "testTax", "testTax", files, fix)
    reason = (
        "its fix changes Podfile.lock or Package.resolved, and Hard Eng does not run "
        "a Swift test before such a fix"
    )
    assert owe(_one("swift", ["swift", "test"]), [cand]) == _expect(
        reason, f"{path}::testTax"
    )


def test_no_passing_head_result_owes_the_proof(owe: Owe, fix: str) -> None:
    assert owe([_python_group()], [_cand(fix)]) == _expect(NO_HEAD, TAX)
    path = "sub/tests/test_m.py"
    sub = RegressionCandidate(path, "test_v", "test_v", frozenset({"sub/m.py"}), fix)
    both = (
        "the reports of its tests gates sub/tests, ./tests hold no passing result "
        "for it from this check"
    )
    assert owe([_python_group(), _python_group("sub")], [_cand(fix), sub]) == [
        _expect(NO_HEAD, TAX)[0],
        _expect(both, f"{path}::test_v")[0],
        "Hard Eng: regression proofs: 0 proved, 0 failed, 2 owed.",
    ]


def test_a_fix_with_no_parent_owes_the_proof(owe: Owe, repository: Path) -> None:
    root = git(repository, "rev-list", "--max-parents=0", "HEAD")
    _write_py_report(repository, TEST, ["test_tax"])
    out = owe([_python_group()], [_cand(root)])
    assert out == _expect(f"its fix commit {root[:12]} has no parent commit", TAX)


def test_a_missing_fix_owes_the_proof(owe: Owe, repository: Path) -> None:
    _write_py_report(repository, TEST, ["test_tax"])
    missing = "1" * 40
    assert owe([_python_group()], [_cand(missing)]) == _expect(
        f"its fix commit {missing[:12]} has no parent commit", TAX
    )


def test_a_failed_lockfile_gate_owes_every_proof(owe: Owe, fix: str) -> None:
    lock = cast(Gate, {"name": "locked", "role": "lockfiles", "command": ["true"]})
    group = _python_group()
    groups = [cast(Group, {**group, "checks": [lock, *group["checks"]]})]
    out = owe(groups, [_cand(fix), _cand(fix, "test_rate")], ["./locked"])
    reason = (
        "a lockfile gate failed in this check; a check in which it passes proves it"
    )
    assert out == _expect(reason, TAX, RATE)


def test_the_count_line_counts_proved_failed_and_owed_once(
    owe: Owe, fix: str, repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _write_py_report(repository, TEST, ["test_tax", "test_rate"])

    def one_fails(
        _root: Path, _pre: str, items: list[regression_red.Target], _limit: float
    ) -> list[str]:
        return [
            f"`{item.path}::{item.name}` failed here"
            for item in items
            if item.name == "test_rate"
        ]

    monkeypatch.setattr(regression_red, "_run_group", one_fails)
    cands = [_cand(fix), _cand(fix), _cand(fix, "test_rate"), _cand(fix, "test_gone")]
    assert owe([_python_group()], cands, fails=True) == [
        _expect(NO_HEAD, f"{TEST}::test_gone")[0],
        "Hard Eng: regression proofs: 1 proved, 1 failed, 1 owed.",
    ]


def test_no_candidate_prints_no_count_line(owe: Owe) -> None:
    assert owe([_python_group()], []) == []


def test_owed_proofs_only_do_not_fail_the_check(
    repository: Path, fix: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    _configure(repository, _one("python", ["absent-python", "-m", "pytest"]))
    _stub_finish_check(monkeypatch)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    base = git(repository, "rev-parse", "HEAD")
    key = ("regression_targets", str(repository), base)
    gate_schedule.CI_LEAVES.set()
    try:
        with (
            project_files.keeping("references"),
            (repository / ".git/owed-lock").open("w+") as lock,
        ):
            project_files.KEPT["references"][key] = [_cand(fix)]
            failed = process_group.finish_check(
                lock,
                repository,
                base,
                (None, frozenset(), 0.0, True),
                (False, "Complete", [], [], []),
                (False, False, None, None, _bare()),
            )
    finally:
        gate_schedule.CI_LEAVES.clear()
    assert failed is False


def test_owed_lines_start_no_new_process(owe: Owe, fix: str, repository: Path) -> None:
    _configure(repository, _one("deno", ["deno", "test"]))
    cand = RegressionCandidate(
        "tests/tax_test.ts", "tax", "tax", frozenset({"calc.ts"}), fix
    )
    root = git(repository, "rev-list", "--max-parents=0", "HEAD")
    _write_py_report(repository, TEST, ["test_tax"])
    owed: list[list[str]] = []
    none: list[list[str]] = []
    gate_schedule.CI_LEAVES.set()
    try:
        owe(_bare(), [cand], watch=owed)
        owe(_bare(), [], watch=none)
    finally:
        gate_schedule.CI_LEAVES.clear()
    assert (owed, none) == ([], [])
    parent: list[list[str]] = []
    owe([_python_group()], [_cand(root)], watch=parent)
    assert parent == [["git", "rev-parse", "--verify", f"{root}^"]]


def test_a_gate_with_no_language_owes_the_proof(owe: Owe, fix: str) -> None:
    gate = cast(Gate, {"name": "tests", "role": "tests", "command": ["make", "test"]})
    groups = [cast(Group, {"path": ".", "checks": [gate]})]
    files = frozenset({"src/lib.rs"})
    cand = RegressionCandidate("src/lib.rs", "test_tax", "test_tax", files, fix)
    reason = "the group of its tests gate ./tests names no language"
    assert owe(groups, [cand]) == _expect(reason, "src/lib.rs::test_tax")


@pytest.mark.parametrize(
    "earlier,later",
    [
        (
            "test_plans.py::test_stage_handoff_only_follows_successful_gate[True-None-ready for ship]",
            "test_regression_owed.py::test_a_gate_with_no_language_owes_the_proof",
        ),
        (
            "test_single_gate_coverage.py::test_the_one_printed_command_of_a_failed_reader_runs_it_again_in_the_same_mode[whole-none-no-base-ci]",
            "test_proof_kept.py::test_a_second_equal_check_starts_nothing[local]",
        ),
    ],
    ids=["failed-install", "left-to-ci"],
)
def test_the_check_of_an_earlier_test_leaves_no_state_for_the_next(
    tmp_path: Path, earlier: str, later: str
) -> None:
    command = [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider"]
    names = [f"tests/{earlier}", f"tests/{later}"]
    run = [*command, f"--basetemp={tmp_path / 'run'}", *names]
    done = subprocess.run(
        run, cwd=SOURCE, capture_output=True, text=True, check=False, timeout=600
    )
    assert done.stdout.splitlines()[-1].startswith("2 passed"), done.stdout[-3000:]


def test_an_owed_case_is_named_by_its_full_plan_node(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import proof_owner

    rows = "\n".join(
        f"- [ ] Regression: {why}; `src/calc.py` → `{TEST}::test_total[{case}]`"
        for why, case in (("zero", "zero"), ("dup", "zero"), ("pos", "positive"))
    )
    cases = "[pytest.param(0, 0, id='zero'), pytest.param(5, 10, id='positive')]"
    test = (
        "import pytest\nfrom src.calc import total\n\n"
        f"@pytest.mark.parametrize('x,want', {cases})\n"
        "def test_total(x: int, want: int) -> None:\n    assert total(x) == want\n"
    )
    fixed = "def total(x: int) -> int:\n    return x * 2\n"
    base, _ = _setup_calc_fix(repository, test, fixed, rows)
    _write_py_report(repository, TEST, ["test_total[positive]"])
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    capsys.readouterr()
    with project_files.keeping("references"):
        assert order_problem(repository, base) is None
        found = proof_owner.check_regressions(
            repository, base, [_python_group()], [], None
        )
    assert (found, capsys.readouterr().out.splitlines()) == (
        [],
        [
            _expect(NO_HEAD, f"{TEST}::test_total[zero]")[0],
            "Hard Eng: regression proofs: 1 proved, 0 failed, 1 owed.",
        ],
    )
