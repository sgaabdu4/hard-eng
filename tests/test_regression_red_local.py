"""A local full check that leaves the tests gate to CI still runs the Regression row tests on the pre-fix tree."""

import dataclasses
import json
import os
import sys
from pathlib import Path
from typing import cast

import plan_order
import process_group
import project_files
import pytest
import regression_commands
import regression_red
import reports
from conftest import commit
from gate_config import Gate, Group
from test_plan_order import PLAN, write
from test_regression_red import (
    _fix_plan,
    _python_group,
    _setup_calc_fix,
    _stub_finish_check,
)

ROW = "- [ ] Regression: the total is doubled; `src/newmod.py` → `tests/test_calc.py::test_tax`"


def local_complete(
    root: Path,
    base: str,
    monkeypatch: pytest.MonkeyPatch,
    packages: list[Group] | None = None,
) -> bool:
    """The end of a local `check --plan-stage Complete` that leaves the tests gate to CI."""
    _stub_finish_check(monkeypatch)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    monkeypatch.setattr(
        sys, "argv", ["hard-eng.py", "check", "--plan-stage", "Complete"]
    )
    groups: list[Group] = reports.quick_groups(
        root, packages or [_python_group()], False, frozenset(), False, True
    )
    with (
        project_files.keeping("references"),
        (root / ".git/hard-eng-local-lock").open("w+") as lock,
    ):
        plan_order.order_problem(root, base)
        return process_group.finish_check(
            lock,
            root,
            base,
            (None, frozenset(), 0.0, True),
            (False, "Complete", [], [], []),
            (False, False, None, None, groups),
        )


def test_a_regression_test_that_cannot_load_on_the_pre_fix_tree_fails_the_local_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch, capfd: pytest.CaptureFixture[str]
) -> None:
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [_python_group()], "shared": []}),
    )
    base = commit(repository, "base")
    write(repository, PLAN, _fix_plan(ROW))
    commit(repository, "plan")
    write(
        repository,
        "tests/test_calc.py",
        "from src.newmod import total\n\ndef test_tax() -> None:\n    assert total(1) == 2\n",
    )
    commit(repository, "regression test")
    write(repository, "src/newmod.py", "def total(x: int) -> int:\n    return x * 2\n")
    commit(repository, "fix")
    assert local_complete(repository, base, monkeypatch)
    assert "did not run and fail on the pre-fix tree" in capfd.readouterr().out


def spy_on_replays(monkeypatch: pytest.MonkeyPatch) -> list[regression_red.Target]:
    replayed: list[regression_red.Target] = []
    real = regression_red._run_group

    def spy(
        root: Path, pre_fix: str, items: list[regression_red.Target], timeout: float
    ) -> list[str]:
        replayed.extend(items)
        return real(root, pre_fix, items, timeout)

    monkeypatch.setattr(regression_red, "_run_group", spy)
    return replayed


def test_a_regression_test_that_fails_by_assertion_on_the_pre_fix_tree_passes_the_local_check(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    marker = tmp_path / "other-test-ran"
    base, _pre_fix = _setup_calc_fix(
        repository,
        "from pathlib import Path\nfrom src.calc import total\n\n"
        "def test_tax() -> None:\n    assert total(1) == 2\n\n"
        f"def test_other() -> None:\n    Path({str(marker)!r}).write_text('x')\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    replayed = spy_on_replays(monkeypatch)
    assert not local_complete(repository, base, monkeypatch)
    assert [item.node for item in replayed] == ["test_tax"]
    assert not marker.exists()


def test_a_regression_test_in_a_class_is_replayed_with_its_class(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _pre_fix = _setup_calc_fix(
        repository,
        "from src.calc import total\n\nclass TestTax:\n"
        "    def test_tax(self) -> None:\n        assert total(1) == 2\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    replayed = spy_on_replays(monkeypatch)
    assert not local_complete(repository, base, monkeypatch)
    assert [item.node for item in replayed] == ["TestTax::test_tax"]


def test_a_test_that_two_tests_gates_could_own_is_left_to_ci(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _pre_fix = _setup_calc_fix(
        repository,
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(1) == 2\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    group = _python_group()
    report = {"type": "python-tests", "tests": "coverage/integration.xml"}
    other = {**group["checks"][0], "name": "integration", "report": report}
    group["checks"].append(cast(Gate, other))
    replayed = spy_on_replays(monkeypatch)
    assert not local_complete(repository, base, monkeypatch, [group])
    assert replayed == []


def test_the_node_of_a_plan_row_is_read_from_the_test_file(tmp_path: Path) -> None:
    write(
        tmp_path,
        "tests/test_tax.py",
        "import unittest\n\nclass CalcCase(unittest.TestCase):\n    def test_add(self) -> None: ...\n\n"
        "class TestTax:\n    def test_total(self) -> None: ...\n\n"
        "class TaxAssertions:\n    def test_helper(self) -> None: ...\n\n"
        "def test_helper() -> None: ...\n",
    )
    group = _python_group()

    def node(name: str) -> str | None:
        return regression_commands.plan_node(tmp_path, group, "tests/test_tax.py", name)

    assert node("test_total") == "TestTax::test_total"
    assert node("test_total[cash]") == "TestTax::test_total[cash]"
    assert node("test_helper") == "test_helper"
    assert node("test_add") == "CalcCase::test_add"
    write(
        tmp_path,
        "tests/test_bill.py",
        "import unittest\n\nclass BillCase(unittest.TestCase):\n    def test_sum(self) -> None: ...\n\n"
        "class BillChecks(BillCase): ...\n",
    )
    assert (
        regression_commands.plan_node(tmp_path, group, "tests/test_bill.py", "test_sum")
        is None
    )
    write(
        tmp_path,
        "tests/test_checks.py",
        "import unittest\n\nclass BillCase(unittest.TestCase): ...\n\n"
        "class BillChecks(BillCase):\n    def test_total(self) -> None: ...\n",
    )
    assert (
        regression_commands.plan_node(
            tmp_path, group, "tests/test_checks.py", "test_total"
        )
        is None
    )


def prove_a_row_once(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[str, list[regression_red.Target], regression_red.Target]:
    base, _pre_fix = _setup_calc_fix(
        repository,
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(1) == 2\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    replayed = spy_on_replays(monkeypatch)
    assert not local_complete(repository, base, monkeypatch)
    assert [item.node for item in replayed] == ["test_tax"]
    item = replayed[0]
    replayed.clear()
    return base, replayed, item


def test_a_second_local_check_replays_no_row_that_the_first_one_proved(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, replayed, _item = prove_a_row_once(repository, monkeypatch)
    assert not local_complete(repository, base, monkeypatch)
    assert replayed == []


def test_a_changed_test_file_or_test_input_is_replayed_again(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, replayed, _item = prove_a_row_once(repository, monkeypatch)
    write(repository, "tests/conftest.py", "VALUE = 1\n")
    commit(repository, "a test input changes")
    assert not local_complete(repository, base, monkeypatch)
    assert [item.node for item in replayed] == ["test_tax"]
    replayed.clear()
    write(
        repository,
        "tests/test_calc.py",
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(2) == 4\n",
    )
    commit(repository, "the test changes")
    assert not local_complete(repository, base, monkeypatch)
    assert [item.node for item in replayed] == ["test_tax"]


def test_a_row_that_failed_the_red_check_is_replayed_every_time(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _pre_fix = _setup_calc_fix(
        repository,
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(0) == 0\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    replayed = spy_on_replays(monkeypatch)
    assert local_complete(repository, base, monkeypatch)
    assert local_complete(repository, base, monkeypatch)
    assert [item.node for item in replayed] == ["test_tax", "test_tax"]


def key_of(repository: Path, item: regression_red.Target) -> str:
    return regression_red._red_key(
        repository, item, regression_red._red_state(repository)
    )


def test_a_proof_is_named_by_the_node_and_the_mode_of_each_test_input(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _base, _replayed, item = prove_a_row_once(repository, monkeypatch)
    key = key_of(repository, item)
    assert key
    other = dataclasses.replace(item, node="test_tax[zero]")
    assert key_of(repository, other) != key
    (repository / item.path).chmod(0o755)
    assert key_of(repository, item) != key


def test_a_file_that_is_not_yet_in_git_changes_the_proof(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _base, _replayed, item = prove_a_row_once(repository, monkeypatch)
    key = key_of(repository, item)
    (repository / "pytest.ini").write_text("[pytest]\naddopts = --strict-markers\n")
    assert key_of(repository, item) != key


def test_a_new_file_that_vanishes_while_the_proof_is_named_gives_no_proof(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _base, _replayed, item = prove_a_row_once(repository, monkeypatch)
    (repository / "gone.txt").write_text("x")
    real = os.lstat

    def lstat(path: str | Path) -> os.stat_result:
        if Path(path).name == "gone.txt":
            raise FileNotFoundError(path)
        return real(path)

    monkeypatch.setattr(os, "lstat", lstat)
    assert key_of(repository, item) == ""


def test_a_check_that_leaves_no_gate_to_ci_never_trusts_the_record(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, replayed, item = prove_a_row_once(repository, monkeypatch)

    def only_item(*_args: object, **_kw: object) -> list[regression_red.Target]:
        return [item]

    monkeypatch.setattr(regression_red, "_targets", only_item)
    groups = [_python_group()]
    regression_red.regression_red_problems(repository, base, groups)
    regression_red.regression_red_problems(repository, base, groups)
    assert [item.node for item in replayed] == ["test_tax", "test_tax"]


def test_a_proof_holds_only_for_the_head_and_the_changes_it_was_made_at(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _base, _replayed, item = prove_a_row_once(repository, monkeypatch)
    key = key_of(repository, item)
    assert key_of(repository, item) == key
    write(repository, "docs/note.txt", "x")
    commit(repository, "a file that no test names changes")
    committed = key_of(repository, item)
    assert committed != key
    (repository / "docs/note.txt").write_text("y")
    assert key_of(repository, item) != committed


def test_the_checkout_is_read_once_for_all_the_rows_of_a_check(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _replayed, item = prove_a_row_once(repository, monkeypatch)
    rows = [item, dataclasses.replace(item, node="test_other")]
    group = _python_group()

    def both_rows(*_args: object, **_kw: object) -> list[regression_red.Target]:
        return rows

    def nothing_fails(*_args: object, **_kw: object) -> list[str]:
        return []

    reads: list[tuple[str, ...]] = []
    real = regression_red._git

    def counting(root: Path, *args: str) -> object:
        reads.append(args)
        return real(root, *args)

    monkeypatch.setattr(regression_red, "_targets", both_rows)
    monkeypatch.setattr(regression_red, "_run_group", nothing_fails)
    monkeypatch.setattr(regression_red, "_git", counting)
    left = [(group, group["checks"][0])]
    regression_red.regression_red_problems(repository, base, [group], left=left)
    assert [args for args in reads if "--binary" in args] == [
        ("diff", "--binary", "HEAD")
    ]


def test_a_check_with_no_python_row_reads_nothing_for_the_record(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, _replayed, item = prove_a_row_once(repository, monkeypatch)
    bun = dataclasses.replace(
        item, group=cast(Group, {**item.group, "language": "javascript"})
    )
    group = _python_group()

    def only_bun(*_args: object, **_kw: object) -> list[regression_red.Target]:
        return [bun]

    def nothing_fails(*_args: object, **_kw: object) -> list[str]:
        return []

    reads: list[tuple[str, ...]] = []
    real = regression_red._git

    def counting(root: Path, *args: str) -> object:
        reads.append(args)
        return real(root, *args)

    monkeypatch.setattr(regression_red, "_targets", only_bun)
    monkeypatch.setattr(regression_red, "_run_group", nothing_fails)
    monkeypatch.setattr(regression_red, "_git", counting)
    left = [(group, group["checks"][0])]
    regression_red.regression_red_problems(repository, base, [group], left=left)
    assert reads == []
