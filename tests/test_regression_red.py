"""Pre-fix red verification for Regression rows across Python, Bun, Dart/Flutter, and Swift (#1106)."""

import shutil
import sys
from pathlib import Path
from typing import cast

import process_group
import pytest
import suite_filters
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import PLAN, ROW, plan, write


def _fix_plan(row: str) -> str:
    text = plan().replace(
        "Same cause: N/A — fixture command, not a fix.",
        "Same cause: total skipped tax; no other place computes it.",
    )
    return text.replace(ROW, f"{ROW}\n{row}")


def _python_group(root: Path, command: list[str] | None = None) -> list[Group]:
    del root
    cmd = command or [sys.executable, "-m", "pytest"]
    return [
        cast(
            Group,
            {
                "name": "app",
                "path": ".",
                "language": "python",
                "sources": ["src"],
                "checks": [
                    cast(Gate, {"name": "tests", "role": "tests", "command": cmd})
                ],
            },
        )
    ]


def _worktrees(repo: Path) -> list[str]:
    return [
        line
        for line in git(repo, "worktree", "list", "--porcelain").splitlines()
        if line.startswith("worktree ")
    ]


def test_a_regression_test_that_passes_on_the_pre_fix_tree_fails(
    repository: Path,
) -> None:
    from regression_red import regression_red_problems

    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    base = commit(repository, "base buggy code")
    row = "- [ ] Regression: total skips tax; `src/calc.py` → `tests/test_calc.py::test_tax`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan")
    write(
        repository,
        "tests/test_calc.py",
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(0) == 0\n",
    )
    pre_fix = commit(repository, "weak test that already passes")
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x * 2\n")
    commit(repository, "fix")

    problems = regression_red_problems(repository, base, _python_group(repository))
    assert problems == [
        f"`tests/test_calc.py::test_tax` passes on the code before the fix at `{pre_fix[:12]}`; it does not reproduce the bug."
    ]
    assert (
        regression_red_problems(
            repository, base, _python_group(repository), failed_gates=["./tests"]
        )
        == []
    )
    assert len(_worktrees(repository)) == 1


def test_a_regression_test_that_fails_before_and_passes_after_passes(
    repository: Path,
) -> None:
    from regression_red import regression_red_problems

    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    base = commit(repository, "base buggy code")
    row = "- [ ] Regression: total skips tax; `src/calc.py` → `tests/test_calc.py::test_tax`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan")
    write(
        repository,
        "tests/test_calc.py",
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(10) == 11\n",
    )
    commit(repository, "failing regression test")
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x + 1\n")
    commit(repository, "fix")

    assert regression_red_problems(repository, base, _python_group(repository)) == []
    assert len(_worktrees(repository)) == 1

    git(repository, "switch", "-q", "-c", "fix-under-tests", base)
    write(repository, "tests/helper.py", "def value() -> int:\n    return 0\n")
    base2 = commit(repository, "buggy test helper")
    helper_row = (
        "- [ ] Regression: helper stays 0; `tests/helper.py` → "
        "`tests/test_helper.py::test_helper_value`"
    )
    write(repository, PLAN, _fix_plan(helper_row))
    commit(repository, "plan for helper")
    write(
        repository,
        "tests/test_helper.py",
        "from tests.helper import value\n\ndef test_helper_value() -> None:\n    assert value() == 1\n",
    )
    commit(repository, "failing helper test")
    write(repository, "tests/helper.py", "def value() -> int:\n    return 1\n")
    commit(repository, "fix helper")
    assert regression_red_problems(repository, base2, _python_group(repository)) == []
    assert len(_worktrees(repository)) == 1


def test_single_test_commands_for_each_stack(tmp_path: Path) -> None:
    from regression_red import single_test_command

    root = tmp_path / "root"
    work = tmp_path / "work"
    for folder in (root, work):
        (folder / "py/src").mkdir(parents=True)
        (folder / "web").mkdir(parents=True)
        (folder / "app").mkdir(parents=True)
        (folder / "pkg").mkdir(parents=True)
        (folder / "spm").mkdir(parents=True)
        (folder / "ios").mkdir(parents=True)
    (root / "spm/Package.swift").write_text("// swift-tools-version: 6.0\n")

    py_group = cast(Group, {"path": "py", "language": "python", "checks": []})
    py_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["uv", "run", "pytest"]}
    )
    py_built = single_test_command(
        root,
        work,
        py_group,
        py_gate,
        "py/tests/test_a.py",
        "test_one",
        "Cls::test_one[1]",
    )
    assert py_built is not None
    py_cmd, py_env = py_built
    assert py_cmd[-6:] == [
        "-o",
        "addopts=",
        "-p",
        "no:cacheprovider",
        "-q",
        "tests/test_a.py::Cls::test_one[1]",
    ]
    assert py_env["PYTHONPATH"].startswith(f"{work / 'py/src'}:{work / 'py'}")
    with pytest.raises(ValueError, match="Focused test selection"):
        suite_filters.reject_test_filters(
            ["pytest", "tests/test_a.py::Cls::test_one[1]"], root / "py", "python"
        )

    js_group = cast(Group, {"path": "web", "language": "javascript", "checks": []})
    js_gate = cast(Gate, {"name": "tests", "role": "tests", "command": ["bun", "test"]})
    js_built = single_test_command(
        root,
        work,
        js_group,
        js_gate,
        "web/tests/a.test.ts",
        "cart > adds tax",
        "cart > adds tax",
    )
    assert js_built is not None
    js_cmd, _ = js_built
    assert js_cmd[-4:] == ["test", "tests/a.test.ts", "-t", r"cart\ adds\ tax$"]

    flutter_group = cast(Group, {"path": "app", "language": "dart", "checks": []})
    flutter_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["flutter", "test"]}
    )
    flutter_built = single_test_command(
        root,
        work,
        flutter_group,
        flutter_gate,
        "app/test/cart_test.dart",
        "adds tax",
        "adds tax",
    )
    assert flutter_built is not None
    assert flutter_built[0][-5:] == [
        "test",
        "--no-pub",
        "test/cart_test.dart",
        "--plain-name",
        "adds tax",
    ]

    dart_group = cast(Group, {"path": "pkg", "language": "dart", "checks": []})
    dart_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["dart", "test"]}
    )
    dart_built = single_test_command(
        root,
        work,
        dart_group,
        dart_gate,
        "pkg/test/cart_test.dart",
        "adds tax",
        "adds tax",
    )
    assert dart_built is not None
    assert dart_built[0][-4:] == [
        "test",
        "test/cart_test.dart",
        "--plain-name",
        "adds tax",
    ]

    spm_group = cast(Group, {"path": "spm", "language": "swift", "checks": []})
    spm_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["swift", "test"]}
    )
    spm_built = single_test_command(
        root,
        work,
        spm_group,
        spm_gate,
        "spm/Tests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert spm_built is not None
    assert spm_built[0][-3:] == ["test", "--filter", "CartTests/testTax"]

    ios_group = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    ios_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "xcodebuild test -quiet -workspace Runner.xcworkspace -scheme Runner",
            ],
        },
    )
    ios_built = single_test_command(
        root,
        work,
        ios_group,
        ios_gate,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert ios_built is not None
    assert ios_built[0][:2] == ["sh", "-c"]
    assert (
        "xcodebuild test -only-testing:RunnerTests/CartTests/testTax -quiet"
        in ios_built[0][2]
    )


def test_a_bun_regression_test_is_checked_on_the_pre_fix_tree(
    repository: Path,
) -> None:
    if shutil.which("bun") is None:
        pytest.skip("bun is not installed on this host")
    from regression_red import regression_red_problems

    write(repository, "src/calc.ts", "export const total = (x: number): number => x;\n")
    base = commit(repository, "buggy ts")
    row = "- [ ] Regression: total skips tax; `src/calc.ts` → `tests/calc.test.ts::adds tax`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan")
    write(
        repository,
        "tests/calc.test.ts",
        'import { expect, test } from "bun:test";\nimport { total } from "../src/calc";\ntest("adds tax", () => {\n  expect(total(0)).toBe(0);\n});\n',
    )
    pre_fix = commit(repository, "weak bun test")
    write(
        repository,
        "src/calc.ts",
        "export const total = (x: number): number => x * 2;\n",
    )
    commit(repository, "fix ts")
    groups = [
        cast(
            Group,
            {
                "name": "web",
                "path": ".",
                "language": "javascript",
                "sources": ["src"],
                "checks": [
                    cast(
                        Gate,
                        {"name": "tests", "role": "tests", "command": ["bun", "test"]},
                    )
                ],
            },
        )
    ]
    assert regression_red_problems(repository, base, groups) == [
        f"`tests/calc.test.ts::adds tax` passes on the code before the fix at `{pre_fix[:12]}`; it does not reproduce the bug."
    ]
    write(
        repository,
        "tests/calc.test.ts",
        'import { expect, test } from "bun:test";\nimport { total } from "../src/calc";\ntest("adds tax", () => {\n  expect(total(10)).toBe(20);\n});\n',
    )
    commit(repository, "real bun regression test")
    assert regression_red_problems(repository, base, groups) == []
    assert len(_worktrees(repository)) == 1


def test_pre_fix_red_check_runs_only_in_full_check_and_ci(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import plans
    import regression_red

    calls: list[tuple[Path, str | None]] = []

    def fake_red(
        root: Path, base: str | None, groups: list[Group], failed_gates: list[str]
    ) -> list[str]:
        del groups, failed_gates
        calls.append((root, base))
        return [
            "`tests/test_a.py::test_x` passes on the code before the fix at `abc123456789`; it does not reproduce the bug."
        ]

    def noop(*_args: object, **_kwargs: object) -> None:
        return None

    def nope(*_args: object, **_kwargs: object) -> bool:
        return False

    monkeypatch.setattr(regression_red, "regression_red_problems", fake_red)
    monkeypatch.setattr(process_group, "save_installed", noop)
    monkeypatch.setattr(process_group, "ci_duties", nope)
    monkeypatch.setattr(process_group, "ci_repro_note", noop)
    monkeypatch.setattr(process_group, "record_pass", noop)
    monkeypatch.setattr(change_size, "plan_skips", nope)
    monkeypatch.setattr(plans, "report_stage", noop)

    lock_file = (repository / ".git/hard-eng-test-lock").open("w+")
    groups = _python_group(repository)
    base = git(repository, "rev-parse", "HEAD")
    none_late: list[str] = []

    try:
        for quick, static, shard, gate, verify_plan, late, env_val in (
            (True, False, None, None, True, none_late, None),
            (False, True, None, None, True, none_late, None),
            (False, False, "rest", None, True, none_late, None),
            (False, False, "2", None, True, none_late, None),
            (False, False, "merge", None, True, none_late, None),
            (False, False, None, "tests", True, none_late, None),
            (False, False, None, None, False, none_late, None),
            (False, False, None, None, True, ["late err"], None),
            (False, False, None, None, True, none_late, str(repository)),
        ):
            if env_val is None:
                monkeypatch.delenv("HARD_ENG_ONE_COMMIT", raising=False)
            else:
                monkeypatch.setenv("HARD_ENG_ONE_COMMIT", env_val)
            calls.clear()
            failed = process_group.finish_check(
                lock_file,
                repository,
                base,
                (None, frozenset(), 0.0, verify_plan),
                (False, "Complete", [], late, []),
                (quick, static, shard, gate, groups),
            )
            assert calls == [], (quick, static, shard, gate, verify_plan, late, env_val)
            assert not failed

        monkeypatch.delenv("HARD_ENG_ONE_COMMIT", raising=False)
        for shard in (None, "1"):
            calls.clear()
            failed = process_group.finish_check(
                lock_file,
                repository,
                base,
                (None, frozenset(), 0.0, True),
                (False, "Complete", [], [], []),
                (False, False, shard, None, groups),
            )
            assert calls == [(repository, base)]
            assert failed
    finally:
        lock_file.close()


def test_a_pin_row_triggers_no_pre_fix_red_run(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import regression_red

    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    base = commit(repository, "base")
    pin_row = "- [ ] Pin: total keeps behavior; `src/calc.py` → `tests/test_calc.py::test_pin`"
    write(repository, PLAN, plan().replace(ROW, f"{ROW}\n{pin_row}"))
    commit(repository, "plan")
    write(
        repository,
        "tests/test_calc.py",
        "from src.calc import total\n\ndef test_pin() -> None:\n    assert total(1) == 1\n",
    )
    commit(repository, "pin test")
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return int(x)\n")
    commit(repository, "refactor")

    def forbidden(*_args: object, **_kwargs: object) -> object:
        raise AssertionError("Pin rows must not create a worktree or run tests")

    monkeypatch.setattr(regression_red, "_run_group", forbidden)
    assert (
        regression_red.regression_red_problems(
            repository, base, _python_group(repository)
        )
        == []
    )
