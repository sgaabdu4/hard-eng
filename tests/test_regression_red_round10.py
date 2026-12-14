"""Red-first regressions for round-10 challenge findings (#1106)."""

import json
import subprocess
from pathlib import Path
from typing import cast

import plan_order
import py_test_splice
import pytest
import regression_commands
import regression_red
import regression_reports
from conftest import commit
from gate_config import Gate, Group
from test_plan_order import PLAN, ROW, plan, write


def _bun_group(path: str = "web") -> tuple[Group, Gate]:
    gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["bun", "test"],
            "report": {"type": "lcov-tests", "tests": "bun.xml"},
        },
    )
    return cast(Group, {"path": path, "language": "javascript", "checks": [gate]}), gate


def test_r10_xcode_identity_concat_dart_streams_and_no_suffix_match(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "r10_rep"
    (root / "ios/Tests").mkdir(parents=True)
    (root / "ios/Tests/TaxTests.swift").write_text(
        "class TaxTests { func testTax() {} }\n"
    )
    (root / "ios/xcode-tests.json").write_text(
        json.dumps({"result": "Passed", "passedTests": 3, "failedTests": 0})
    )
    xc_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["xcodebuild", "test"],
            "report": {"type": "xcode-tests", "tests": "xcode-tests.json"},
        },
    )
    xc_group = cast(Group, {"path": "ios", "language": "swift", "checks": [xc_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, xc_group, xc_gate, "ios/Tests/TaxTests.swift", "testTax"
        )
        is None
    )
    (root / "ios/tests.xcresult").mkdir()
    xc_bundle_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["xcodebuild", "test", "-resultBundlePath", "tests.xcresult"],
            "report": {"type": "xcode-tests", "tests": "xcode-tests.json"},
        },
    )
    xc_bundle_group = cast(
        Group, {"path": "ios", "language": "swift", "checks": [xc_bundle_gate]}
    )
    xc_nodes = json.dumps(
        {
            "testNodes": [
                {
                    "name": "Tests.xctest",
                    "nodeType": "Unit test bundle",
                    "children": [
                        {
                            "name": "TaxTests",
                            "nodeType": "Test Suite",
                            "children": [
                                {
                                    "name": "testTax()",
                                    "nodeIdentifier": "TaxTests/testTax()",
                                    "nodeType": "Test Case",
                                    "result": "Passed",
                                }
                            ],
                        }
                    ],
                }
            ]
        }
    )

    def _fake_xc(cmd: list[str], **_kw: object) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 0, stdout=xc_nodes, stderr="")

    monkeypatch.setattr(regression_reports.subprocess, "run", _fake_xc)
    assert (
        regression_reports.resolve_head_node(
            root, xc_bundle_group, xc_bundle_gate, "ios/Tests/TaxTests.swift", "testTax"
        )
        == "testTax"
    )

    (root / "dart_pkg/test").mkdir(parents=True)
    (root / "dart_pkg/test/a_test.dart").write_text(
        'void main() { test("works", () {}); }\n'
    )
    (root / "dart_pkg/dart-tests.json").write_text(
        '{"type":"start"}\n'
        '{"type":"suite","suite":{"id":0,"path":"test/a_test.dart"}}\n'
        '{"type":"testStart","test":{"id":1,"suiteID":0,"name":"works"}}\n'
        '{"type":"testDone","testID":1,"result":"success","skipped":false,"hidden":false}\n'
        '{"type":"done","success":true}\n'
        '{"type":"start"}\n'
        '{"type":"suite","suite":{"id":0,"path":"test/b_test.dart"}}\n'
        '{"type":"testStart","test":{"id":1,"suiteID":0,"name":"refund works"}}\n'
        '{"type":"testDone","testID":1,"result":"success","skipped":false,"hidden":false}\n'
        '{"type":"done","success":true}\n'
    )
    dart_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["flutter", "test"],
            "report": {"type": "dart-tests", "tests": "dart-tests.json"},
        },
    )
    dart_group = cast(
        Group, {"path": "dart_pkg", "language": "dart", "checks": [dart_gate]}
    )
    assert (
        regression_reports.resolve_head_node(
            root, dart_group, dart_gate, "dart_pkg/test/a_test.dart", "works"
        )
        == "works"
    )
    assert (
        regression_reports.resolve_head_node(
            root, dart_group, dart_gate, "dart_pkg/test/b_test.dart", "works"
        )
        is None
    )

    (root / "web/tests").mkdir(parents=True)
    (root / "web/tests/a.test.ts").write_text('test("works", () => {});\n')
    (root / "web/bun.xml").write_text(
        '<testsuite file="tests/a.test.ts">'
        '<testcase name="refund works" classname="" file="tests/a.test.ts"/></testsuite>\n'
    )
    bun_group, bun_gate = _bun_group()
    assert (
        regression_reports.resolve_head_node(
            root, bun_group, bun_gate, "web/tests/a.test.ts", "works"
        )
        is None
    )
    bare_gate = cast(Gate, {"name": "tests", "role": "tests", "command": ["pytest"]})
    bare_group = cast(Group, {"path": ".", "language": "python", "checks": [bare_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, bare_group, bare_gate, "tests/test_a.py", "test_x"
        )
        is None
    )


def test_r10_different_score_pytest_fallback_class_resolution_and_cleanups(
    repository: Path,
) -> None:
    write(repository, "app.py", "def total(): return 1\n")
    write(
        repository,
        "tests/test_checkout.py",
        "class TestTax:\n    def test_total(self): assert True\n",
    )
    base = commit(repository, "r10 base")
    write(repository, "app.py", "def total(): return 2\n")
    fix_sha = commit(repository, "fix checkout")
    (repository / "unit.xml").write_text(
        '<testsuite><testcase classname="tests.test_unit" name="test_u"/></testsuite>\n'
    )
    (repository / "int.xml").write_text(
        '<testsuite><testcase classname="tests.test_checkout.TestTax" name="test_total"/></testsuite>\n'
    )
    u_gate = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": ["pytest", "-c", "unit.ini", "tests"],
            "report": {"type": "python-tests", "tests": "unit.xml"},
        },
    )
    i_gate = cast(
        Gate,
        {
            "name": "integration",
            "role": "tests",
            "command": ["pytest", "-c", "int.ini"],
            "report": {"type": "python-tests", "tests": "int.xml"},
        },
    )
    grp = cast(Group, {"path": ".", "language": "python", "checks": [u_gate, i_gate]})
    cand = plan_order.RegressionCandidate(
        "tests/test_checkout.py",
        "test_total",
        "test_total",
        frozenset({"app.py"}),
        fix_sha,
    )
    assert not hasattr(regression_red, "_owner_for")
    targets = regression_red._targets(
        repository, base, [grp], [], None, None, candidates=[cand]
    )
    assert len(targets) == 1
    assert targets[0].gate["name"] == "integration"
    assert targets[0].node == "TestTax::test_total"


def test_r10_mixed_conftest_param_dup_ids_and_destructured_standalone_js(
    repository: Path,
) -> None:
    write(repository, "src/tax.py", "def tax(): return 1\n")
    write(
        repository,
        "tests/test_mixed.py",
        "import pytest\n"
        "@pytest.mark.parametrize('kind', ['cash'])\n"
        "def test_total(kind, region):\n    assert kind and region\n",
    )
    write(
        repository,
        "tests/test_dup.py",
        "import pytest\n"
        "@pytest.mark.parametrize('x', [pytest.param(1, id='cash')])\n"
        "def test_total(x):\n    assert x\n",
    )
    write(
        repository,
        "web/destr.test.ts",
        'const rows = [{ kind: "coupon", fallback: "cash" }];\n'
        "for (const { kind } of rows) {\n"
        "  test(`applies ${kind}`, () => {});\n"
        "}\n"
        'const mode = "coupon";\n'
        "test(`uses ${mode}`, () => {});\n",
    )
    base = commit(repository, "r10 param/js base")
    write(
        repository,
        PLAN,
        plan().replace(
            ROW,
            "- [ ] Pin: mixed; `src/tax.py` → `tests/test_mixed.py::test_total[cash-US]`\n"
            "- [ ] Pin: dup; `src/tax.py` → `tests/test_dup.py::test_total[cash1]`\n"
            "- [ ] Pin: destr; `src/tax.py` → `web/destr.test.ts::applies cash`\n"
            "- [ ] Pin: standalone; `src/tax.py` → `web/destr.test.ts::uses cash`",
        ),
    )
    commit(repository, "plan r10 pins")
    write(repository, "src/tax.py", "def tax(): return 2\n")
    commit(repository, "refactor tax")
    write(
        repository,
        "tests/test_dup.py",
        "import pytest\n"
        "@pytest.mark.parametrize('x', [pytest.param(1, id='cash'), pytest.param(2, id='cash')])\n"
        "def test_total(x):\n    assert x\n",
    )
    write(
        repository,
        "web/destr.test.ts",
        'const rows = [{ kind: "coupon", fallback: "cash" }, { kind: "cash", fallback: "coupon" }];\n'
        "for (const { kind } of rows) {\n"
        "  test(`applies ${kind}`, () => {});\n"
        "}\n"
        'const mode = "cash";\n'
        "test(`uses ${mode}`, () => {});\n",
    )
    commit(repository, "late r10 pins")
    with pytest.raises(ValueError) as exc:
        plan_order.order_problem(repository, base)
    msg = str(exc.value)
    assert "test_total[cash-US]" in msg
    assert "test_total[cash1]" in msg
    assert "applies cash" in msg
    assert "uses cash" in msg


def test_r10_transitive_prod_const_test_helper_splice_bun_dart_and_swift_flags(
    tmp_path: Path,
) -> None:
    pre_src = (
        "BASE_RATE = 1\n"
        "RATE = BASE_RATE\n"
        "def calc():\n    return RATE\n"
        "def test_r():\n    assert calc() == 2\n"
    )
    head_src = (
        "BASE_RATE = 2\n"
        "RATE = BASE_RATE\n"
        "def calc():\n    return RATE\n"
        "def make_cart():\n    return BASE_RATE\n"
        "def test_r():\n    assert calc() == make_cart()\n"
    )
    spliced = py_test_splice.splice_python_tests(pre_src, head_src, {"test_r"})
    assert spliced is not None
    assert "BASE_RATE = 1" in spliced and "BASE_RATE = 2" not in spliced
    assert "def make_cart():" in spliced

    root, work = tmp_path / "r10_c", tmp_path / "w10_c"
    for d in (root, work):
        (d / "web/tests/fixtures").mkdir(parents=True)
        (d / "dart_app/test").mkdir(parents=True)
        (d / "spm/Tests/CartTests").mkdir(parents=True)
    (root / "dart_app/test/config.json").write_text("{}\n")
    (work / "spm/Tests/CartTests/CartTests.swift").write_text(
        "class CartTests { func testSum() {} }\n"
    )

    bun_seed = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export FIXTURE_DIR="$PWD/tests/fixtures"; bun tests/seed.ts; bun test',
            ],
        },
    )
    web_g = cast(Group, {"path": "web", "language": "javascript", "checks": [bun_seed]})
    b_built = regression_commands.build_run(
        root, work, web_g, bun_seed, "web/tests/a.test.ts", "works", "works"
    )
    assert b_built is not None and b_built[0][0] == "sh"
    script = b_built[0][2]
    assert "export FIXTURE_DIR=" in script and script.index(
        "FIXTURE_DIR="
    ) < script.index("seed.ts")

    fl_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'flutter test --dart-define-from-file="$PWD/test/config.json"',
            ],
        },
    )
    fl_g = cast(Group, {"path": "dart_app", "language": "dart", "checks": [fl_gate]})
    assert "dart_app/test/config.json" in regression_commands.setup_overlay_paths(
        root, fl_g, fl_gate
    )
    fl_built = regression_commands.build_run(
        root, work, fl_g, fl_gate, "dart_app/test/a_test.dart", "works", "works"
    )
    assert fl_built is not None
    joined = " ".join(fl_built[0])
    assert "$PWD" not in joined
    assert str((work / "dart_app/test/config.json").resolve()) in joined

    sw_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "swift",
                "test",
                "--skip-update",
                "--disable-automatic-resolution",
            ],
        },
    )
    sw_g = cast(Group, {"path": "spm", "language": "swift", "checks": [sw_gate]})
    sw_built = regression_commands.build_run(
        root,
        work,
        sw_g,
        sw_gate,
        "spm/Tests/CartTests/CartTests.swift",
        "testSum",
        "testSum",
    )
    assert sw_built is not None
    assert "--skip-update" in sw_built[0]
    assert "--disable-automatic-resolution" in sw_built[0]


def test_r10_nested_bun_reversed_classname_stacked_dups_asi_and_prod_helper_chain(
    tmp_path: Path,
) -> None:
    import py_test_boundaries
    import test_boundaries

    root = tmp_path / "r10_edge"
    (root / "web/tests").mkdir(parents=True)
    (root / "web/tests/nested.test.ts").write_text(
        'describe("cart", () => {\n  describe("coupon", () => {\n    test("discounts", () => {});\n  });\n});\n'
    )
    (root / "web/bun.xml").write_text(
        '<testsuite file="tests/nested.test.ts">'
        '<testcase name="discounts" classname="coupon &gt; cart" file="tests/nested.test.ts"/></testsuite>\n'
    )
    bun_group, bun_gate = _bun_group()
    assert (
        regression_reports.resolve_head_node(
            root, bun_group, bun_gate, "web/tests/nested.test.ts", "discounts"
        )
        == "discounts"
    )

    stacked = (
        "import pytest\n"
        "@pytest.mark.parametrize('region', ['US'])\n"
        "@pytest.mark.parametrize('x', [pytest.param(1, id='cash'), pytest.param(2, id='cash')])\n"
        "def test_s(x, region): assert x and region\n"
    )
    assert py_test_boundaries.has_py_test(stacked, "test_s[cash1-US]")
    assert not py_test_boundaries.has_py_test(stacked, "test_s[cash-US1]")

    asi_js = (
        'const mode = "coupon"\nconst other = "cash"\ntest(`uses ${mode}`, () => {})\n'
    )
    assert test_boundaries.match_test_title(asi_js, "uses cash", is_dart=False) is None
    assert (
        test_boundaries.match_test_title(asi_js, "uses coupon", is_dart=False)
        == "uses coupon"
    )

    pre_p = "def calc():\n    return 1\ndef test_c():\n    assert calc() == 2\n"
    head_p = (
        "def helper_b():\n    return 2\n"
        "def helper_a():\n    return helper_b()\n"
        "def calc():\n    return helper_a()\n"
        "def test_c():\n    assert calc() == helper_b()\n"
    )
    sp = py_test_splice.splice_python_tests(pre_p, head_p, {"test_c"})
    assert (
        sp is not None and "def helper_b():" not in sp and "def helper_a():" not in sp
    )
