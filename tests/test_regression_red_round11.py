"""Red-first regressions for round-11 challenge findings (#1106)."""

import inspect
import io
import json
import subprocess
import sys
from pathlib import Path
from typing import cast

import branch_cache
import plan_order
import process_group
import project_files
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
from test_regression_red import _stub_finish_check


def test_r11_ci_swift_split_xcode_target_skip_and_bundle_lookup(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert not hasattr(regression_reports, "head_test_proven")
    assert not hasattr(regression_red, "_full_groups")
    assert len(inspect.signature(test_boundaries._first_blob_match).parameters) == 3

    calls: list[str] = []

    def _record(*_a: object, **_kw: object) -> list[str]:
        calls.append("ran")
        return []

    monkeypatch.setattr(regression_red, "regression_red_problems", _record)
    _stub_finish_check(monkeypatch)
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    monkeypatch.setenv("CI", "true")
    grp = cast(Group, {"path": ".", "language": "python", "checks": []})
    for flag in ("--skip-language", "--only-language"):
        monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check", flag, "swift"])
        process_group.finish_check(
            io.StringIO(),
            repository,
            "HEAD",
            (None, frozenset(), 0.0, True),
            (False, "Complete", [], [], []),
            (False, False, None, None, [grp]),
        )
    assert calls == ["ran", "ran"]

    root = tmp_path / "r11_xc"
    for d in ("ios/AppUnitTests", "ios/AppIntegrationTests", "ios/App.xcodeproj"):
        (root / d).mkdir(parents=True)
    (root / "ios/AppUnitTests/CheckoutTests.swift").write_text(
        "class CheckoutTests { func testTotal() {} }\n"
    )
    (root / "ios/AppIntegrationTests/CheckoutTests.swift").write_text(
        "class CheckoutTests { func testTotal() {} }\n"
    )
    (root / "ios/summary.json").write_text(
        json.dumps(
            {
                "result": "Passed",
                "passedTests": 1,
                "failedTests": 0,
                "skippedTests": 1,
                "testNodes": [
                    {
                        "name": "AppUnitTests",
                        "children": [
                            {
                                "name": "CheckoutTests",
                                "children": [
                                    {
                                        "name": "testTotal()",
                                        "nodeIdentifier": "CheckoutTests/testTotal()",
                                        "nodeType": "Test Case",
                                        "result": "Passed",
                                    }
                                ],
                            }
                        ],
                    }
                ],
            }
        )
    )
    no_bundle_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["xcodebuild", "test"],
            "report": {"type": "xcode-tests", "tests": "summary.json"},
        },
    )
    xc_group = cast(
        Group, {"path": "ios", "language": "swift", "checks": [no_bundle_gate]}
    )
    assert (
        regression_reports.resolve_head_node(
            root,
            xc_group,
            no_bundle_gate,
            "ios/AppUnitTests/CheckoutTests.swift",
            "testTotal",
        )
        is None
    )

    (root / "ios/tests.xcresult").mkdir()
    bundle_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "xcodebuild",
                "test",
                "-resultBundlePath",
                "tests.xcresult",
            ],
            "report": {"type": "xcode-tests", "tests": "summary.json"},
        },
    )
    bundle_payload = json.dumps(
        {
            "testNodes": [
                {
                    "name": "AppIntegrationTests.xctest",
                    "nodeType": "Unit test bundle",
                    "children": [
                        {
                            "name": "CheckoutTests",
                            "nodeType": "Test Suite",
                            "children": [
                                {
                                    "name": "testTotal()",
                                    "nodeIdentifier": "CheckoutTests/testTotal()",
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

    def fake_xcrun(cmd: list[str], **_kw: object) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess(cmd, 0, stdout=bundle_payload, stderr="")

    monkeypatch.setattr(regression_reports.subprocess, "run", fake_xcrun)
    assert (
        regression_reports.resolve_head_node(
            root,
            xc_group,
            bundle_gate,
            "ios/AppUnitTests/CheckoutTests.swift",
            "testTotal",
        )
        is None
    )
    assert (
        regression_reports.resolve_head_node(
            root,
            xc_group,
            bundle_gate,
            "ios/AppIntegrationTests/CheckoutTests.swift",
            "testTotal",
        )
        == "testTotal"
    )


def test_r11_pytest_config_root_isolation_and_no_duplicate_state_key(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "app.py", "def v(): return 1\n")
    write(repository, "tests/unit/pytest.ini", "[pytest]\n")
    write(repository, "tests/integration/pytest.ini", "[pytest]\n")
    write(
        repository,
        "tests/unit/test_tax.py",
        "class TestTax:\n    def test_total(self): assert True\n",
    )
    write(
        repository,
        "tests/integration/test_tax.py",
        "class TestTax:\n    def test_total(self): assert True\n",
    )
    base = commit(repository, "r11 py base")
    write(repository, "app.py", "def v(): return 2\n")
    fix_sha = commit(repository, "fix app")

    (repository / "unit.xml").write_text(
        '<testsuite><testcase classname="test_tax.TestTax" name="test_total"/></testsuite>\n'
    )
    (repository / "int.xml").write_text(
        '<testsuite><testcase classname="test_other" name="test_x"/></testsuite>\n'
    )
    u_gate = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": ["pytest", "-c", "tests/unit/pytest.ini", "tests/unit"],
            "report": {"type": "python-tests", "tests": "unit.xml"},
        },
    )
    i_gate = cast(
        Gate,
        {
            "name": "integration",
            "role": "tests",
            "command": [
                "pytest",
                "-c",
                "tests/integration/pytest.ini",
                "tests/integration",
            ],
            "report": {"type": "python-tests", "tests": "int.xml"},
        },
    )
    grp = cast(Group, {"path": ".", "language": "python", "checks": [u_gate, i_gate]})
    u_cand = plan_order.RegressionCandidate(
        "tests/unit/test_tax.py",
        "test_total",
        "test_total",
        frozenset({"app.py"}),
        fix_sha,
    )
    i_cand = plan_order.RegressionCandidate(
        "tests/integration/test_tax.py",
        "test_total",
        "test_total",
        frozenset({"app.py"}),
        fix_sha,
    )
    u_targets = regression_red._targets(
        repository, base, [grp], [], None, None, candidates=[u_cand]
    )
    assert len(u_targets) == 1 and u_targets[0].node == "TestTax::test_total"
    i_targets = regression_red._targets(
        repository, base, [grp], [], None, None, candidates=[i_cand]
    )
    assert i_targets == []

    key_calls: list[str] = []

    def forbid_state_key(*_a: object, **_kw: object) -> None:
        key_calls.append("called")

    monkeypatch.setattr(branch_cache, "state_key", forbid_state_key)
    with project_files.keeping("references"):
        project_files.KEPT["references"][
            ("regression_targets", str(repository), base)
        ] = []
        assert (
            regression_red.check_regressions(repository, base, [grp], [], None) is False
        )
    assert key_calls == []


def test_r11_leaf_class_param_exact_js_literals_each_fmt_and_inline_pin_helper(
    repository: Path,
) -> None:
    write(repository, "src/tax.py", "def tax(x: int) -> int:\n    return x\n")
    write(
        repository,
        "tests/test_cls.py",
        "import pytest\nclass TestTax:\n"
        "    @pytest.mark.parametrize('k', ['card'])\n"
        "    def test_total(self, k): assert k\n",
    )
    write(
        repository,
        "web/cases.test.ts",
        'const kinds = ["cash-back"];\n'
        "for (const kind of kinds) { test(`applies ${kind}`, () => {}); }\n"
        'const pairs = [["coupon", "cash-back"]];\n'
        "for (const [a, b] of pairs) { test(`pair ${a} ${b}`, () => {}); }\n"
        'const mode = "cash-back";\n'
        "test(`uses ${mode}`, () => {});\n"
        'const objs = [{ kind: "coupon", expected: { kind: "cash" } }];\n'
        "for (const row of objs) { test(`obj ${row.kind}`, () => {}); }\n"
        'test.each(["coupon"])("each %s", () => {});\n',
    )
    write(
        repository,
        "src/inline.py",
        "def calc(c: dict[str, int]) -> int:\n    return c['p']\n",
    )
    base = commit(repository, "r11 order base")

    write(
        repository,
        PLAN,
        plan().replace(
            ROW,
            "- [ ] Pin: cls; `src/tax.py` → `tests/test_cls.py::test_total[cash]`\n"
            "- [ ] Pin: sub; `src/tax.py` → `web/cases.test.ts::applies cash`\n"
            "- [ ] Pin: tup; `src/tax.py` → `web/cases.test.ts::pair coupon cash`\n"
            "- [ ] Pin: var; `src/tax.py` → `web/cases.test.ts::uses cash`\n"
            "- [ ] Pin: nest; `src/tax.py` → `web/cases.test.ts::obj cash`\n"
            "- [ ] Pin: each; `src/tax.py` → `web/cases.test.ts::each cash`\n"
            "- [ ] Pin: inline; `src/inline.py` → `src/inline.py::test_inline`",
        ),
    )
    commit(repository, "r11 plan")
    write(
        repository,
        "src/inline.py",
        "def calc(c: dict[str, int]) -> int:\n    return c['p']\n"
        "def make_cart() -> dict[str, int]:\n    return {'p': 1}\n"
        "def test_inline() -> None:\n    assert calc(make_cart()) == 1\n",
    )
    commit(repository, "inline pin with helper before refactor")
    write(repository, "src/tax.py", "def tax(x: int) -> int:\n    return x * 1\n")
    write(
        repository,
        "src/inline.py",
        "def calc(c: dict[str, int]) -> int:\n    return int(c['p'])\n"
        "def make_cart() -> dict[str, int]:\n    return {'p': 1}\n"
        "def test_inline() -> None:\n    assert calc(make_cart()) == 1\n",
    )
    commit(repository, "refactor tax and inline")
    write(
        repository,
        "tests/test_cls.py",
        "import pytest\nclass TestTax:\n"
        "    @pytest.mark.parametrize('k', ['card', 'cash'])\n"
        "    def test_total(self, k): assert k\n",
    )
    write(
        repository,
        "web/cases.test.ts",
        'const kinds = ["cash-back", "cash"];\n'
        "for (const kind of kinds) { test(`applies ${kind}`, () => {}); }\n"
        'const pairs = [["coupon", "cash-back"], ["coupon", "cash"]];\n'
        "for (const [a, b] of pairs) { test(`pair ${a} ${b}`, () => {}); }\n"
        'const mode = "cash";\n'
        "test(`uses ${mode}`, () => {});\n"
        'const objs = [{ kind: "coupon", expected: { kind: "cash" } }, { kind: "cash", expected: { kind: "coupon" } }];\n'
        "for (const row of objs) { test(`obj ${row.kind}`, () => {}); }\n"
        'test.each(["coupon", "cash"])("each %s", () => {});\n',
    )
    commit(repository, "late pins")
    with pytest.raises(ValueError) as exc:
        plan_order.order_problem(repository, base)
    msg = str(exc.value)
    for expected in (
        "test_total[cash]",
        "applies cash",
        "pair coupon cash",
        "uses cash",
        "obj cash",
        "each cash",
    ):
        assert expected in msg, f"missing {expected} in {msg}"
    assert "test_inline" not in msg


def test_r11_splice_helpers_order_and_old_prod_rate() -> None:
    pre_h = (
        "RATE = 1\n"
        "def total(p):\n    return p * RATE\n"
        "def make_cart(price):\n    return price\n"
        "def test_r():\n    assert total(make_cart(2)) == 4\n"
    )
    fix_h = (
        "RATE = 1\n"
        "def total(p):\n    return p * 2\n"
        "def make_cart(price):\n    return price\n"
        "def test_r():\n    assert total(make_cart(2)) == 4\n"
    )
    head_h = (
        "import pytest\n"
        "RATE = 2\n"
        "def total(p):\n    return p * 2\n"
        "def make_cart(price, qty=1):\n    return price * qty\n"
        "def make_cases():\n    return [2]\n"
        "CASES = make_cases()\n"
        "@pytest.mark.parametrize('p', CASES)\n"
        "def test_r(p):\n    assert total(make_cart(p, 1)) == RATE * p\n"
    )
    spliced = py_test_splice.splice_python_tests(
        pre_h, head_h, {"test_r"}, fix_source=fix_h
    )
    assert spliced is not None
    assert "RATE = 1" in spliced and "RATE = 2" not in spliced
    assert "def make_cart(price, qty=1):" in spliced
    assert spliced.index("def make_cases():") < spliced.index("CASES = make_cases()")
    assert spliced.index("CASES = make_cases()") < spliced.index("def test_r(p):")


def test_r11_uv_offline_multiline_bun_cd_path_dart_defaults_and_swift(
    tmp_path: Path,
) -> None:

    root, work = tmp_path / "r11_cmd", tmp_path / "w11_cmd"
    for d in (root, work):
        (d / "tests").mkdir(parents=True)
        (d / "web/tests").mkdir(parents=True)
        (d / "dart_app/test").mkdir(parents=True)
        (d / "spm/Packages/Cart/Tests/CartTests").mkdir(parents=True)
    (root / "dart_app/test/ci.json").write_text("{}\n")
    (work / "spm/Packages/Cart/Tests/CartTests/CartTests.swift").write_text(
        "class CartTests { func testSum() {} }\n"
    )
    (root / "spm/Packages/Cart/.build/checkouts").mkdir(parents=True)
    (root / "spm/Packages/Cart/.build/workspace-state.json").write_text("{}\n")

    uv_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "uv",
                "run",
                "--no-sync",
                "--with",
                "pytest",
                "--upgrade-package",
                "pytest",
                "pytest",
                "tests",
            ],
        },
    )
    py_g = cast(Group, {"path": ".", "language": "python", "checks": [uv_gate]})
    uv_built = regression_commands.build_run(
        root, work, py_g, uv_gate, "tests/test_a.py", "test_x", "test_x"
    )
    assert uv_built is not None
    assert "--offline" in uv_built[0]
    assert "--upgrade-package" not in uv_built[0]

    assert len(regression_shell.split_shell_script("set -e\npytest tests")) == 2
    ml_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "set -e\npytest tests"],
        },
    )
    ml_built = regression_commands.build_run(
        root, work, py_g, ml_gate, "tests/test_a.py", "test_x", "test_x"
    )
    assert ml_built is not None and ml_built[0][0] == "sh"
    assert "set -e pytest" not in ml_built[0][2]

    bun_cd_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export FIXTURE_DIR="$PWD/tests/fixtures"; bun tests/seed.ts; cd web; bun test',
            ],
        },
    )
    bun_g = cast(
        Group, {"path": ".", "language": "javascript", "checks": [bun_cd_gate]}
    )
    bun_built = regression_commands.build_run(
        root, work, bun_g, bun_cd_gate, "web/tests/checkout.test.ts", "ok", "ok"
    )
    assert bun_built is not None
    assert bun_built[2].resolve() == work.resolve()
    assert bun_built[0][2].index("seed.ts") < bun_built[0][2].index("cd web")
    assert "./tests/checkout.test.ts" in bun_built[0][2]

    dart_def_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'flutter test --dart-define-from-file="${DART_DEFINES:-test/ci.json}"',
            ],
        },
    )
    dart_g = cast(
        Group, {"path": "dart_app", "language": "dart", "checks": [dart_def_gate]}
    )
    assert "dart_app/test/ci.json" in regression_commands.setup_overlay_paths(
        root, dart_g, dart_def_gate
    )
    dart_built = regression_commands.build_run(
        root, work, dart_g, dart_def_gate, "dart_app/test/a_test.dart", "ok", "ok"
    )
    assert (
        dart_built is not None
        and "--dart-define-from-file=test/ci.json" in dart_built[0]
    )

    sw_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'swift test --package-path "$PWD/Packages/Cart" --configuration release',
            ],
        },
    )
    sw_g = cast(Group, {"path": "spm", "language": "swift", "checks": [sw_gate]})
    sw_built = regression_commands.build_run(
        root,
        work,
        sw_g,
        sw_gate,
        "spm/Packages/Cart/Tests/CartTests/CartTests.swift",
        "testSum",
        "testSum",
    )
    assert sw_built is not None
    assert "$PWD" not in " ".join(sw_built[0])
    assert "--package-path" in sw_built[0]
    assert sw_built[0][sw_built[0].index("--package-path") + 1] == "Packages/Cart"
    assert "--configuration" in sw_built[0] and "release" in sw_built[0]
    pkg_rel = regression_swift.swift_package_rel(
        sw_gate,
        regression_shell.shell_segments,
        root_pkg=root / "spm",
        repo_root=root,
    )
    assert pkg_rel == "Packages/Cart"
    regression_swift.prepare_swiftpm(root / "spm", work / "spm", pkg_rel)
    assert (work / "spm/Packages/Cart/.build/checkouts").is_dir()
