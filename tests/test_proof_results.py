"""A row is refused only when the runner's own report proves that it is wrong; each other result is owed with its true reason (#1634)."""

import sys
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple
from unittest.mock import Mock

import pytest
import regression_red
import test_proof_kept
import test_proof_quick
from conftest import commit, git
from gate_config import Group, listed_names
from test_plan_order import PLAN, write
from test_proof_kept import PY_FIXED, PY_RED, Check
from test_proof_quick import NEW_NAME, TAX, WITH_NET, Quick, _base, _fixed, _ran
from test_regression_owed import FAILED, PROVED, _ci_check, _configure, _expect, _one
from test_regression_red import _fix_plan, _python_group

import proof_owner

__all__ = ["quick", "real_check", "starts"]
real_check = test_proof_kept.real_check
quick = test_proof_quick.quick
starts = test_proof_quick.starts
NO_ONE_TEST = {
    "vitest": ("javascript", ["bunx", "vitest", "run"]),
    "jest": ("javascript", ["bunx", "jest"]),
    "node": ("javascript", ["node", "--test"]),
    "unittest": ("python", ["python", "-m", "unittest"]),
}
JS_ROW = "tests/calc.test.ts::tax"
NO_RUNNER = (
    "its tests gate ./tests starts no test runner that Hard Eng can run on the code "
    "before the fix"
)
SKIP = (
    "the runner reports this test as skipped; only a check in which it runs can "
    "prove it"
)
SKIPS = f"its tests gate ./tests at the head: {SKIP}"
ERROR = "the runner reports an error for this test or its file"
CALC = "from src.calc import total\n\n\n"
SKIPPED = f"import pytest\n\n{CALC}@pytest.mark.skipif(True, reason='CI has it')\n"
BODY = "def test_tax() -> None:\n    assert total(2) == 4\n"
FIXTURE = (
    f"import pytest\n\n{CALC}@pytest.fixture\ndef service() -> int:\n"
    "    raise RuntimeError('no service')\n\n\n"
    "def test_tax(service: int) -> None:\n    assert total(2) == 4\n"
)
SET_UP_BEFORE = (
    f"import pytest\n\n{CALC}@pytest.fixture\ndef four() -> int:\n"
    "    assert total(2) == 4\n    return 4\n\n\n"
    "def test_tax(four: int) -> None:\n    assert four == 4\n"
)


def _no_runner(repo: Path, runner: str) -> tuple[str, list[Group]]:
    """A project whose tests gate has no form that runs one test, with a fixed row."""
    language, command = NO_ONE_TEST[runner]
    if language == "python":
        _fixed(repo)
        row = TAX
    else:
        _base(repo)
        text = "- [ ] Regression: total skips tax; `src/calc.py` → "
        write(repo, PLAN, _fix_plan(f"{text}`{JS_ROW}`"))
        commit(repo, "plan 2")
        write(repo, "tests/calc.test.ts", 'test("tax", () => {});\n')
        commit(repo, "test")
        write(repo, "src/calc.py", PY_FIXED)
        commit(repo, "fix")
        row = JS_ROW
    groups = _one(language, command)
    _configure(repo, groups)
    return row, groups


@pytest.mark.parametrize("stage", [None, "Ready"])
@pytest.mark.parametrize("runner", sorted(NO_ONE_TEST))
def test_a_gate_that_cannot_run_one_test_owes_the_row(
    repository: Path, quick: Quick, starts: list[str], runner: str, stage: str | None
) -> None:
    row, _ = _no_runner(repository, runner)
    assert quick(stage) == (False, _expect(NO_RUNNER, row))
    assert "test" not in _ran(starts)


@pytest.mark.parametrize("runner", sorted(NO_ONE_TEST))
def test_a_check_that_leaves_its_suites_to_ci_refuses_the_row_with_its_true_cause(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    runner: str,
) -> None:
    row, groups = _no_runner(repository, runner)
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    tool = "pytest" if row == TAX else "bun test"
    assert (code, out[:2]) == (1, [_no_form(row, f"`{tool}`"), FAILED])


def _no_form(row: str, tool: str) -> str:
    return (
        f"FAIL `{row}` has no run of its own, as its tests gate ./tests has no form that "
        f"runs this one test, so it cannot prove the fix; make that gate run this file "
        f"with {tool}."
    )


CLASSES = "    def test_tax(self) -> None:\n        assert total(2) == 4\n"
SWIFT = "class TaxTests: XCTestCase {\n  func testTax() {}\n}\n"
SWIFT_ROW = "Tests/TaxTests/TaxTests.swift::testTax"
BUN_TEST = (
    'import { expect, test } from "bun:test";\n'
    'import { total } from "../src/calc";\n'
    'test("tax", () => { expect(total(2)).toBe(4); });\n'
)
STAYS = (
    "import threading\nimport time\n\n\ndef pytest_unconfigure() -> None:\n"
    "    {}threading.Thread(target=time.sleep, args=(9,)).start()\n"
)
OLD_CODE = "from src.calc import total\n\n    if total(2) != 4:\n        "
WAITS = PY_RED.replace("    assert", "    __import__('time').sleep(9)\n    assert")
AT_HEAD = "its tests gate ./tests gave no result at the head"
UNNAMED = "its tests gate ./tests at the head: its result does not name this test"
LATE = "but its run did not stop within the time limit, so it cannot prove the fix"
STOP = "make the run of this one test stop by itself first"


class Cause(NamedTuple):
    """An input for which the run at the head, or before the fix, gives no verdict; a refusal has no owed reason."""

    test: str
    line: str
    owed: bool = False
    row: str = TAX
    command: list[str] | None = None
    conftest: str = ""


def _many_classes(*classes: str) -> str:
    """Hard Eng cannot know which of the classes pytest runs, so the step names none."""
    names = ", ".join(f"`{name}::test_tax`" for name in classes)
    return (
        f"`{TAX}` is defined by more than one class ({names}), so it cannot prove the "
        "fix; write the class in the row: `tests/test_calc.py::<Class>::test_tax`"
    )


CAUSES = {
    "two classes": Cause(
        f"{CALC}class TestNet:\n{CLASSES}\n\nclass TestGross:\n{CLASSES}",
        _many_classes("TestGross", "TestNet"),
    ),
    "a base class whose method a test class overrides": Cause(
        f"{CALC}class Base:\n{CLASSES}\n\nclass TestNet(Base):\n{CLASSES}",
        _many_classes("Base", "TestNet"),
    ),
    "a helper class beside a test class": Cause(
        f"{CALC}class AHelper:\n{CLASSES}\n\nclass TestNet:\n{CLASSES}",
        _many_classes("AHelper", "TestNet"),
    ),
    "a method that two classes inherit": Cause(
        f"{CALC}class Base:\n{CLASSES}\n\nclass TestA(Base): ...\n\n\nclass TestB(Base): ...\n",
        UNNAMED,
        owed=True,
    ),
    "bun runs in another folder": Cause(
        BUN_TEST,
        _no_form(JS_ROW, "`bun test`")[5:-1],
        row=JS_ROW,
        command=["sh", "-c", "cd src && bun test"],
    ),
    "swift runs no test": Cause(
        SWIFT,
        _no_form(SWIFT_ROW, "`swift test` or `xcodebuild test`")[5:-1],
        row=SWIFT_ROW,
        command=["swift", "build"],
    ),
    "a run that does not stop": Cause(
        PY_RED,
        f"`{TAX}` wrote its report at the head, {LATE}; {STOP}",
        conftest=STAYS.format(""),
    ),
    "a run before the fix that does not stop": Cause(
        PY_RED,
        f"`{TAX}` wrote its report on the pre-fix tree at `<sha>`, {LATE}; {STOP}",
        conftest=STAYS.format(OLD_CODE),
    ),
    "no disk space": Cause(
        PY_RED,
        f"`{TAX}` has no run at the head ([Errno 28] No space left on device), so it "
        "cannot prove the fix; repair that error and run this check again",
    ),
    "the time limit": Cause(
        WAITS, f"{AT_HEAD} (timeout, no exit code): no output", owed=True
    ),
    "no report": Cause(
        PY_RED.replace("    assert", "    __import__('os')._exit(3)\n    assert"),
        f"{AT_HEAD} (exit 3): no output",
        owed=True,
    ),
    "no such program": Cause(
        PY_RED,
        f"{AT_HEAD} (no exit code): [Errno 2] No such file or directory: 'absent'",
        owed=True,
        command=["absent", "-m", "pytest"],
    ),
    "no test collected": Cause(
        PY_RED,
        UNNAMED,
        owed=True,
        conftest="def pytest_collection_modifyitems(items) -> None:\n    items.clear()\n",
    ),
    "a file that does not load": Cause(NEW_NAME, UNNAMED, owed=True),
    "xcode on another system": Cause(
        SWIFT,
        "its tests gate ./tests needs Xcode on macOS",
        owed=True,
        row=SWIFT_ROW,
        command=["xcodebuild", "test", "-scheme", "App"],
    ),
}
CODE = {
    ".py": ("src/calc.py", "python", "def total(x: int) -> int:\n    return x\n"),
    ".ts": ("src/calc.ts", "javascript", "export const total = (x) => x;\n"),
    ".swift": ("Sources/Tax.swift", "swift", "let rate = 1\n"),
}


@pytest.mark.parametrize("name", CAUSES)
def test_each_cause_with_no_verdict_has_the_class_of_the_base_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    """Each class is the one that the same input gave on the base; the words name the cause."""
    cause = CAUSES[name]
    path = cause.row.partition("::")[0]
    source, language, old = CODE[Path(path).suffix]
    groups = _one(language, cause.command) if cause.command else [_python_group()]
    if name == "no disk space":
        full = Mock(side_effect=OSError(28, "No space left on device"))
        monkeypatch.setattr(proof_owner.tempfile, "TemporaryDirectory", full)
    monkeypatch.setattr(sys, "platform", "linux")
    for module in (proof_owner, regression_red):
        monkeypatch.setattr(module, "gate_budget", Mock(return_value=3.0))
    _configure(repository, groups)
    write(repository, ".gitignore", "__pycache__/\n")
    write(repository, ".hooks/hard-eng.py", "")
    write(repository, "conftest.py", cause.conftest)
    write(repository, source, old)
    commit(repository, "base")
    git(repository, "branch", "-f", "main")
    git(repository, "checkout", "-qb", "task")
    row = f"- [ ] Regression: total skips tax; `{source}` → `{cause.row}`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan")
    write(repository, path, cause.test)
    before = commit(repository, "test")
    write(
        repository, source, old.replace("x\n", "x * 2\n").replace("x;", "x * 2;") + "\n"
    )
    commit(repository, "fix")
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    if cause.owed:
        assert (code, out[:2]) == (0, _expect(cause.line, cause.row))
    else:
        line = f"FAIL {cause.line}.".replace("<sha>", before[:12])
        assert (code, out[:2]) == (1, [line, FAILED])


@pytest.mark.parametrize("stage", [None, "Ready"])
def test_a_test_that_is_skipped_at_the_head_is_owed_and_not_run_again(
    repository: Path, quick: Quick, starts: list[str], stage: str | None
) -> None:
    _fixed(repository, SKIPPED + BODY)
    assert quick(stage) == (False, _expect(SKIPS, TAX))
    assert _ran(starts) == ["search", "test"]
    write(repository, "src/other.py", "OTHER = 1\n")
    for _ in range(2):
        assert quick(stage) == (False, _expect(SKIPS, TAX))
        assert _ran(starts) == []
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "the test runs here")
    assert quick(stage) == (False, [PROVED])


@pytest.mark.parametrize("mark", ["skip", "skipif(True, reason='CI has it')"])
def test_a_skip_at_the_head_is_refused_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mark: str,
) -> None:
    _fixed(repository, f"import pytest\n\n{CALC}@pytest.mark.{mark}\n{BODY}")
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    line = (
        f"FAIL `{TAX}` is skipped at the head, so it cannot prove the fix; remove the "
        "skip, or run this check where the test runs."
    )
    assert (code, out[:2]) == (1, [line, FAILED])


def test_a_test_that_is_skipped_before_the_fix_is_owed_and_not_run_again(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    skip = "@pytest.mark.skipif(total(2) != 4, reason='old code')\n"
    _fixed(repository, f"import pytest\n\n{CALC}{skip}{BODY}")
    reason = f"its tests gate ./tests on the pre-fix tree: {SKIP}"
    listed_names(repository)
    assert quick() == (False, _expect(reason, TAX))
    assert _ran(starts) == ["search", "test", "tree", "test"]
    assert quick() == (False, _expect(reason, TAX))
    assert _ran(starts) == []


def _dies(repo: Path) -> str:
    """The run of the test on the code before the fix writes no report."""
    test = f"import os\n\n{CALC}if total(2) != 4:\n    os._exit(9)\n\n\n{BODY}"
    _fixed(repo, test)
    return "gave no result on the pre-fix tree (exit 9): no output"


def _set_up_error(repo: Path) -> str:
    _fixed(repo, FIXTURE)
    return f"at the head: {ERROR}"


def _load_error(repo: Path) -> str:
    _fixed(repo, NEW_NAME)
    return f"at the head: {ERROR}"


NO_RESULT: dict[str, Callable[[Path], str]] = {
    "no report before the fix": _dies,
    "set-up error at the head": _set_up_error,
    "load error at the head": _load_error,
}


@pytest.mark.parametrize("cause", sorted(NO_RESULT))
@pytest.mark.parametrize("stage", [None, "Ready"])
def test_a_run_with_no_result_is_owed_until_a_file_changes(
    repository: Path, quick: Quick, starts: list[str], cause: str, stage: str | None
) -> None:
    owed = _expect(f"its tests gate ./tests {NO_RESULT[cause](repository)}", TAX)
    listed_names(repository)
    assert quick(stage) == (False, owed)
    assert "test" in _ran(starts)
    assert quick(stage) == (False, owed)
    assert _ran(starts) == []
    write(repository, "src/other.py", "OTHER = 1\n")
    listed_names(repository)
    assert quick(stage) == (False, owed)
    assert "test" in _ran(starts)


def test_an_open_fix_that_did_not_load_is_judged_at_its_next_edit(
    repository: Path, quick: Quick
) -> None:
    _base(repository)
    write(repository, "tests/test_calc.py", PY_RED)
    commit(repository, "test")
    write(repository, "src/calc.py", "def total(\n")
    listed_names(repository)
    owed = _expect(f"its tests gate ./tests at the head: {ERROR}", TAX)
    assert quick("Ready") == (False, owed)
    write(repository, "src/calc.py", PY_FIXED)
    assert quick("Ready") == (False, [PROVED])


def test_a_set_up_error_at_the_head_is_refused_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _fixed(repository, FIXTURE)
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    line = (
        f"FAIL `{TAX}` ends with an error at the head, so it cannot prove the fix; make "
        "it pass at the head first."
    )
    assert (code, out[:2]) == (1, [line, FAILED])


REFUSED = {
    "load error": (NEW_NAME, WITH_NET),
    "set-up error": (SET_UP_BEFORE, PY_FIXED),
}


@pytest.mark.parametrize("cause", sorted(REFUSED))
def test_an_error_before_the_fix_still_blocks(
    repository: Path, quick: Quick, cause: str
) -> None:
    before = _fixed(repository, *REFUSED[cause])
    line = f"FAIL `{TAX}` did not run and fail on the pre-fix tree at `{before[:12]}`"
    failed, lines = quick("Ready")
    assert (failed, lines[1:]) == (True, [FAILED])
    assert lines[0].startswith(line)


def test_a_test_that_can_be_skipped_but_fails_at_the_head_still_blocks(
    repository: Path, quick: Quick
) -> None:
    test = SKIPPED.replace("True", "False") + BODY
    _fixed(repository, test, "def total(x: int) -> int:\n    return x * 3\n")
    line = (
        f"FAIL `{TAX}` fails at the head, so it cannot prove the fix; make it pass at "
        "the head first."
    )
    assert quick() == (True, [line, FAILED])


def test_a_test_that_passes_the_time_limit_is_owed(
    repository: Path, quick: Quick, monkeypatch: pytest.MonkeyPatch
) -> None:
    wait = "    import threading\n\n    threading.Event().wait(60)\n    assert"
    _fixed(repository, PY_RED.replace("    assert", wait))
    monkeypatch.setattr(proof_owner, "gate_budget", Mock(return_value=2.0))
    reason = (
        "its tests gate ./tests gave no result at the head (timeout, no exit code): "
        "no output"
    )
    assert quick() == (False, _expect(reason, TAX))


def test_a_tree_that_cannot_be_prepared_is_owed(
    repository: Path, quick: Quick, monkeypatch: pytest.MonkeyPatch
) -> None:
    _fixed(repository)
    monkeypatch.setattr(
        regression_red, "prepare_deps", Mock(return_value="no space left")
    )
    reason = "its tests gate ./tests could not start on the pre-fix tree: no space left"
    assert quick() == (False, _expect(reason, TAX))


def test_a_name_that_two_classes_define_is_owed(
    repository: Path, quick: Quick, starts: list[str]
) -> None:
    method = "    def test_tax(self) -> None:\n        assert total(2) == 4\n"
    _fixed(repository, f"{CALC}class TestOne:\n{method}\n\nclass TestTwo:\n{method}")
    reason = (
        "its tests gate ./tests gave no result at the head (no run): Hard Eng cannot "
        "build a run of this one test"
    )
    assert quick() == (False, _expect(reason, TAX))
    assert "test" not in _ran(starts)


MARKS = {
    "ran and failed": f"@pytest.mark.xfail\n{BODY.replace('== 4', '== 5')}",
    "kept from running": f"@pytest.mark.xfail(run=False)\n{BODY}",
}
EXPECTED = (
    "is marked as an expected failure at the head, so it cannot prove the fix; remove "
    "the mark and make it pass at the head first"
)


@pytest.mark.parametrize("mark", sorted(MARKS))
def test_an_expected_failure_at_the_head_blocks(
    repository: Path, quick: Quick, mark: str
) -> None:
    _fixed(repository, f"import pytest\n\n{CALC}{MARKS[mark]}")
    assert quick() == (True, [f"FAIL `{TAX}` {EXPECTED}.", FAILED])
    assert quick("Ready") == (False, _expect(f"the test {EXPECTED}", TAX))


@pytest.mark.parametrize("mark", sorted(MARKS))
def test_an_expected_failure_at_the_head_is_refused_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    mark: str,
) -> None:
    _fixed(repository, f"import pytest\n\n{CALC}{MARKS[mark]}")
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    assert (code, out[:2]) == (1, [f"FAIL `{TAX}` {EXPECTED}.", FAILED])


HEAD_LINE, _, REST = BODY.partition("\n")
OLD_XFAIL = "    if total(2) != 4:\n        pytest.xfail('old code')\n"
BEFORE_MARKS = {
    "a mark": f"@pytest.mark.xfail(reason='total skips tax')\n{BODY}",
    "a call": f"{HEAD_LINE}\n{OLD_XFAIL}{REST}",
}
MARKED_WHY = (
    "the runner reports an expected failure of this test, not a failure; remove the "
    "expected-failure mark or call, so that the test fails before the fix"
)
MARKED = f"on the pre-fix tree: {MARKED_WHY}"


@pytest.mark.parametrize("form", sorted(BEFORE_MARKS))
def test_an_expected_failure_before_the_fix_is_refused_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    form: str,
) -> None:
    before = _fixed(repository, f"import pytest\n\n{CALC}{BEFORE_MARKS[form]}")
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    line = (
        f"FAIL `{TAX}` did not run and fail on the pre-fix tree at `{before[:12]}` "
        f"(exit 0): {MARKED_WHY}"
    )
    assert (code, out[:2]) == (1, [line, FAILED])


@pytest.mark.parametrize("form", sorted(BEFORE_MARKS))
def test_an_expected_failure_before_the_fix_is_owed(
    repository: Path, quick: Quick, form: str
) -> None:
    _fixed(repository, f"import pytest\n\n{CALC}{BEFORE_MARKS[form]}")
    assert quick() == (False, _expect(f"its tests gate ./tests {MARKED}", TAX))


EXITS = "def pytest_sessionfinish(session):\n    session.exitstatus = {}\n"
CLASHES = {
    "passed": (BODY, 1, "make the run of this one test end with exit code 0 first"),
    "failed": (BODY.replace("== 4", "== 5"), 0, "make it pass at the head first"),
}


def _clash(repo: Path, said: str) -> tuple[str, str]:
    """A run whose exit code does not agree with its report; the owed reason and the refusal."""
    body, code, step = CLASHES[said]
    write(repo, "conftest.py", EXITS.format(code))
    _fixed(repo, CALC + body)
    ends = f"but its run ended with exit code {code}"
    owed = f"at the head: the report says that this test {said}, {ends}"
    line = (
        f"FAIL `{TAX}` {said} at the head by its report, {ends}, so it cannot prove "
        f"the fix; {step}."
    )
    return f"its tests gate ./tests {owed}", line


@pytest.mark.parametrize("stage", [None, "Ready"])
@pytest.mark.parametrize("said", sorted(CLASHES))
def test_a_report_that_its_exit_code_contradicts_is_owed_and_not_run_again(
    repository: Path, quick: Quick, starts: list[str], said: str, stage: str | None
) -> None:
    owed = _expect(_clash(repository, said)[0], TAX)
    listed_names(repository)
    assert quick(stage) == (False, owed)
    assert _ran(starts) == ["search", "test"]
    assert quick(stage) == (False, owed)
    assert _ran(starts) == []


@pytest.mark.parametrize("said", sorted(CLASHES))
def test_a_report_that_its_exit_code_contradicts_is_refused_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    said: str,
) -> None:
    line = _clash(repository, said)[1]
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    assert (code, out[:2]) == (1, [line, FAILED])


def test_a_pass_whose_run_fails_before_the_fix_still_blocks(
    repository: Path, quick: Quick
) -> None:
    head, end = EXITS.format(1).split("\n", 1)
    old = "    from src.calc import total\n\n    if total(2) != 4:\n"
    write(repository, "conftest.py", f"{head}\n{old}    {end}")
    before = _fixed(repository, f"{CALC}{BODY.replace(' == 4', '')}")
    line = f"FAIL `{TAX}` did not run and fail on the pre-fix tree at `{before[:12]}` (exit 1): "
    failed, lines = quick("Ready")
    assert (failed, lines[1:]) == (True, [FAILED])
    assert lines[0].startswith(line)


def test_an_after_all_of_bun_that_throws_refuses_the_test_that_passed(
    real_check: Callable[..., Check],
) -> None:
    body = (
        'import { afterAll, expect, test } from "bun:test";\n'
        'import { total } from "../src/calc";\n'
        'afterAll(() => { throw new Error("late"); });\n'
        'test("tax", () => { expect(total(2)).toBe(4); });\n'
    )
    line = (
        f"FAIL `{JS_ROW}` passed at the head by its report, but its run ended with exit "
        "code 1, so it cannot prove the fix; make the run of this one test end with "
        "exit code 0 first."
    )
    assert real_check("ci", body)() == (True, [line, FAILED])


def test_a_skip_before_the_fix_is_refused_by_its_name_where_ci_owns_the_suites(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    skip = "@pytest.mark.skipif(total(2) != 4, reason='old code')\n"
    before = _fixed(repository, f"import pytest\n\n{CALC}{skip}{BODY}")
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    line = (
        f"FAIL `{TAX}` did not run and fail on the pre-fix tree at `{before[:12]}` "
        "(exit 0): the runner reports this test as skipped"
    )
    assert (code, out[:2]) == (1, [line, FAILED])
