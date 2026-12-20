"""Red-first regressions for round-9 challenge findings (#1106)."""

import json
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import cast

import plan_order
import pytest
import regression_commands
import regression_red
import test_boundaries
from conftest import commit
from gate_config import Gate, Group
from test_plan_order import PLAN, ROW, plan, write
from test_regression_red import _fix_plan, _stub_finish_check


def _stub_xcode_bundle(
    monkeypatch: pytest.MonkeyPatch, target: str, cls: str, leaf: str
) -> None:
    import regression_reports

    payload = json.dumps(
        {
            "testNodes": [
                {
                    "name": f"{target}.xctest",
                    "nodeType": "Unit test bundle",
                    "children": [
                        {
                            "name": cls,
                            "nodeType": "Test Suite",
                            "children": [
                                {
                                    "name": f"{leaf}()",
                                    "nodeIdentifier": f"{cls}/{leaf}()",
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

    real_run = cast(Callable[..., subprocess.CompletedProcess[str]], subprocess.run)

    def _fake_xc(cmd: list[str], **kw: object) -> subprocess.CompletedProcess[str]:
        if cmd and cmd[0] == "xcrun":
            return subprocess.CompletedProcess(cmd, 0, stdout=payload, stderr="")
        return real_run(cmd, **kw)

    monkeypatch.setattr(regression_reports.subprocess, "run", _fake_xc)


def test_r9_head_reports_dart_xcode_exact_junit_missing_and_nested_shard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "r9_rep"
    (root / "dart_pkg/test").mkdir(parents=True)
    (root / "dart_pkg/test/tax_test.dart").write_text(
        'void main() { test("computes tax", () {}); }\n'
    )
    dart_rep = root / "dart_pkg/dart-tests.json"
    dart_rep.write_text(
        '{"type":"suite","suite":{"id":0,"path":"test/tax_test.dart"}}\n'
        '{"type":"testStart","test":{"id":1,"suiteID":0,"name":"computes tax"}}\n'
        '{"type":"testDone","testID":1,"result":"success","skipped":false,"hidden":false}\n'
        '{"type":"done","success":true}\n'
    )
    dart_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["dart", "test"],
            "report": {"type": "dart-tests", "tests": "dart-tests.json"},
        },
    )
    dart_group = cast(
        Group, {"path": "dart_pkg", "language": "dart", "checks": [dart_gate]}
    )
    import regression_reports

    assert (
        regression_reports.resolve_head_node(
            root, dart_group, dart_gate, "dart_pkg/test/tax_test.dart", "computes tax"
        )
        is not None
    )

    (root / "ios/Tests").mkdir(parents=True)
    (root / "ios/Tests/TaxTests.swift").write_text(
        "class TaxTests { func testTax() {} }\n"
    )
    (root / "ios/tests.xcresult").mkdir()
    xc_payload = {"result": "Passed", "passedTests": 3, "failedTests": 0}
    (root / "ios/xc-summary.json").write_text(json.dumps(xc_payload))
    _stub_xcode_bundle(monkeypatch, "Tests", "TaxTests", "testTax")
    xc_report = {"type": "xcode-tests", "tests": "xc-summary.json"}
    xc_gate = cast(
        Gate,
        {
            "name": "ios-tests",
            "role": "tests",
            "command": ["xcodebuild", "test", "-resultBundlePath", "tests.xcresult"],
            "report": xc_report,
        },
    )
    xc_group = cast(Group, {"path": "ios", "language": "swift", "checks": [xc_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, xc_group, xc_gate, "ios/Tests/TaxTests.swift", "testTax"
        )
        == "testTax"
    )

    (root / "py/tests").mkdir(parents=True)
    (root / "py/tests/test_tax.py").write_text("def test_total(): pass\n")
    (root / "py/junit.xml").write_text(
        '<testsuite><testcase classname="tests.test_tax" name="test_total[coupon]"/></testsuite>\n'
    )
    py_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest"],
            "report": {"type": "python-tests", "tests": "junit.xml"},
        },
    )
    py_group = cast(Group, {"path": "py", "language": "python", "checks": [py_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, py_group, py_gate, "py/tests/test_tax.py", "test_total[cash]"
        )
        is None
    )
    (root / "py/junit.xml").unlink()
    assert (
        regression_reports.resolve_head_node(
            root, py_group, py_gate, "py/tests/test_tax.py", "test_total[coupon]"
        )
        is None
    )

    (root / "app/tests").mkdir(parents=True)
    (root / "app/tests/test_nested.py").write_text("def test_ok(): pass\n")
    shard_dir = root / "coverage/shards/1/app"
    shard_dir.mkdir(parents=True)
    (shard_dir / "shard-files.txt").write_text("app/tests/test_nested.py\n")
    (shard_dir / "junit.xml").write_text(
        '<testsuite><testcase classname="app.tests.test_nested" name="test_ok"/></testsuite>\n'
    )
    sh_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest"],
            "part": "1",
            "shards": 2,
            "report": {"type": "python-tests", "tests": "junit.xml"},
        },
    )
    sh_group = cast(Group, {"path": "app", "language": "python", "checks": [sh_gate]})
    assert (
        regression_reports.resolve_head_node(
            root, sh_group, sh_gate, "app/tests/test_nested.py", "test_ok"
        )
        == "test_ok"
    )


def test_r9_multi_bun_owner_mixed_pytest_no_probe_and_language_scope(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write(repository, "web/src/calc.ts", "export const x = 1;\n")
    write(repository, "web/tests/integration/a.test.ts", 'it("other", () => {});\n')
    base = commit(repository, "r9 bun base")
    write(
        repository,
        PLAN,
        _fix_plan(
            "- [ ] Regression: int; `web/src/calc.ts` → `web/tests/integration/a.test.ts::works`"
        ),
    )
    commit(repository, "plan bun")
    write(repository, "web/tests/integration/a.test.ts", 'it("works", () => {});\n')
    commit(repository, "add int test")
    write(repository, "web/src/calc.ts", "export const x = 2;\n")
    fix_sha = commit(repository, "fix calc")

    write(
        repository,
        "web/unit.xml",
        '<testsuite name="tests/unit/u.test.ts" file="tests/unit/u.test.ts">'
        '<testcase name="other" file="tests/unit/u.test.ts"/></testsuite>\n',
    )
    write(
        repository,
        "web/int.xml",
        '<testsuite name="tests/integration/a.test.ts" file="tests/integration/a.test.ts">'
        '<testcase name="works" file="tests/integration/a.test.ts"/></testsuite>\n',
    )
    u_bun = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": ["bun", "test", "tests/unit"],
            "report": {"type": "lcov-tests", "tests": "unit.xml"},
        },
    )
    i_bun = cast(
        Gate,
        {
            "name": "integration",
            "role": "tests",
            "command": ["bun", "test", "tests/integration"],
            "report": {"type": "lcov-tests", "tests": "int.xml"},
        },
    )
    w_grp = cast(
        Group, {"path": "web", "language": "javascript", "checks": [u_bun, i_bun]}
    )
    cand = plan_order.RegressionCandidate(
        "web/tests/integration/a.test.ts",
        "works",
        "works",
        frozenset({"web/src/calc.ts"}),
        fix_sha,
    )
    targets = regression_red._targets(
        repository,
        base,
        [w_grp],
        [],
        None,
        None,
        candidates=[cand],
    )
    assert len(targets) == 1 and targets[0].gate["name"] == "integration"

    assert not hasattr(regression_commands, "pytest_selects_test")

    import io

    import process_group

    called: list[str] = []

    def _rec(*_a: object, **_kw: object) -> list[str]:
        called.append("ran")
        return ["fail"]

    monkeypatch.setattr(regression_red, "regression_red_problems", _rec)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    _stub_finish_check(monkeypatch)
    for flag in ("--only-language", "--skip-language"):
        monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check", flag, "python"])
        process_group.finish_check(
            io.StringIO(),
            repository,
            base,
            (None, frozenset(), 0.0, True),
            (False, "Complete", [], [], []),
            (False, False, None, None, [w_grp]),
        )
    assert called == []


def test_r9_interp_object_prop_fixture_params_moved_class_and_module_data(
    repository: Path,
) -> None:
    write(
        repository,
        "web/prices.test.ts",
        'const rows = [{ kind: "coupon", fallback: "cash" }];\n'
        "for (const row of rows) {\n"
        "  test(`applies ${row.kind}`, () => {});\n"
        "}\n",
    )
    write(repository, "web/prices.ts", "export const p = 1;\n")
    write(
        repository,
        "tests/test_fx.py",
        "import pytest\n"
        "@pytest.fixture(params=[1], ids=str)\n"
        "def val(request):\n    return request.param\n"
        "def test_total(val):\n    assert val >= 0\n",
    )
    write(
        repository,
        "tests/test_move.py",
        "class TestRetail:\n    def test_tax(self):\n        assert True\n",
    )
    write(repository, "src/inline.py", "def calc(x: int) -> int:\n    return x\n")
    base = commit(repository, "r9 boundaries base")

    write(
        repository,
        PLAN,
        plan().replace(
            ROW,
            "- [ ] Pin: cash; `web/prices.ts` → `web/prices.test.ts::applies cash`\n"
            "- [ ] Pin: zero; `web/prices.ts` → `tests/test_fx.py::test_total[0]`\n"
            "- [ ] Pin: moved; `web/prices.ts` → `tests/test_move.py::TestWholesale::test_tax`",
        ),
    )
    commit(repository, "plan pins")
    write(repository, "web/prices.ts", "export const p = 2;\n")
    commit(repository, "refactor prices")
    write(
        repository,
        "web/prices.test.ts",
        'const rows = [{ kind: "coupon", fallback: "cash" }, { kind: "cash", fallback: "coupon" }];\n'
        "for (const row of rows) {\n"
        "  test(`applies ${row.kind}`, () => {});\n"
        "}\n",
    )
    write(
        repository,
        "tests/test_fx.py",
        "import pytest\n"
        "@pytest.fixture(params=[1, 0], ids=str)\n"
        "def val(request):\n    return request.param\n"
        "def test_total(val):\n    assert val >= 0\n",
    )
    write(
        repository,
        "tests/test_move.py",
        "class TestRetail:\n    pass\n\nclass TestWholesale:\n    def test_tax(self):\n        assert True\n",
    )
    commit(repository, "add late pins")

    with pytest.raises(ValueError) as exc:
        plan_order.order_problem(repository, base)
    msg = str(exc.value)
    assert "applies cash" in msg
    assert "test_total[0]" in msg
    assert "TestWholesale::test_tax" in msg

    write(
        repository,
        "src/inline.py",
        "import pytest\n\ndef calc(x: int) -> int:\n    return x\n\n"
        "CASES = [(1, 1)]\n\n@pytest.mark.parametrize('a,b', CASES)\n"
        "def test_calc(a: int, b: int) -> None:\n    assert calc(a) == b\n",
    )
    pin_sha = commit(repository, "inline pin with CASES")
    assert test_boundaries.test_only_commit(
        repository, pin_sha, "src/inline.py", {"test_calc"}
    )
    from py_test_splice import splice_python_tests

    pre_src = "def calc(x: int) -> int:\n    return x + 1\n"
    head_src = (repository / "src/inline.py").read_text()
    spliced = splice_python_tests(pre_src, head_src, {"test_calc"})
    assert spliced is not None and "CASES = [(1, 1)]" in spliced
    assert spliced.index("CASES = [(1, 1)]") < spliced.index("def test_calc")


def test_r9_bun_pwd_worktree_workspace_prep_and_swiftpm_offline(
    tmp_path: Path,
) -> None:
    root, work = tmp_path / "r9_run", tmp_path / "w9_run"
    for d in (root, work):
        (d / "web/src").mkdir(parents=True)
        (d / "web/tests").mkdir(parents=True)
        (d / "api/tests").mkdir(parents=True)
        (d / "Packages/Cart/Tests/CartTests").mkdir(parents=True)
    (root / "web/node_modules/pkg").mkdir(parents=True)
    (root / "api/node_modules/pkg").mkdir(parents=True)
    (root / "web/package.json").write_text('{"scripts":{"test":"bun test"}}\n')
    (root / "api/package.json").write_text('{"scripts":{"test":"bun test"}}\n')

    bun_sh = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export APP_CONFIG="$PWD/src/prices.json"; bun test',
            ],
        },
    )
    web_g = cast(Group, {"path": "web", "language": "javascript", "checks": [bun_sh]})
    built = regression_commands.build_run(
        root, work, web_g, bun_sh, "web/tests/a.test.ts", "works", "works"
    )
    assert built is not None
    assert str((work / "web/src/prices.json").resolve()) == built[1]["APP_CONFIG"]

    (root / "Packages/Cart/.build/checkouts/Dep").mkdir(parents=True)
    (root / "Packages/Cart/.build/checkouts/Dep/File.swift").write_text("let a = 1\n")
    (root / "Packages/Cart/.build/workspace-state.json").write_text(
        json.dumps({"root": str((root / "Packages/Cart").resolve())})
    )
    (work / "Packages/Cart/Tests/CartTests/CartTests.swift").write_text(
        "class CartTests { func testSum() {} }\n"
    )
    spm_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["swift", "test", "--package-path", "Packages/Cart"],
        },
    )
    sw_g = cast(Group, {"path": ".", "language": "swift", "checks": [spm_gate]})
    regression_red.prepare_deps(root, work, sw_g, spm_gate, 30.0)
    assert (work / "Packages/Cart/.build/checkouts/Dep/File.swift").is_file()
    ws_text = (work / "Packages/Cart/.build/workspace-state.json").read_text()
    assert str((work / "Packages/Cart").resolve()) in ws_text
    sw_built = regression_commands.build_run(
        root,
        work,
        sw_g,
        spm_gate,
        "Packages/Cart/Tests/CartTests/CartTests.swift",
        "testSum",
        "testSum",
    )
    assert sw_built is not None
    assert "--skip-update" in sw_built[0]
    assert "--disable-automatic-resolution" in sw_built[0]


def test_r9_python_quoted_sep_sourced_env_toplevel_cfg_override_dir_and_env_u(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, work = tmp_path / "r9_py", tmp_path / "w9_py"
    for d in (root, work):
        (d / "config").mkdir(parents=True)
        (d / "app/tests").mkdir(parents=True)
    (root / "config/pytest.ini").write_text("[pytest]\naddopts = -p pytester\n")
    (work / "config/pytest.ini").write_text("[pytest]\naddopts = -p pytester\n")
    py_g = cast(Group, {"path": ".", "language": "python", "checks": []})
    app_g = cast(Group, {"path": "app", "language": "python", "checks": []})

    quoted_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "python -c 'import fixtures; fixtures.seed()'; pytest app/tests",
            ],
        },
    )
    q_built = regression_commands.build_run(
        root, work, py_g, quoted_gate, "app/tests/test_a.py", "test_x", "test_x"
    )
    assert q_built is not None
    assert "python -c 'import fixtures; fixtures.seed()'" in q_built[0][2]

    src_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "set -a; . ./tests/test.env; set +a; pytest tests"],
        },
    )
    s_built = regression_commands.build_run(
        root, work, py_g, src_gate, "tests/test_a.py", "test_x", "test_x"
    )
    assert s_built is not None
    assert "_he_py" in s_built[0][2] and "PYTEST_ADDOPTS" in s_built[0][2]

    top_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'PYTEST_CFG="$(git rev-parse --show-toplevel)/config/pytest.ini"; pytest -c "$PYTEST_CFG" tests',
            ],
        },
    )
    assert "config/pytest.ini" in regression_commands.setup_overlay_paths(
        root, app_g, top_gate
    )
    t_built = regression_commands.build_run(
        root, work, app_g, top_gate, "app/tests/test_a.py", "test_x", "test_x"
    )
    assert t_built is not None
    assert "-p pytester" in t_built[0][2]

    ov_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest", "-o", "addopts=-p pytester --cov=app", "app/tests"],
        },
    )
    ov_built = regression_commands.build_run(
        root, work, py_g, ov_gate, "app/tests/test_a.py", "test_x", "test_x"
    )
    assert ov_built is not None
    ao_val = ov_built[0][ov_built[0].index("-o") + 1]
    assert "-p pytester" in ao_val and "--cov" not in ao_val

    dir_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["uv", "run", "--directory", "app", "pytest", "tests"],
        },
    )
    d_built = regression_commands.build_run(
        root, work, py_g, dir_gate, "app/tests/test_a.py", "test_x", "test_x"
    )
    assert d_built is not None
    assert d_built[0][-1] == "tests/test_a.py::test_x"

    monkeypatch.setenv("DJANGO_SETTINGS_MODULE", "live.settings")
    unset_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["env", "-u", "DJANGO_SETTINGS_MODULE", "pytest", "app/tests"],
        },
    )
    u_built = regression_commands.build_run(
        root, work, py_g, unset_gate, "app/tests/test_a.py", "test_x", "test_x"
    )
    assert u_built is not None
    settings = u_built[1].get("DJANGO_SETTINGS_MODULE")
    assert settings is None
