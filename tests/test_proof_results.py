"""A row is refused only when the runner's own report proves that it is wrong; each other result is owed with its true reason (#1634)."""

from collections.abc import Callable
from pathlib import Path
from unittest.mock import Mock

import pytest
import regression_red
import test_proof_quick
from conftest import commit
from gate_config import Group, listed_names
from test_plan_order import PLAN, write
from test_proof_kept import PY_FIXED, PY_RED
from test_proof_quick import NEW_NAME, TAX, WITH_NET, Quick, _base, _fixed, _ran
from test_regression_owed import FAILED, PROVED, _ci_check, _configure, _expect, _one
from test_regression_red import _fix_plan, _python_group

import proof_owner

__all__ = ["quick", "starts"]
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
SKIP = "the runner skipped this test; a check in which it runs proves it"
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
def test_a_check_that_leaves_its_suites_to_ci_owes_the_row_too(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    runner: str,
) -> None:
    row, groups = _no_runner(repository, runner)
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    assert (code, out[:2]) == (0, _expect(NO_RUNNER, row))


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


def test_a_skip_in_a_check_that_leaves_its_suites_to_ci_is_owed(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _fixed(repository, SKIPPED + BODY)
    groups = [_python_group()]
    code, out = _ci_check(repository, "main", groups, monkeypatch, capsys)
    assert (code, out[:2]) == (0, _expect(SKIPS, TAX))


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
    assert (code, out[1]) == (1, FAILED)
    assert out[0].startswith(f"FAIL `{TAX}` ")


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
