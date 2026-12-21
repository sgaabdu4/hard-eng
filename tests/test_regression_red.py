"""Pre-fix red verification for Regression rows across Python, Bun, Dart/Flutter, and Swift (#1106)."""

import json
import stat
import subprocess
import sys
from collections.abc import Callable, Sequence
from pathlib import Path, PurePosixPath
from typing import IO, cast

import plan_order
import process_group
import project_files
import pytest
import regression_commands
import regression_red
import suite_filters
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import PLAN, ROW, plan, write

PY_REPORT = "coverage/tests.xml"


def _write_py_report(
    root: Path,
    test_path: str,
    names: Sequence[str],
    *,
    pkg: str = ".",
    part: str | None = None,
) -> Path:
    mod = PurePosixPath(test_path).with_suffix("").as_posix().replace("/", ".")
    if pkg != "." and test_path.startswith(f"{pkg}/"):
        mod = (
            PurePosixPath(test_path.removeprefix(f"{pkg}/"))
            .with_suffix("")
            .as_posix()
            .replace("/", ".")
        )
    cases = "".join(f'<testcase classname="{mod}" name="{n}"/>' for n in names)
    base_dir = (
        root / "coverage/shards" / part / ("" if pkg == "." else pkg)
        if part is not None
        else root / pkg
    )
    out = base_dir / PY_REPORT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(f"<testsuite>{cases}</testsuite>\n")
    return out


def _fix_plan(row: str) -> str:
    text = plan().replace(
        "Same cause: N/A — fixture command, not a fix.",
        "Same cause: total skipped tax; no other place computes it.",
    )
    return text.replace(ROW, f"{ROW}\n{row}")


def _python_group(
    path: str = ".", *, part: str | None = None, cmd: list[str] | None = None
) -> Group:
    gate: dict[str, object] = {
        "name": "tests",
        "role": "tests",
        "command": cmd or [sys.executable, "-m", "pytest"],
        "report": {"type": "python-tests", "tests": PY_REPORT},
    }
    if part is not None:
        gate["part"] = part
    return cast(
        Group,
        {
            "name": "app" if path == "." else path,
            "path": path,
            "language": "python",
            "sources": ["src"],
            "checks": [cast(Gate, gate)],
        },
    )


def _worktrees(repo: Path) -> list[str]:
    return [
        line
        for line in git(repo, "worktree", "list", "--porcelain").splitlines()
        if line.startswith("worktree ")
    ]


def _wrap_run_in_group(
    monkeypatch: pytest.MonkeyPatch,
    on_call: Callable[[list[str], Path | str | None], None],
) -> None:
    real_run = regression_red.run_in_group

    def wrapped(
        cmd: list[str],
        *,
        timeout: float | None,
        cwd: Path | str | None = None,
        env: dict[str, str] | None = None,
        stdout: int | IO[str] | None = None,
        stderr: int | IO[str] | None = None,
        errors: str | None = None,
    ) -> subprocess.CompletedProcess[str]:
        on_call(cmd, cwd)
        return real_run(
            cmd,
            timeout=timeout,
            cwd=cwd,
            env=env,
            stdout=stdout,
            stderr=stderr,
            errors=errors,
        )

    monkeypatch.setattr(regression_red, "run_in_group", wrapped)


def _setup_calc_fix(
    repo: Path, test_body: str, fixed_body: str, row: str | None = None
) -> tuple[str, str]:
    write(repo, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    write(
        repo,
        "hard-eng.gates.json",
        json.dumps({"packages": [_python_group()], "shared": []}),
    )
    base = commit(repo, "base buggy code")
    line = (
        row
        or "- [ ] Regression: total skips tax; `src/calc.py` → `tests/test_calc.py::test_tax`"
    )
    write(repo, PLAN, _fix_plan(line))
    commit(repo, "plan")
    write(repo, "tests/test_calc.py", test_body)
    pre_fix = commit(repo, "regression test")
    write(repo, "src/calc.py", fixed_body)
    commit(repo, "fix")
    return base, pre_fix


def _ordered_red(
    root: Path,
    base: str,
    groups: list[Group],
    failed_gates: list[str] | None = None,
    *,
    shard: str | None = None,
) -> list[str]:
    with project_files.keeping("references"):
        plan_order.order_problem(root, base)
        return regression_red.regression_red_problems(
            root, base, groups, failed_gates or [], shard=shard
        )


def test_a_regression_test_that_passes_on_the_pre_fix_tree_fails(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, pre_fix = _setup_calc_fix(
        repository,
        "from src.calc import total\n\ndef test_tax() -> None:\n    assert total(0) == 0\n",
        "def total(x: int) -> int:\n    return x * 2\n",
    )
    groups = [_python_group()]
    rep = _write_py_report(repository, "tests/test_calc.py", ["test_tax"])
    problems = _ordered_red(repository, base, groups)
    assert problems == [
        f"`tests/test_calc.py::test_tax` passes on the code before the fix at `{pre_fix[:12]}`; it does not reproduce the bug."
    ]
    assert _ordered_red(repository, base, groups, ["./tests"]) == []
    _write_py_report(repository, "tests/test_calc.py", ["test_tax"], part="1")
    (repository / "coverage/shards/1/shard-files.txt").write_text(
        "tests/test_calc.py\n"
    )
    assert (
        _ordered_red(
            repository,
            base,
            [_python_group(part="1")],
            ["./tests@shard"],
            shard="1",
        )
        == []
    )
    rep.unlink()
    assert _ordered_red(repository, base, groups) == []
    _write_py_report(repository, "tests/test_calc.py", ["test_other"])
    assert _ordered_red(repository, base, groups) == []
    nested = [_python_group("."), _python_group("sub")]
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": nested, "shared": []}),
    )
    write(repository, "sub/src/m.py", "V = 0\n")
    sub_base = commit(repository, "sub base")
    sub_row = "- [ ] Regression: V=0; `sub/src/m.py` → `sub/tests/test_m.py::test_v`"
    write(repository, PLAN, _fix_plan(sub_row))
    commit(repository, "sub plan")
    write(
        repository,
        "sub/tests/test_m.py",
        "from sub.src.m import V\ndef test_v() -> None:\n    assert V == 0\n",
    )
    commit(repository, "sub test")
    write(repository, "sub/src/m.py", "V = 1\n")
    commit(repository, "sub fix")
    _write_py_report(repository, "sub/tests/test_m.py", ["test_v"], pkg="sub")
    assert _ordered_red(repository, sub_base, nested, ["sub/tests"]) == []
    assert len(_worktrees(repository)) == 1

    git(repository, "switch", "-q", "-c", "param-cases", base)
    rows = (
        "- [ ] Regression: zero case; `src/calc.py` → `tests/test_calc.py::test_total[zero]`\n"
        "- [ ] Regression: pos case; `src/calc.py` → `tests/test_calc.py::test_total[positive]`\n"
        "- [ ] Regression: dup pos; `src/calc.py` → `tests/test_calc.py::test_total[positive]`"
    )
    write(repository, PLAN, _fix_plan(rows))
    commit(repository, "param plan")
    write(
        repository,
        "tests/test_calc.py",
        "import pytest\nfrom src.calc import total\n\n"
        "@pytest.mark.parametrize('x,want', [pytest.param(0, 0, id='zero'), pytest.param(5, 10, id='positive')])\n"
        "def test_total(x: int, want: int) -> None:\n    assert total(x) == want\n",
    )
    param_pre = commit(repository, "param test")
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x * 2\n")
    commit(repository, "param fix")
    _write_py_report(
        repository, "tests/test_calc.py", ["test_total[zero]", "test_total[positive]"]
    )
    ran_cmds: list[list[str]] = []
    _wrap_run_in_group(monkeypatch, lambda cmd, _cwd: ran_cmds.append(cmd))
    param_problems = _ordered_red(repository, base, groups)
    assert param_problems == [
        f"`tests/test_calc.py::test_total` passes on the code before the fix at `{param_pre[:12]}`; it does not reproduce the bug."
    ]
    assert len(ran_cmds) == 2


def test_a_regression_test_that_fails_before_and_passes_after_passes(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "conftest.py", "BASE_FACTOR = 1\n")
    write(repository, "vendor/lib.py", "V = 'old'\n")
    write(repository, "src/secret.txt", "keep\n")
    (repository / "tests").mkdir(exist_ok=True)
    (repository / "tests/fixture.txt").symlink_to("../src/secret.txt")
    base, _ = _setup_calc_fix(
        repository,
        "import os\nfrom pathlib import Path\n"
        "from conftest import BASE_FACTOR\nfrom src.calc import total\n\n"
        "def test_tax() -> None:\n"
        "    assert os.environ.get('TZ') == 'Pacific/Kiritimati'\n"
        "    assert BASE_FACTOR == 2\n"
        "    assert Path('tests/branch_data.txt').read_text().strip() == 'branch'\n"
        "    assert total(10) == 11\n",
        "def total(x: int) -> int:\n    return x + 1\n",
    )
    write(repository, "conftest.py", "BASE_FACTOR = 2\n")
    write(repository, "vendor/lib.py", "V = 'new'\n")
    (repository / "tests/fixture.txt").unlink()
    write(repository, "tests/fixture.txt", "replaced\n")
    write(repository, "tests/branch_data.txt", "branch\n")
    commit(
        repository, "update root conftest, vendor, branch fixture, and replace symlink"
    )

    head_run = subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            "-o",
            "addopts=",
            "-q",
            "tests/test_calc.py::test_tax",
        ],
        cwd=repository,
        env={**regression_commands.test_env(), "PYTHONPATH": str(repository)},
        capture_output=True,
        text=True,
        check=False,
    )
    assert head_run.returncode == 0, head_run.stdout + head_run.stderr

    hook = repository / ".git/hooks/post-checkout"
    hook.write_text("#!/bin/sh\necho hooked > .post-checkout-ran\n")
    hook.chmod(hook.stat().st_mode | stat.S_IXUSR)

    vendor_seen: list[str] = []
    real_run = regression_red.run_in_group
    _wrap_run_in_group(
        monkeypatch,
        lambda _cmd, cwd: (
            vendor_seen.append((Path(cwd) / "vendor/lib.py").read_text())
            if cwd is not None and (Path(cwd) / "vendor/lib.py").is_file()
            else None
        ),
    )

    reads: list[set[str]] = []
    real_history = plan_order.read_history

    def counted_history(
        root: Path, point: str, paths: set[str]
    ) -> list[plan_order.Commit]:
        reads.append(paths)
        return real_history(root, point, paths)

    monkeypatch.setattr(plan_order, "read_history", counted_history)
    _write_py_report(repository, "tests/test_calc.py", ["test_tax"])
    with project_files.keeping("references"):
        plan_order.order_problem(repository, base)
        assert len(reads) == 1
        assert (
            regression_red.regression_red_problems(repository, base, [_python_group()])
            == []
        )
        assert len(reads) == 1
    assert vendor_seen == ["V = 'old'\n"]
    assert (repository / "src/secret.txt").read_text() == "keep\n"
    assert len(_worktrees(repository)) == 1
    monkeypatch.setattr(regression_red, "run_in_group", real_run)
    _assert_helper_and_runner_failures(repository, base)


def _assert_helper_and_runner_failures(repository: Path, base: str) -> None:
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
    _write_py_report(repository, "tests/test_helper.py", ["test_helper_value"])
    assert _ordered_red(repository, base2, [_python_group()]) == []

    fake_pytest = repository.parent / "pytest"
    fake_pytest.write_text("#!/bin/sh\necho 'No module named pytest' >&2\nexit 1\n")
    fake_pytest.chmod(fake_pytest.stat().st_mode | stat.S_IXUSR)
    bad_runner = [_python_group(cmd=[str(fake_pytest)])]
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": bad_runner, "shared": []}),
    )
    incomplete = _ordered_red(repository, base2, bad_runner)
    assert len(incomplete) == 1 and "did not run and fail" in incomplete[0]

    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [_python_group()], "shared": []}),
    )
    write(
        repository,
        "tests/test_helper.py",
        "from nonexistent_module_xyz import nope\ndef test_helper_value() -> None:\n    assert nope\n",
    )
    commit(repository, "broken collection import")
    coll = _ordered_red(repository, base2, [_python_group()])
    assert len(coll) == 1 and "did not run and fail" in coll[0]
    assert len(_worktrees(repository)) == 1


def _assert_python_and_js_commands(root: Path, work: Path) -> None:
    (root / "py/.venv/bin").mkdir(parents=True)
    (root / "py/.venv/bin/python").write_text("#!/bin/sh\n")
    py_group = cast(Group, {"path": "py", "language": "python", "checks": []})
    py_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["uv", "run", "--no-sync", "--with", "pytest", "pytest"],
        },
    )
    py_built = regression_commands.build_run(
        root,
        work,
        py_group,
        py_gate,
        "py/tests/test_a.py",
        "test_one",
        "Cls::test_one[1]",
    )
    assert py_built is not None
    py_cmd, py_env, _ = py_built
    assert "--with" in py_cmd and "pytest" in py_cmd
    assert "-p" not in py_cmd
    assert py_cmd[-4:] == ["-o", "addopts=", "-q", "tests/test_a.py::Cls::test_one[1]"]
    assert py_env["PYTHONPATH"].startswith(f"{work / 'py/src'}:{work / 'py'}")
    assert py_env["TZ"] == "Pacific/Kiritimati"

    path_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["/opt/bin/pytest"]}
    )
    path_built = regression_commands.build_run(
        root, work, py_group, path_gate, "py/tests/test_a.py", "test_one", "test_one"
    )
    assert path_built is not None
    assert path_built[0][0] == "/opt/bin/pytest"

    with pytest.raises(ValueError, match="Focused test selection"):
        suite_filters.reject_test_filters(
            ["pytest", "tests/test_a.py::Cls::test_one[1]"], root / "py", "python"
        )

    js_group = cast(Group, {"path": "web", "language": "javascript", "checks": []})
    js_gate = cast(
        Gate,
        {"name": "tests", "role": "tests", "command": ["bun", "run", "test:coverage"]},
    )
    js_built = regression_commands.build_run(
        root, work, js_group, js_gate, "web/tests/a.test.ts", "adds tax", "adds tax"
    )
    assert js_built is not None
    assert "--preload" in js_built[0] and "./tests/setup.ts" in js_built[0]
    assert "--coverage" not in js_built[0]
    assert js_built[0][-3:] == ["./tests/a.test.ts", "-t", r"^cart\ adds\ tax$"]


def _assert_dart_and_swift_commands(root: Path, work: Path) -> None:
    flutter_group = cast(Group, {"path": "app", "language": "dart", "checks": []})
    flutter_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "flutter test --coverage; dart test --platform=chrome $tests",
            ],
        },
    )
    vm_built = regression_commands.build_run(
        root,
        work,
        flutter_group,
        flutter_gate,
        "app/test/cart_test.dart",
        "adds tax",
        "adds tax",
    )
    assert vm_built is not None
    assert vm_built[0][-6:] == [
        "test",
        "--no-pub",
        "--reporter=json",
        "test/cart_test.dart",
        "--name",
        r"^cart\ adds\ tax$",
    ]
    browser_built = regression_commands.build_run(
        root,
        work,
        flutter_group,
        flutter_gate,
        "app/test/web_test.dart",
        "web tax",
        "web tax",
    )
    assert browser_built is not None
    assert browser_built[0][-6:] == [
        "test",
        "--platform=chrome",
        "--reporter=json",
        "test/web_test.dart",
        "--name",
        r"^web\ tax$",
    ]

    spm_group = cast(Group, {"path": "spm", "language": "swift", "checks": []})
    spm_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["swift", "test"]}
    )
    spm_built = regression_commands.build_run(
        root,
        work,
        spm_group,
        spm_gate,
        "spm/Tests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert spm_built is not None
    assert spm_built[0][-5:] == [
        "test",
        "--skip-update",
        "--disable-automatic-resolution",
        "--filter",
        r"(^|\.)CartTaxTests/testTax(\(\))?$",
    ]

    ios_group = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    ios_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "xcodebuild test -quiet -workspace Runner.xcworkspace -scheme Runner -enableCodeCoverage YES -resultBundlePath coverage/tests.xcresult; xcrun xcresulttool get test-results summary --path coverage/tests.xcresult",
            ],
        },
    )
    ios_built = regression_commands.build_run(
        root,
        work,
        ios_group,
        ios_gate,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert ios_built is not None
    ios_joined = " ".join(ios_built[0])
    assert "-only-testing:RunnerTests/CartTaxTests/testTax" in ios_joined
    assert "xcresulttool" not in ios_joined
    assert "-enableCodeCoverage" not in ios_joined
    direct_ios = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "xcodebuild",
                "-workspace",
                "Runner.xcworkspace",
                "-scheme",
                "Runner",
                "test",
            ],
        },
    )
    direct_built = regression_commands.build_run(
        root,
        work,
        ios_group,
        direct_ios,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert direct_built is not None
    assert "-only-testing:RunnerTests/CartTaxTests/testTax" in direct_built[0]


def test_single_test_commands_for_each_stack(tmp_path: Path) -> None:
    root = tmp_path / "root"
    work = tmp_path / "work"
    for folder in (root, work):
        (folder / "py/src").mkdir(parents=True)
        (folder / "web/tests").mkdir(parents=True)
        (folder / "app/test").mkdir(parents=True)
        (folder / "pkg/test").mkdir(parents=True)
        (folder / "spm/Tests").mkdir(parents=True)
        (folder / "ios/RunnerTests").mkdir(parents=True)
    (root / "spm/Package.swift").write_text("// swift-tools-version: 6.0\n")
    (work / "spm/Tests/CartTests.swift").write_text(
        "final class CartTaxTests: XCTestCase {\n    func testTax() {}\n}\n"
    )
    (work / "ios/RunnerTests/CartTests.swift").write_text(
        "final class CartTaxTests: XCTestCase {\n    func testTax() {}\n}\n"
    )
    (root / "web/package.json").write_text(
        '{"scripts": {"test:coverage": "bun test --preload ./tests/setup.ts --coverage"}}\n'
    )
    (work / "web/tests/a.test.ts").write_text(
        'describe("cart", () => {\n  test("adds tax", () => {});\n});\n'
    )
    (work / "app/test/web_test.dart").write_text(
        "@TestOn('browser')\nimport 'package:test/test.dart';\nvoid main() { test('web tax', () {}); }\n"
    )
    (work / "app/test/cart_test.dart").write_text(
        "void main() { group('cart', () { test('adds tax', () {}); }); }\n"
    )
    (root / ".dart_tool").mkdir(parents=True)
    (root / ".dart_tool/package_config.json").write_text('{"configVersion": 2}\n')
    regression_red.prepare_deps(
        root,
        work,
        cast(Group, {"path": "app", "language": "dart", "checks": []}),
        cast(Gate, {"name": "tests", "role": "tests", "command": ["dart", "test"]}),
        60.0,
    )
    assert (work / ".dart_tool/package_config.json").is_file()
    _assert_python_and_js_commands(root, work)
    _assert_dart_and_swift_commands(root, work)


def test_a_bun_regression_test_is_checked_on_the_pre_fix_tree(
    repository: Path,
) -> None:
    write(
        repository,
        "packages/lib/index.ts",
        "export const total = (x: number): number => x;\n",
    )
    write(
        repository,
        "packages/lib/package.json",
        '{"name": "@acme/lib", "main": "index.ts"}\n',
    )
    write(repository, ".gitignore", "node_modules/\n")
    base = commit(repository, "buggy ts workspace")
    (repository / "node_modules/@acme").mkdir(parents=True)
    (repository / "node_modules/@acme/lib").symlink_to(
        (repository / "packages/lib").resolve()
    )
    row = (
        "- [ ] Regression: total skips tax; `packages/lib/index.ts` → "
        "`tests/calc.test.ts::cart > adds tax`"
    )
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan")
    write(
        repository,
        "tests/calc.test.ts",
        'import { describe, expect, test } from "bun:test";\n'
        'import { total } from "@acme/lib";\n'
        'describe("cart", () => {\n'
        '  test("adds tax", () => { expect(total(0)).toBe(0); });\n'
        '  test("never adds tax", () => { expect(total(10)).toBe(20); });\n'
        "});\n",
    )
    pre_fix = commit(repository, "weak bun test alongside failing sibling")
    write(
        repository,
        "packages/lib/index.ts",
        "export const total = (x: number): number => x * 2;\n",
    )
    commit(repository, "fix ts workspace lib")
    groups = [
        cast(
            Group,
            {
                "name": "web",
                "path": ".",
                "language": "javascript",
                "sources": ["packages"],
                "checks": [
                    cast(
                        Gate,
                        {
                            "name": "tests",
                            "role": "tests",
                            "command": ["bun", "test"],
                            "report": {"type": "lcov-tests", "tests": "bun.xml"},
                        },
                    )
                ],
            },
        )
    ]
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": groups, "shared": []}),
    )
    (repository / "bun.xml").write_text(
        '<testsuite file="tests/calc.test.ts">'
        '<testcase name="adds tax" classname="cart" file="tests/calc.test.ts"/></testsuite>\n'
    )
    assert _ordered_red(repository, base, groups) == [
        f"`tests/calc.test.ts::cart > adds tax` passes on the code before the fix at `{pre_fix[:12]}`; it does not reproduce the bug."
    ]
    write(
        repository,
        "tests/calc.test.ts",
        'import { describe, expect, test } from "bun:test";\n'
        'import { total } from "@acme/lib";\n'
        'describe("cart", () => {\n'
        '  test("adds tax", () => { expect(total(10)).toBe(20); });\n'
        "});\n",
    )
    commit(repository, "real bun workspace regression test")
    assert _ordered_red(repository, base, groups) == []
    assert len(_worktrees(repository)) == 1


def _stub_finish_check(
    monkeypatch: pytest.MonkeyPatch, repro_refused: list[object] | None = None
) -> None:
    import change_size
    import plans

    def noop(*_args: object, **_kwargs: object) -> None:
        return None

    def nope(*_args: object, **_kwargs: object) -> bool:
        return False

    def no_skips(*_args: object, **_kwargs: object) -> list[str]:
        return []

    monkeypatch.setattr(process_group, "save_installed", noop)
    monkeypatch.setattr(process_group, "ci_duties", nope)
    monkeypatch.setattr(process_group, "record_pass", noop)
    monkeypatch.setattr(change_size, "plan_skips", no_skips)
    monkeypatch.setattr(plans, "report_stage", noop)
    if repro_refused is not None:

        def spy_repro(*args: object) -> None:
            repro_refused.append(args[-1])

        monkeypatch.setattr(process_group, "ci_repro_note", spy_repro)


def test_pre_fix_red_check_runs_only_in_full_check_and_ci(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls: list[tuple[Path, str | None, str | None]] = []

    def fake_red(
        root: Path,
        base: str | None,
        groups: list[Group],
        failed_gates: list[str],
        *,
        shard: str | None = None,
        **_kw: object,
    ) -> list[str]:
        del groups, failed_gates
        calls.append((root, base, shard))
        return [
            "`tests/test_a.py::test_x` passes on the code before the fix at `abc123456789`; it does not reproduce the bug."
        ]

    repro_refused: list[object] = []
    monkeypatch.setattr(regression_red, "regression_red_problems", fake_red)
    _stub_finish_check(monkeypatch, repro_refused)

    lock_file = (repository / ".git/hard-eng-test-lock").open("w+")
    groups = [_python_group()]
    base = git(repository, "rev-parse", "HEAD")
    none_late: list[str] = []
    empty_settled: dict[str, bool] = {}

    try:
        for (
            quick,
            static,
            shard,
            gate,
            verify_plan,
            late,
            env_val,
            partial,
            settled,
        ) in (
            (True, False, None, None, True, none_late, None, False, {"./tests": False}),
            (False, True, None, None, True, none_late, None, False, {"./tests": False}),
            (False, False, "merge", None, True, none_late, None, True, empty_settled),
            (
                False,
                False,
                None,
                "tests",
                True,
                none_late,
                None,
                True,
                {"./tests": False},
            ),
            (
                False,
                False,
                None,
                None,
                False,
                none_late,
                None,
                False,
                {"./tests": False},
            ),
            (
                False,
                False,
                None,
                None,
                True,
                ["late err"],
                None,
                False,
                {"./tests": False},
            ),
            (
                False,
                False,
                None,
                None,
                True,
                none_late,
                "refs/heads/fix/test",
                False,
                {"./tests": False},
            ),
            (
                False,
                False,
                None,
                None,
                True,
                none_late,
                None,
                True,
                {"./tests@related": False},
            ),
        ):
            if env_val is None:
                monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
            else:
                monkeypatch.setenv("HARD_ENG_PUSH_REF", env_val)
            monkeypatch.delenv("CI", raising=False)
            monkeypatch.setattr(
                sys,
                "argv",
                ["hard-eng.py", "check", "--related-tests"]
                if partial and shard is None and gate is None
                else ["hard-eng.py", "check"],
            )
            process_group.clean_start(lock_file, repository, base, "Complete", partial)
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

        monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
        monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
        for shard in (None, "rest", "1", "2"):
            if shard is None:
                monkeypatch.delenv("CI", raising=False)
            else:
                monkeypatch.setenv("CI", "true")
            process_group.clean_start(
                lock_file, repository, base, "Complete", shard is not None
            )
            calls.clear()
            repro_refused.clear()
            failed = process_group.finish_check(
                lock_file,
                repository,
                base,
                (None, frozenset(), 0.0, True),
                (False, "Complete", [], [], []),
                (False, False, shard, None, groups),
            )
            assert calls == [(repository, base, shard)]
            assert failed
            assert repro_refused == [[]]
    finally:
        lock_file.close()


def test_a_pin_row_triggers_no_pre_fix_red_run(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "src/calc.py", "def total(x: int) -> int:\n    return x\n")
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [_python_group()], "shared": []}),
    )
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

    _write_py_report(repository, "tests/test_calc.py", ["test_pin"])

    def forbidden(*_args: object, **_kwargs: object) -> object:
        raise AssertionError("Pin rows must not create a worktree or run tests")

    monkeypatch.setattr(regression_red, "_run_group", forbidden)
    assert _ordered_red(repository, base, [_python_group()]) == []
