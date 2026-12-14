"""Red-first regressions for round-12 challenge findings (#1106)."""

import inspect
import json
import subprocess
from pathlib import Path
from typing import cast

import plan_order
import plan_tests
import py_test_boundaries
import py_test_splice
import pytest
import regression_commands
import regression_red
import regression_reports
import regression_shell
import regression_swift
import test_boundaries
from conftest import commit
from gate_config import Gate, Group
from test_plan_order import PLAN, ROW, plan, write
from test_regression_red_round9 import _stub_xcode_bundle


def _smoke_tax_gate(root: Path) -> tuple[Group, Gate]:
    (root / "coverage").mkdir(exist_ok=True)
    (root / "coverage/junit.xml").write_text(
        '<testsuite><testcase classname="smoke.test_tax.TestTax" name="test_total"/></testsuite>\n'
    )
    gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "pytest",
                "tests/smoke/test_tax.py",
                "--junitxml=coverage/junit.xml",
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    return cast(Group, {"path": ".", "language": "python", "checks": [gate]}), gate


def test_r12_implicit_pytest_root_multi_pytest_and_shard_no_pkg_fallback(
    repository: Path, tmp_path: Path
) -> None:
    assert "has_py_test" not in getattr(test_boundaries, "__all__", [])
    sig = inspect.signature(regression_red._ranked_owners)
    assert sig.parameters["root"].default is inspect.Parameter.empty

    write(repository, "app.py", "def v(): return 1\n")
    write(repository, "tests/pytest.ini", "[pytest]\n")
    write(
        repository,
        "tests/smoke/test_tax.py",
        "class TestTax:\n    def test_total(self): assert True\n",
    )
    base = commit(repository, "r12 implicit py base")
    write(repository, "app.py", "def v(): return 2\n")
    fix_sha = commit(repository, "r12 fix app")

    grp, imp_gate = _smoke_tax_gate(repository)
    assert (
        regression_reports.resolve_head_node(
            repository, grp, imp_gate, "tests/smoke/test_tax.py", "test_total"
        )
        == "TestTax::test_total"
    )

    work = tmp_path / "w12_multi"
    (work / "tests/smoke").mkdir(parents=True)
    multi_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "APP_MODE=unit pytest -c unit.ini tests; "
                    "APP_MODE=int pytest -c int.ini --junitxml=coverage/junit.xml tests"
                ),
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    m_grp = cast(Group, {"path": ".", "language": "python", "checks": [multi_gate]})
    built = regression_commands.build_run(
        repository,
        work,
        m_grp,
        multi_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "TestTax::test_total",
    )
    assert built is not None
    assert "int.ini" in " ".join(built[0]) and "unit.ini" not in " ".join(built[0])

    shard_dir = repository / "coverage/shards/1"
    shard_dir.mkdir(parents=True)
    (shard_dir / "shard-files.txt").write_text("tests/smoke/test_tax.py\n")
    sh_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest", "tests"],
            "part": "1",
            "shards": 2,
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    sh_grp = cast(Group, {"path": ".", "language": "python", "checks": [sh_gate]})
    assert (
        regression_reports.resolve_head_node(
            repository, sh_grp, sh_gate, "tests/smoke/test_tax.py", "test_total"
        )
        is None
    )
    assert fix_sha != base


def test_r12_and_newline_bun_pwd_cd_bun_junit_and_dart_space_platform(
    tmp_path: Path,
) -> None:
    root, work = tmp_path / "r12_s", tmp_path / "w12_s"
    for d in (root, work):
        (d / "tests").mkdir(parents=True)
        (d / "web/tests").mkdir(parents=True)
        (d / "dart/test/widgets").mkdir(parents=True)
        (d / "dart/test/browser").mkdir(parents=True)
    (work / "web/tests/checkout.test.ts").write_text('test("ok", () => {});\n')
    (work / "dart/test/widgets/w_test.dart").write_text(
        'void main() { test("ok", () {}); }\n'
    )

    pieces = regression_shell.split_shell_script(
        "python scripts/seed.py &&\npytest tests"
    )
    assert len(pieces) == 2 and pieces[0][1].startswith("&&")
    py_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "python scripts/seed.py &&\npytest tests"],
        },
    )
    py_grp = cast(Group, {"path": ".", "language": "python", "checks": [py_gate]})
    py_built = regression_commands.build_run(
        root, work, py_grp, py_gate, "tests/test_a.py", "test_x", "test_x"
    )
    assert py_built is not None and "&&" in py_built[0][2]

    bun_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'bun tests/seed.ts; cd "$PWD/web"; bun test',
            ],
        },
    )
    bun_grp = cast(Group, {"path": ".", "language": "javascript", "checks": [bun_gate]})
    bun_built = regression_commands.build_run(
        root, work, bun_grp, bun_gate, "web/tests/checkout.test.ts", "ok", "ok"
    )
    assert bun_built is not None
    assert "./tests/checkout.test.ts" in bun_built[0][2]
    assert "./web/tests/checkout.test.ts" not in bun_built[0][2]
    assert "--reporter=junit" in bun_built[0][2]

    missing_xml = tmp_path / "missing-bun.xml"
    verdict = regression_reports.judge_junit(
        missing_xml,
        1,
        "error: Cannot find module './new_mod'\n 0 pass\n 1 fail\n",
        "web/tests/checkout.test.ts",
        "ok",
        "deadbeef1234",
    )
    assert verdict is not None and "did not run and fail" in verdict

    dart_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "flutter test --machine test/widgets && "
                    "dart test --platform chrome --reporter=json test/browser"
                ),
            ],
        },
    )
    dart_grp = cast(Group, {"path": "dart", "language": "dart", "checks": [dart_gate]})
    dart_built = regression_commands.build_run(
        root, work, dart_grp, dart_gate, "dart/test/widgets/w_test.dart", "ok", "ok"
    )
    assert dart_built is not None
    assert "chrome" not in " ".join(dart_built[0])


def test_r12_xcode_shell_bundle_sync_group_workspace_and_swift_build_cfg(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, work = tmp_path / "r12_sw", tmp_path / "w12_sw"
    for d in (root, work):
        (d / "ios/Tests").mkdir(parents=True)
        (d / "ios/App.xcodeproj").mkdir(parents=True)
        (d / "ios/Runner.xcworkspace").mkdir(parents=True)
        (d / "spm/Tests/CartTests").mkdir(parents=True)
    pbx = (
        "/* Begin PBXFileSystemSynchronizedRootGroup section */\n"
        "BBB111 /* Tests */ = { isa = PBXFileSystemSynchronizedRootGroup; "
        'path = Tests; sourceTree = "<group>"; };\n'
        "/* Begin PBXNativeTarget section */\n"
        "AAA111 /* AppUnitTests */ = { isa = PBXNativeTarget; "
        "fileSystemSynchronizedGroups = ( BBB111 /* Tests */, ); "
        'name = AppUnitTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
    )
    for d in (root, work):
        (d / "ios/App.xcodeproj/project.pbxproj").write_text(pbx)
        (d / "ios/Tests/CheckoutTests.swift").write_text(
            "class CheckoutTests { func testTotal() {} }\n"
        )
        (d / "spm/Tests/CartTests/CartTests.swift").write_text(
            "class CartTests { func testSum() {} }\n"
        )
    (root / "ios/coverage").mkdir()
    (root / "ios/coverage/tests.xcresult").mkdir()
    (root / "ios/summary.json").write_text(
        json.dumps({"result": "Passed", "passedTests": 1, "failedTests": 0})
    )
    _stub_xcode_bundle(monkeypatch, "AppUnitTests", "CheckoutTests", "testTotal")
    monkeypatch.setenv("GITHUB_WORKSPACE", str(root.resolve()))
    xc_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "bundle=coverage/tests.xcresult; xcodebuild test "
                    '-workspace "$GITHUB_WORKSPACE/ios/Runner.xcworkspace" '
                    '-scheme Runner -resultBundlePath "$bundle"'
                ),
            ],
            "report": {"type": "xcode-tests", "tests": "summary.json"},
        },
    )
    xc_grp = cast(Group, {"path": "ios", "language": "swift", "checks": [xc_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, xc_grp, xc_gate, "ios/Tests/CheckoutTests.swift", "testTotal"
        )
        == "testTotal"
    )
    xc_built = regression_commands.build_run(
        root,
        work,
        xc_grp,
        xc_gate,
        "ios/Tests/CheckoutTests.swift",
        "testTotal",
        "testTotal",
    )
    assert xc_built is not None
    assert "-only-testing:AppUnitTests/CheckoutTests/testTotal" in xc_built[0][2]
    assert xc_built[1].get("GITHUB_WORKSPACE") == str(work.resolve())
    assert str(root.resolve()) not in xc_built[0][2]

    spm_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "swift build --configuration release && swift test --configuration debug",
            ],
        },
    )
    spm_grp = cast(Group, {"path": "spm", "language": "swift", "checks": [spm_gate]})
    spm_built = regression_commands.build_run(
        root,
        work,
        spm_grp,
        spm_gate,
        "spm/Tests/CartTests/CartTests.swift",
        "testSum",
        "testSum",
    )
    assert spm_built is not None
    assert "--configuration" in spm_built[0]
    assert spm_built[0][spm_built[0].index("--configuration") + 1] == "debug"


def test_r12_each_plan_tests_todo_inline_class_table_and_splice_defaults_all(
    repository: Path,
) -> None:
    write(repository, "src/tax.py", "def tax(x: int) -> int:\n    return x\n")
    write(repository, "src/cls_in.py", "def calc(x: int) -> int:\n    return x\n")
    write(
        repository,
        "web/cases.test.ts",
        'test.todo("applies cash");\ntest.each(["cash"])("each %s", () => {});\n',
    )
    base = commit(repository, "r12 order base")

    assert (
        plan_tests.missing_tests(repository, [("web/cases.test.ts", "each cash")]) == []
    )
    write(
        repository,
        PLAN,
        plan().replace(
            ROW,
            "- [ ] Pin: todo; `src/tax.py` → `web/cases.test.ts::applies cash`\n"
            "- [ ] Pin: cls_tbl; `src/cls_in.py` → `src/cls_in.py::TestCalc::test_calc`",
        ),
    )
    commit(repository, "r12 plan")
    write(
        repository,
        "src/cls_in.py",
        "import pytest\ndef calc(x: int) -> int:\n    return x\n"
        "class TestCalc:\n"
        "    CASES = [1, 2]\n"
        "    @pytest.mark.parametrize('x', CASES)\n"
        "    def test_calc(self, x: int) -> None:\n        assert calc(x) == x\n",
    )
    commit(repository, "inline class pin with table before refactor")
    write(repository, "src/tax.py", "def tax(x: int) -> int:\n    return x * 1\n")
    write(
        repository,
        "src/cls_in.py",
        "import pytest\ndef calc(x: int) -> int:\n    return int(x)\n"
        "class TestCalc:\n"
        "    CASES = [1, 2]\n"
        "    @pytest.mark.parametrize('x', CASES)\n"
        "    def test_calc(self, x: int) -> None:\n        assert calc(x) == x\n",
    )
    commit(repository, "refactor tax and cls_in")
    write(
        repository,
        "web/cases.test.ts",
        'test("applies cash", () => {});\ntest.each(["cash"])("each %s", () => {});\n',
    )
    commit(repository, "late runnable test replacing todo")

    with pytest.raises(ValueError) as exc:
        plan_order.order_problem(repository, base)
    msg = str(exc.value)
    assert "applies cash" in msg
    assert "test_calc" not in msg

    pre_src = (
        '__all__ = ["RATE"]\n'
        "RATE = 1\n"
        "def make_cart(price):\n    return price\n"
        "def test_r():\n    assert make_cart(RATE) == 2\n"
    )
    fix_src = (
        '__all__ = ["RATE"]\n'
        "RATE = 2\n"
        "def make_cart(price):\n    return price\n"
        "def test_r():\n    assert make_cart(RATE) == 2\n"
    )
    head_src = (
        '__all__ = ["RATE"]\n'
        "RATE = 2\n"
        "DEFAULT_PRICE = 1\n"
        "def make_cart(price=DEFAULT_PRICE):\n    return price\n"
        "def test_r():\n    assert make_cart() + RATE == 3\n"
    )
    spliced = py_test_splice.splice_python_tests(
        pre_src, head_src, {"test_r"}, fix_source=fix_src
    )
    assert spliced is not None
    assert "RATE = 1" in spliced and "RATE = 2" not in spliced
    assert spliced.index("DEFAULT_PRICE = 1") < spliced.index(
        "def make_cart(price=DEFAULT_PRICE):"
    )
    assert py_test_boundaries.has_py_test("def test_ok(): pass\n", "test_ok")


def test_r13_dot_pytest_addopts_and_shell_guard(
    repository: Path, tmp_path: Path
) -> None:
    import subprocess

    write(repository, "tests/.pytest.ini", "[pytest]\n")
    write(
        repository,
        "tests/smoke/test_tax.py",
        "class TestTax:\n    def test_total(self): assert True\n",
    )
    write(repository, "unit.ini", "[pytest]\n")
    write(repository, "int.ini", "[pytest]\naddopts = --junitxml=coverage/junit.xml\n")
    grp, dot_gate = _smoke_tax_gate(repository)
    assert (
        regression_reports.resolve_head_node(
            repository, grp, dot_gate, "tests/smoke/test_tax.py", "test_total"
        )
        == "TestTax::test_total"
    )

    work = tmp_path / "w13"
    (work / "tests/smoke").mkdir(parents=True)
    addopts_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "pytest -c unit.ini tests; pytest -c int.ini tests",
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    ab = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [addopts_gate]}),
        addopts_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "TestTax::test_total",
    )
    assert ab is not None and "int.ini" in " ".join(ab[0])

    marker = work / "ran.txt"
    seed_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "false &&\npytest tests"],
        },
    )
    sb = regression_commands.build_run(
        repository, work, grp, seed_gate, "tests/smoke/test_tax.py", "test_x", "test_x"
    )
    assert sb is not None and sb[0][0] == "sh"
    probe_script = sb[0][2].replace("pytest", f"touch {marker} && true")
    res = subprocess.run(["sh", "-c", probe_script], check=False, capture_output=True)
    assert res.returncode != 0 and not marker.exists()


def test_r13_dart_var_xcode_clean_todo_only_and_all_aug(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work = tmp_path / "w13b"
    for d in ("dart/test/widgets", "dart/test/browser", "ios/Tests"):
        (work / d).mkdir(parents=True)
    (work / "dart/test/widgets/w_test.dart").write_text(
        'void main() { test("ok", () {}); }\n'
    )
    d_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "platform=chrome; flutter test --machine test/widgets && "
                    'dart test --platform "$platform" --reporter=json test/browser'
                ),
            ],
        },
    )
    db = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": "dart", "language": "dart", "checks": [d_gate]}),
        d_gate,
        "dart/test/widgets/w_test.dart",
        "ok",
        "ok",
    )
    assert db is not None and "chrome" not in " ".join(db[0])

    (repository / "ios/Tests").mkdir(parents=True, exist_ok=True)
    (repository / "ios/Tests/CheckoutTests.swift").write_text(
        "class CheckoutTests { func testTotal() {} }\n"
    )
    (repository / "ios/coverage/tests.xcresult").mkdir(parents=True, exist_ok=True)
    (repository / "ios/summary.json").write_text(
        json.dumps({"result": "Passed", "passedTests": 1, "failedTests": 0})
    )
    _stub_xcode_bundle(monkeypatch, "Tests", "CheckoutTests", "testTotal")
    clean_xc = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "xcodebuild clean && bundle=coverage/tests.xcresult && "
                    'xcodebuild test -resultBundlePath "$bundle"'
                ),
            ],
            "report": {"type": "xcode-tests", "tests": "summary.json"},
        },
    )
    assert (
        regression_reports.resolve_head_node(
            repository,
            cast(Group, {"path": "ios", "language": "swift", "checks": [clean_xc]}),
            clean_xc,
            "ios/Tests/CheckoutTests.swift",
            "testTotal",
        )
        == "testTotal"
    )

    write(repository, "src/todo_mod.py", "def v(): return 1\n")
    base = commit(repository, "r13 base")
    write(
        repository,
        PLAN,
        plan().replace(
            ROW, "- [ ] Pin: todo; `src/todo_mod.py` → `web/todo.test.ts::only todo`"
        ),
    )
    commit(repository, "r13 plan")
    write(repository, "web/todo.test.ts", 'test.todo("only todo");\n')
    commit(repository, "add todo placeholder")
    write(repository, "src/todo_mod.py", "def v(): return 2\n")
    commit(repository, "refactor without runnable pin")
    assert plan_tests.missing_tests(
        repository, [("web/todo.test.ts", "only todo")]
    ) == ["web/todo.test.ts::only todo"]
    with pytest.raises(ValueError, match="only todo"):
        plan_order.order_problem(repository, base)

    pre_aug = (
        '__all__ = []\n__all__ += ["RATE"]\nRATE = 1\ndef test_r(): assert RATE == 2\n'
    )
    head_aug = (
        '__all__ = []\n__all__ += ["RATE"]\nRATE = 2\ndef test_r(): assert RATE == 2\n'
    )
    sp_aug = py_test_splice.splice_python_tests(pre_aug, head_aug, {"test_r"})
    assert sp_aug is not None and "RATE = 1" in sp_aug and "RATE = 2" not in sp_aug


def test_r14_pytest_root_last_writer_comment_guard_and_dart_single_runner(
    repository: Path, tmp_path: Path
) -> None:
    write(repository, "tests/pytest.ini", "[pytest]\n")
    write(repository, "tests/smoke/setup.cfg", "[flake8]\nmax-line-length = 88\n")
    write(
        repository,
        "tests/smoke/test_tax.py",
        "class TestTax:\n    def test_total(self): assert True\n",
    )
    grp, imp_gate = _smoke_tax_gate(repository)
    assert (
        regression_reports.resolve_head_node(
            repository, grp, imp_gate, "tests/smoke/test_tax.py", "test_total"
        )
        == "TestTax::test_total"
    )

    write(repository, "unit.ini", "[pytest]\n")
    write(
        repository,
        "tests/.pytest.ini",
        "[pytest]\naddopts = --junitxml=coverage/junit.xml -p myplug\n",
    )
    (repository / "tests/pytest.ini").unlink()
    work = tmp_path / "w14"
    (work / "tests/smoke").mkdir(parents=True)
    (work / "tests/.pytest.ini").write_text(
        "[pytest]\naddopts = --junitxml=coverage/junit.xml -p myplug\n"
    )
    nested_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "pytest -c unit.ini tests && pytest tests"],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    nb = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [nested_gate]}),
        nested_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "TestTax::test_total",
    )
    assert nb is not None
    assert "unit.ini" not in " ".join(nb[0]) and "-p myplug" in " ".join(nb[0])

    write(repository, "int.ini", "[pytest]\n")
    both_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "pytest -c unit.ini --junitxml=coverage/junit.xml tests && "
                    "pytest -c int.ini --junitxml=coverage/junit.xml tests"
                ),
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    bb = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [both_gate]}),
        both_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "TestTax::test_total",
    )
    assert bb is not None and "int.ini" in " ".join(bb[0])

    comment_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "false && # load fixtures\npytest tests"],
        },
    )
    cb = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [comment_gate]}),
        comment_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "TestTax::test_total",
    )
    assert cb is not None
    marker = tmp_path / "r14_ran"
    probe = cb[0][2].replace("pytest", f"touch {marker} && true")
    res = subprocess.run(["sh", "-c", probe], cwd=work, check=False)
    assert res.returncode != 0 and not marker.exists()

    (work / "dart/test/widgets").mkdir(parents=True)
    (work / "dart/test/widgets/w_test.dart").write_text(
        'void main() { test("ok", () {}); }\n'
    )
    single_flutter = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "mkdir -p coverage && flutter test --platform chrome --machine test/widgets",
            ],
        },
    )
    fb = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": "dart", "language": "dart", "checks": [single_flutter]}),
        single_flutter,
        "dart/test/widgets/w_test.dart",
        "ok",
        "ok",
    )
    assert fb is not None and "chrome" in " ".join(fb[0])


def test_r14_swift_cd_rm_sync_exceptions_todo_self_fixture_and_all(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work = tmp_path / "w14s"
    (repository / "ios/Tests").mkdir(parents=True, exist_ok=True)
    (repository / "ios/Tests/CheckoutTests.swift").write_text(
        "class CheckoutTests { func testTotal() {} }\n"
    )
    (repository / "ios/coverage/tests.xcresult").mkdir(parents=True, exist_ok=True)
    (repository / "ios/coverage/summary.json").write_text(
        json.dumps({"result": "Passed", "passedTests": 1, "failedTests": 0})
    )
    _stub_xcode_bundle(monkeypatch, "Tests", "CheckoutTests", "testTotal")
    cd_xc = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    'cd ios && bundle="$PWD/coverage/tests.xcresult" && '
                    'rm -rf "$bundle" && xcodebuild test -resultBundlePath "$bundle"'
                ),
            ],
            "report": {"type": "xcode-tests", "tests": "ios/coverage/summary.json"},
        },
    )
    assert (
        regression_reports.resolve_head_node(
            repository,
            cast(Group, {"path": ".", "language": "swift", "checks": [cd_xc]}),
            cd_xc,
            "ios/Tests/CheckoutTests.swift",
            "testTotal",
        )
        == "testTotal"
    )

    monkeypatch.setenv("CI_PROJECT_DIR", str(repository.resolve()))
    (work / "ios/Tests").mkdir(parents=True, exist_ok=True)
    (work / "ios/Tests/CheckoutTests.swift").write_text(
        "class CheckoutTests { func testTotal() {} }\n"
    )
    ci_xc = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    'bundle="$CI_PROJECT_DIR/ios/coverage/tests.xcresult" && '
                    'rm -rf "$bundle" && xcodebuild test -resultBundlePath "$bundle"'
                ),
            ],
        },
    )
    xb = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": ".", "language": "swift", "checks": [ci_xc]}),
        ci_xc,
        "ios/Tests/CheckoutTests.swift",
        "testTotal",
        "testTotal",
    )
    assert xb is not None and "rm -rf" not in " ".join(xb[0])
    assert xb[1].get("CI_PROJECT_DIR") == str(work.resolve())

    (repository / "Modules/Cart/Tests/CartTests").mkdir(parents=True)
    (work / "Modules/Cart/Tests/CartTests").mkdir(parents=True)
    (work / "Modules/Cart/Tests/CartTests/CartTests.swift").write_text(
        "class CartTests { func testTotal() {} }\n"
    )
    cd_spm = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "swift build --package-path Modules/Cart && cd Modules/Cart && swift test --configuration debug",
            ],
        },
    )
    sb = regression_commands.build_run(
        repository,
        work,
        cast(Group, {"path": ".", "language": "swift", "checks": [cd_spm]}),
        cd_spm,
        "Modules/Cart/Tests/CartTests/CartTests.swift",
        "testTotal",
        "testTotal",
    )
    assert sb is not None and (
        sb[2].resolve() == (work / "Modules/Cart").resolve()
        or "Modules/Cart" in " ".join(sb[0])
    )

    pbx_sync = (
        "FR01 = { isa = PBXFileReference; path = Other/CheckoutTests.swift; };\n"
        "BF01 = { isa = PBXBuildFile; fileRef = FR01; };\n"
        "SP01 = { isa = PBXSourcesBuildPhase; files = (BF01,); };\n"
        "SG01 = { isa = PBXFileSystemSynchronizedRootGroup; path = Tests; };\n"
        "SG02 = { isa = PBXFileSystemSynchronizedRootGroup; path = Shopping/Tests; };\n"
        'NT01 = { isa = PBXNativeTarget; buildPhases = (SP01,); name = LegacyTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        'NT02 = { isa = PBXNativeTarget; fileSystemSynchronizedGroups = (SG01,); name = RootTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        'NT03 = { isa = PBXNativeTarget; fileSystemSynchronizedGroups = (SG02,); name = ShoppingTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
    )
    assert (
        regression_swift._pbxproj_target(pbx_sync, "Shopping/Tests/CheckoutTests.swift")
        == "ShoppingTests"
    )
    pbx_exc = (
        "EX01 = { isa = PBXFileSystemSynchronizedBuildFileExceptionSet; membershipExceptions = (CheckoutTests.swift,); target = NT10; };\n"
        "SG10 = { isa = PBXFileSystemSynchronizedRootGroup; exceptions = (EX01,); path = Tests; };\n"
        'NT10 = { isa = PBXNativeTarget; fileSystemSynchronizedGroups = (SG10,); name = ExcludedTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        'NT11 = { isa = PBXNativeTarget; fileSystemSynchronizedGroups = (SG10,); name = ActiveTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
    )
    assert (
        regression_swift._pbxproj_target(pbx_exc, "Tests/CheckoutTests.swift")
        == "ActiveTests"
    )


def test_r14_todo_comment_self_table_fixture_order_and_starred_all(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "src/todo2.py", "def v(): return 1\n")
    base = commit(repository, "r14 todo base")
    write(
        repository,
        PLAN,
        plan().replace(
            ROW,
            "- [ ] Pin: todo comment; `src/todo2.py` → `web/todo2.test.ts::applies cash`",
        ),
    )
    commit(repository, "r14 plan")
    write(
        repository,
        "web/todo2.test.ts",
        'test.todo(/* pending pricing fixture */ "applies cash");\n',
    )
    commit(repository, "r14 todo comment placeholder")
    write(repository, "src/todo2.py", "def v(): return 2\n")
    commit(repository, "r14 refactor")
    with pytest.raises(ValueError, match="applies cash"):
        plan_order.order_problem(repository, base)

    cls_before = "class Cart:\n    def total(self, x):\n        return x * 2\n"
    cls_after = (
        "class Cart:\n"
        "    CASES = [(1, 2)]\n"
        "    def total(self, x):\n"
        "        return x * 2\n"
        "    def test_total(self):\n"
        "        for x, want in self.CASES:\n"
        "            assert self.total(x) == want\n"
    )
    assert test_boundaries.same_non_test_code(
        "src/cart.py", cls_before, cls_after, {"test_total"}
    )

    pre_fx = (
        "import pytest\ndef total(): return 1\ndef test_r(cart): assert total() == 2\n"
    )
    head_fx = (
        "import pytest\n"
        "def total(): return 2\n"
        "def test_r(cart): assert total() == cart\n"
        "DEFAULT_PRICE = 2\n"
        "@pytest.fixture\n"
        "def cart(price=DEFAULT_PRICE):\n"
        "    return price\n"
    )
    sp_fx = py_test_splice.splice_python_tests(pre_fx, head_fx, {"test_r"})
    assert sp_fx is not None
    assert sp_fx.index("DEFAULT_PRICE = 2") < sp_fx.index(
        "def cart(price=DEFAULT_PRICE):"
    )

    pre_star = 'COMMON_EXPORTS = []\n__all__ = [*COMMON_EXPORTS, "RATE"]\nRATE = 1\ndef test_r(): assert RATE == 2\n'
    head_star = 'COMMON_EXPORTS = []\n__all__ = [*COMMON_EXPORTS, "RATE"]\nRATE = 2\ndef test_r(): assert RATE == 2\n'
    sp_star = py_test_splice.splice_python_tests(pre_star, head_star, {"test_r"})
    assert sp_star is not None and "RATE = 1" in sp_star and "RATE = 2" not in sp_star

    bun_work = tmp_path / "bun_imp_err"
    (bun_work / "web/tests").mkdir(parents=True)
    (bun_work / "web/tests/checkout.test.ts").write_text('test("ok", () => {});\n')
    fake_bun = tmp_path / "fake_bun.sh"
    fake_bun.write_text(
        "#!/bin/sh\nprintf 'error: Cannot find module ./new_mod\\n 0 pass\\n 1 fail\\n'\nexit 1\n"
    )
    fake_bun.chmod(0o755)
    b_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["bun", "test"],
        },
    )
    b_grp = cast(Group, {"path": ".", "language": "javascript", "checks": [b_gate]})
    target = regression_red.Target(
        "web/tests/checkout.test.ts",
        "ok",
        "ok",
        frozenset({"web/src.ts"}),
        "deadbeef1234",
        b_grp,
        b_gate,
    )

    def _fake_build(
        *_args: object, **_kw: object
    ) -> tuple[list[str], dict[str, str], Path]:
        return ([str(fake_bun)], {}, bun_work)

    monkeypatch.setattr(regression_red, "build_run", _fake_build)
    verdict = regression_red._run_one_target(repository, bun_work, target, 10.0)
    assert verdict is not None and "did not run and fail" in verdict
