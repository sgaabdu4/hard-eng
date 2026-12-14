"""Red-first regressions for round-15 review findings (#1106)."""

import json
from pathlib import Path
from typing import cast

import plan_order
import py_test_splice
import pytest
import regression_commands
import regression_red
import regression_reports
import regression_swift
from conftest import commit
from gate_config import Gate, Group
from test_plan_order import PLAN, ROW, plan, write


def test_r15_flutter_xcode_template_and_ci_project_dir_rebase(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, work = tmp_path / "r15", tmp_path / "w15"
    for d in (root, work):
        (d / "ios/RunnerTests").mkdir(parents=True)
        (d / "web/tests").mkdir(parents=True)
        (d / "tests").mkdir(parents=True)
    (work / "ios/RunnerTests/CartTests.swift").write_text(
        "class CartTests { func testTax() {} }\n"
    )
    (work / "web/tests/checkout.test.ts").write_text('test("ok", () => {});\n')
    tmpl = json.loads(
        (
            Path(__file__).resolve().parents[1]
            / ".agents/skills/he/templates/hard-eng.swift.json"
        ).read_text()
    )
    xc_gate = cast(Gate, tmpl["packages"][0]["checks"][1])
    ios_grp = cast(Group, {"path": "ios", "language": "swift", "checks": [xc_gate]})
    xb = regression_commands.build_run(
        root,
        work,
        ios_grp,
        xc_gate,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert xb is not None and xb[0][:2] == ["sh", "-c"]
    assert '"$@"' in xb[0][2] and '"$destination"' in xb[0][2]
    assert "rm -rf coverage/tests.xcresult" not in xb[0][2]
    assert "-only-testing:RunnerTests/CartTests/testTax" in xb[0][2]

    monkeypatch.setenv("CI_PROJECT_DIR", str(root.resolve()))
    bun_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", 'rm -rf "$CI_PROJECT_DIR/coverage" && bun test'],
        },
    )
    bb = regression_commands.build_run(
        root,
        work,
        cast(Group, {"path": "web", "language": "javascript", "checks": [bun_gate]}),
        bun_gate,
        "web/tests/checkout.test.ts",
        "ok",
        "ok",
    )
    assert bb is not None and bb[1].get("CI_PROJECT_DIR") == str(work.resolve())

    py_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'rm -rf "$CI_PROJECT_DIR/coverage" && pytest tests',
            ],
        },
    )
    pb = regression_commands.build_run(
        root,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [py_gate]}),
        py_gate,
        "tests/test_a.py",
        "test_x",
        "test_x",
    )
    assert pb is not None and pb[1].get("CI_PROJECT_DIR") == str(work.resolve())


def test_r15_pytest_live_writer_override_common_root_and_env_suite(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, work = tmp_path / "r15_py", tmp_path / "w15_py"
    for d in (root, work):
        (d / "tests/smoke").mkdir(parents=True)
        (d / "tests/unit").mkdir(parents=True)
    (root / "pyproject.toml").write_text(
        '[tool.pytest.ini_options]\naddopts = "--junitxml=coverage/junit.xml"\n'
    )
    (work / "pyproject.toml").write_text("[tool.pytest.ini_options]\n")
    live_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "MODE=unit pytest --junitxml=coverage/junit.xml tests && MODE=int pytest tests",
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    lb = regression_commands.build_run(
        root,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [live_gate]}),
        live_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "test_total",
    )
    assert lb is not None and lb[1].get("MODE") == "int"

    ov_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "MODE=unit pytest tests && "
                    "MODE=integration pytest -o 'addopts=--junitxml=coverage/junit.xml' tests"
                ),
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    ob = regression_commands.build_run(
        root,
        work,
        cast(Group, {"path": ".", "language": "python", "checks": [ov_gate]}),
        ov_gate,
        "tests/smoke/test_tax.py",
        "test_total",
        "test_total",
    )
    assert ob is not None and ob[1].get("MODE") == "integration"

    (root / "tests/pytest.ini").write_text("[pytest]\n")
    (root / "tests/smoke/pytest.ini").write_text("[pytest]\n")
    (root / "tests/unit/pytest.ini").write_text("[pytest]\n")
    (root / "tests/smoke/test_tax.py").write_text(
        "class TestTax:\n    def test_total(self): assert True\n"
    )
    (root / "coverage").mkdir(exist_ok=True)
    (root / "coverage/junit.xml").write_text(
        '<testsuite><testcase classname="smoke.test_tax.TestTax" name="test_total"/></testsuite>\n'
    )
    shared_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "pytest",
                "tests/smoke",
                "tests/unit",
                "--junitxml=coverage/junit.xml",
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    assert (
        regression_reports.resolve_head_node(
            root,
            cast(Group, {"path": ".", "language": "python", "checks": [shared_gate]}),
            shared_gate,
            "tests/smoke/test_tax.py",
            "test_total",
        )
        == "TestTax::test_total"
    )

    monkeypatch.setenv("TEST_SUITE", "tests")
    env_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'pytest "$TEST_SUITE" --junitxml=coverage/junit.xml',
            ],
            "report": {"type": "python-tests", "tests": "coverage/junit.xml"},
        },
    )
    env_grp = cast(Group, {"path": ".", "language": "python", "checks": [env_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, env_grp, env_gate, "tests/smoke/test_tax.py", "test_total"
        )
        == "TestTax::test_total"
    )
    assert regression_red._gate_positional_paths(root, env_grp, env_gate)


def test_r15_dart_two_flutter_xcode_nested_braces_bun_script_and_pin_guard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, work = tmp_path / "r15_d", tmp_path / "w15_d"
    for d in ("dart/test/widgets", "dart/test/web_widgets", "web/tests"):
        (root / d).mkdir(parents=True)
        (work / d).mkdir(parents=True)
    (work / "dart/test/web_widgets/web_test.dart").write_text(
        'void main() { test("web ok", () {}); }\n'
    )
    (work / "dart/test/web_widgets/ann_test.dart").write_text(
        '@TestOn("browser")\nvoid main() { test("ann ok", () {}); }\n'
    )
    two_flutter = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                (
                    "flutter test --machine test/widgets && "
                    "flutter test --platform chrome --machine test/web_widgets"
                ),
            ],
        },
    )
    d_grp = cast(Group, {"path": "dart", "language": "dart", "checks": [two_flutter]})
    fb1 = regression_commands.build_run(
        root,
        work,
        d_grp,
        two_flutter,
        "dart/test/web_widgets/web_test.dart",
        "web ok",
        "web ok",
    )
    assert fb1 is not None and "flutter" in fb1[0][0] and "chrome" in " ".join(fb1[0])
    fb2 = regression_commands.build_run(
        root,
        work,
        d_grp,
        two_flutter,
        "dart/test/web_widgets/ann_test.dart",
        "ann ok",
        "ann ok",
    )
    assert fb2 is not None and "flutter" in fb2[0][0] and "chrome" in " ".join(fb2[0])

    pbx_nested = (
        "FR01 = { isa = PBXFileReference; path = Tests/CheckoutTests.swift; };\n"
        "BF01 = { isa = PBXBuildFile; fileRef = FR01; };\n"
        "SP01 = { isa = PBXSourcesBuildPhase; files = (BF01,); };\n"
        "SG01 = { isa = PBXFileSystemSynchronizedRootGroup; explicitFileTypes = {}; path = Shopping/Tests; };\n"
        'NT01 = { isa = PBXNativeTarget; buildPhases = (SP01,); name = LegacyTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        'NT02 = { isa = PBXNativeTarget; fileSystemSynchronizedGroups = (SG01,); name = AppUnitTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
    )
    assert (
        regression_swift._pbxproj_target(
            pbx_nested, "Shopping/Tests/CheckoutTests.swift"
        )
        == "AppUnitTests"
    )

    (root / "web/package.json").write_text(
        json.dumps({"scripts": {"test:coverage": "mkdir -p coverage && bun test"}})
    )
    (work / "web/tests/a.test.ts").write_text('test("ok", () => {});\n')
    script_gate = cast(
        Gate,
        {"name": "tests", "role": "tests", "command": ["bun", "run", "test:coverage"]},
    )
    b_grp = cast(
        Group, {"path": "web", "language": "javascript", "checks": [script_gate]}
    )
    assert regression_commands.supported_runner(root / "web", b_grp, script_gate)
    bb = regression_commands.build_run(
        root, work, b_grp, script_gate, "web/tests/a.test.ts", "ok", "ok"
    )
    assert bb is not None and "./tests/a.test.ts" in " ".join(bb[0])

    called = False

    def _boom(*_a: object, **_kw: object) -> bool:
        nonlocal called
        called = True
        return True

    monkeypatch.setattr(regression_red, "_gate_eligible", _boom)
    assert (
        regression_red._targets(root, "HEAD", [b_grp], [], None, None, candidates=[])
        == []
    )
    assert not called


def test_r15_skip_comment_missing_class_and_static_all_unpack(
    repository: Path,
) -> None:
    write(repository, "src/m.py", "def v(): return 1\n")
    write(
        repository,
        "tests/test_tax.py",
        "class TestTax:\n    def test_total(self): pass\n",
    )
    base = commit(repository, "r15 base")
    write(
        repository,
        PLAN,
        plan().replace(
            ROW,
            "- [ ] Pin: skip; `src/m.py` → `web/s.test.ts::applies cash`\n"
            "- [ ] Pin: comment; `src/m.py` → `tests/test_c.py::test_total`\n"
            "- [ ] Pin: wrong class; `src/m.py` → `tests/test_tax.py::TestVat::test_total`",
        ),
    )
    commit(repository, "r15 plan")
    write(repository, "web/s.test.ts", 'test.skip("applies cash", () => {});\n')
    write(repository, "tests/test_c.py", "# TODO: add test_total\n")
    commit(repository, "r15 placeholders")
    write(repository, "src/m.py", "def v(): return 2\n")
    commit(repository, "r15 refactor")
    write(repository, "web/s.test.ts", 'test("applies cash", () => {});\n')
    write(repository, "tests/test_c.py", "def test_total(): pass\n")
    commit(repository, "r15 late real tests")
    with pytest.raises(ValueError) as exc:
        plan_order.order_problem(repository, base)
    msg = str(exc.value)
    assert "applies cash" in msg
    assert "test_c.py::test_total" in msg
    assert "TestVat::test_total" in msg

    pre_src = (
        'COMMON_EXPORTS = ["RATE"]\n'
        '__all__ = [*COMMON_EXPORTS, "format_price"]\n'
        "RATE = 1\n"
        "def format_price(x): return x * RATE\n"
        "def test_r(): assert RATE == 2\n"
    )
    head_src = pre_src.replace("RATE = 1", "RATE = 2")
    spliced = py_test_splice.splice_python_tests(pre_src, head_src, {"test_r"})
    assert spliced is not None and "RATE = 1" in spliced and "RATE = 2" not in spliced
