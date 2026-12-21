"""Red-first regressions for round-7 closing review findings (#1106)."""

from __future__ import annotations

import re
import sys
from pathlib import Path
from typing import cast

import pytest
from gate_config import Gate, Group
from test_plan_order import commit, git, write

import proof_owner


def test_r7_gate_passed_record_and_marker_split_ownership(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import regression_red
    from test_regression_red import _fix_plan, _python_group

    write(
        repository,
        "hard-eng.gates.json",
        '{"packages": [{"path": ".", "language": "python", "checks": [{"name": "tests", "role": "tests", "command": ["pytest"]}]}], "shared": []}\n',
    )
    write(repository, "pkg.py", "def tax(x):\n    return 0\n")
    write(repository, "tests/test_tax.py", "import pytest\n")
    commit(repository, "base pkg")
    base = git(repository, "rev-parse", "HEAD")
    write(
        repository,
        "features/r7/PLAN.md",
        _fix_plan("- [ ] Regression: `tests/test_tax.py::test_int` `pkg.py`"),
    )
    commit(repository, "plan")
    write(
        repository,
        "tests/test_tax.py",
        "import pytest\nfrom pkg import tax\n\n@pytest.mark.integration\ndef test_int():\n    assert tax(1) == 1\n",
    )
    commit(repository, "red test")
    write(repository, "pkg.py", "def tax(x):\n    return x\n")
    commit(repository, "fix")

    import plan_order
    from project_files import keeping

    lock_gate = cast(
        Gate,
        {"name": "dependencies-locked", "role": "lockfiles", "command": ["uv", "sync"]},
    )
    grp_lock = cast(
        Group,
        {
            "path": ".",
            "language": "python",
            "checks": [lock_gate, _python_group()["checks"][0]],
        },
    )
    called: list[str] = []

    def fake_run_group(*_args: object) -> list[str]:
        called.append("ran")
        return []

    monkeypatch.setattr(regression_red, "_run_group", fake_run_group)
    with keeping("references"):
        plan_order.order_problem(repository, base)
        assert (
            proof_owner.check_regressions(
                repository, base, [grp_lock], ["./dependencies-locked"], None
            )
            == []
        )
    assert called == []

    (repository / "unit.xml").write_text(
        '<testsuite><testcase classname="tests.test_tax" name="test_other"/></testsuite>\n'
    )
    (repository / "int.xml").write_text(
        '<testsuite><testcase classname="tests.test_tax" name="test_int"/></testsuite>\n'
    )
    u_gate = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                f"APP_ENV=unit {sys.executable} -m pytest -m unit tests",
            ],
            "report": {"type": "python-tests", "tests": "unit.xml"},
        },
    )
    i_gate = cast(
        Gate,
        {
            "name": "integration",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                f"APP_ENV=integration {sys.executable} -m pytest -m integration tests",
            ],
            "report": {"type": "python-tests", "tests": "int.xml"},
        },
    )
    grp = cast(Group, {"path": ".", "language": "python", "checks": [u_gate, i_gate]})
    with keeping("references"):
        plan_order.order_problem(repository, base)
        targets = regression_red._targets(
            repository,
            base,
            [grp],
            ["./unit"],
            None,
            None,
        )
    assert len(targets) == 1 and targets[0].gate["name"] == "integration"


def test_r7_plan_first_grouped_bun_and_pin_template_each_scope_and_helpers(
    repository: Path,
) -> None:
    import plan_order
    import test_boundaries

    assert not hasattr(test_boundaries, "ALL_GROUPS")

    base = git(repository, "rev-parse", "HEAD")
    write(repository, "src/cart.ts", "export const tax = (x: number) => x;\n")
    write(
        repository,
        "tests/cart.test.ts",
        'describe("cart", () => {\n  test("adds tax", () => {});\n});\n',
    )
    commit(repository, "late grouped test before plan")
    write(
        repository,
        "features/g/PLAN.md",
        "# Plan\n## Acceptance\n- [ ] `tests/cart.test.ts::cart > adds tax`\n",
    )
    commit(repository, "plan after test")
    import plan_order_full
    import py_test_splice

    plan_probs = plan_order_full.full_plan_first(
        plan_order.Branch(
            repository,
            base,
            plan_order.read_history(
                repository, base, {"tests/cart.test.ts", "features/g/PLAN.md"}
            ),
        ),
        {"features/g/PLAN.md": [("tests/cart.test.ts", "cart > adds tax")]},
    )
    assert any("plan first" in p for p in plan_probs)

    base2 = git(repository, "rev-parse", "HEAD")
    write(repository, "src/bill.ts", "export const bill = (x: number) => x;\n")
    write(
        repository,
        "tests/bill.test.ts",
        'for (const kind of ["coupon"]) {\n  test(`adds tax with ${kind}`, () => {});\n}\n',
    )
    write(
        repository,
        "features/p1/PLAN.md",
        "# Plan\n## Acceptance\n- [ ] Pin: `tests/bill.test.ts::adds tax with cash` `src/bill.ts`\n",
    )
    commit(repository, "only coupon template")
    write(repository, "src/bill.ts", "export const bill = (x: number) => x * 1;\n")
    commit(repository, "refactor bill")
    write(
        repository,
        "tests/bill.test.ts",
        'for (const kind of ["coupon", "cash"]) {\n  test(`adds tax with ${kind}`, () => {});\n}\n',
    )
    commit(repository, "late cash row in template")
    p1 = plan_order_full.pin_first(
        plan_order.Branch(
            repository,
            base2,
            plan_order.read_history(
                repository, base2, {"tests/bill.test.ts", "src/bill.ts"}
            ),
        ),
        {
            "features/p1/PLAN.md": (
                [
                    (
                        "tests/bill.test.ts",
                        "adds tax with cash",
                        "adds tax with cash",
                        frozenset({"src/bill.ts"}),
                    )
                ],
                False,
            )
        },
    )
    assert any("pin first" in p for p in p1)

    write(repository, "src/lit.ts", "export const lit = (x: number) => x;\n")
    commit(repository, "base lit")
    base3 = git(repository, "rev-parse", "HEAD")
    write(
        repository,
        "tests/lit.test.ts",
        'for (const kind of ["cash"]) {\n  test(`adds tax with ${kind}`, () => {});\n}\n',
    )
    commit(repository, "cash template before refactor")
    write(repository, "src/lit.ts", "export const lit = (x: number) => x + 0;\n")
    commit(repository, "refactor lit")
    write(
        repository,
        "tests/lit.test.ts",
        'test("adds tax with cash", () => {});\n',
    )
    commit(repository, "rewrite to literal after refactor")
    p2 = plan_order_full.pin_first(
        plan_order.Branch(
            repository,
            base3,
            plan_order.read_history(
                repository, base3, {"tests/lit.test.ts", "src/lit.ts"}
            ),
        ),
        {
            "features/p2/PLAN.md": (
                [
                    (
                        "tests/lit.test.ts",
                        "adds tax with cash",
                        "adds tax with cash",
                        frozenset({"src/lit.ts"}),
                    )
                ],
                False,
            )
        },
    )
    assert p2 == []

    base4 = git(repository, "rev-parse", "HEAD")
    write(repository, "src/ref.ts", "export const ref = () => 1;\n")
    commit(repository, "refactor ref")
    write(
        repository,
        "tests/ref.test.ts",
        'test.each([1, 2])("handles small refunds", () => {});\n',
    )
    commit(repository, "late test.each")
    p3 = plan_order_full.pin_first(
        plan_order.Branch(
            repository,
            base4,
            plan_order.read_history(
                repository, base4, {"tests/ref.test.ts", "src/ref.ts"}
            ),
        ),
        {
            "features/p3/PLAN.md": (
                [
                    (
                        "tests/ref.test.ts",
                        "handles small refunds",
                        "handles small refunds",
                        frozenset({"src/ref.ts"}),
                    )
                ],
                False,
            )
        },
    )
    assert any("pin first" in p for p in p3)

    scoped_py = (
        "import pytest\n"
        'CASES = ["mod_val"]\n'
        '@pytest.mark.parametrize("a", CASES)\n'
        "class TestScoped:\n"
        '    CASES = ["cls_val"]\n'
        '    @pytest.mark.parametrize("b", CASES)\n'
        "    def test_pair(self, a, b):\n"
        "        assert a and b\n"
    )
    import py_test_boundaries

    assert py_test_boundaries.has_py_test(
        scoped_py, "TestScoped::test_pair[cls_val-mod_val]"
    )
    assert not py_test_boundaries.has_py_test(
        scoped_py, "TestScoped::test_pair[cls_val-cls_val]"
    )

    pre_py = "def total(x):\n    return x\n"
    head_py = (
        "def total(x):\n    return x * 2\n\n"
        "class TestInline:\n"
        "    def setup_method(self):\n"
        "        self.cart = self.make_cart()\n"
        "    def make_cart(self):\n"
        "        return 3\n"
        "    def test_bug(self):\n"
        "        assert total(self.cart) == 6\n"
    )
    spliced = py_test_splice.splice_python_tests(
        pre_py, head_py, {"TestInline::test_bug"}
    )
    assert spliced is not None and "def make_cart" in spliced


def test_r7_shell_pytest_and_no_partial(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import process_group
    import regression_commands
    import shard_discovery

    assert not hasattr(process_group, "PARTIAL")

    root, work = tmp_path / "r7", tmp_path / "w7"
    for d in (root, work):
        (d / "config").mkdir(parents=True)
        (d / "tests").mkdir(parents=True)
    (work / "pyproject.toml").write_text(
        '[tool.pytest.ini_options]\naddopts = "-p no:cacheprovider"\n'
    )
    (root / "config/pytest.ini").write_text("[pytest]\naddopts = -p pytester\n")
    (work / "config/pytest.ini").write_text("[pytest]\naddopts = -p pytester\n")
    (work / "config/empty.ini").write_text("[pytest]\n")
    (work / "config/tool.cfg").write_text("[tool:pytest]\naddopts = -p pytester\n")
    assert shard_discovery._pytest_table(work / "config/tool.cfg") == {
        "addopts": "-p pytester"
    }

    py_g = cast(Group, {"path": ".", "language": "python", "checks": []})
    c_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", 'pytest -c "$PWD/config/pytest.ini" tests'],
        },
    )
    assert "config/pytest.ini" in regression_commands.setup_overlay_paths(
        root, py_g, c_gate
    )
    c_built = regression_commands.build_run(
        root, work, py_g, c_gate, "tests/t.py", "test_x", "test_x"
    )
    assert c_built is not None
    assert "-p pytester" in c_built[0][2]

    empty_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest", "-c", "config/empty.ini"],
        },
    )
    empty_built = regression_commands.build_run(
        root, work, py_g, empty_gate, "tests/t.py", "test_x", "test_x"
    )
    assert empty_built is not None
    assert "no:cacheprovider" not in " ".join(empty_built[0])

    (root / ".venv-check/lib/python3.12/site-packages").mkdir(parents=True)
    dyn_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export APP_CONFIG="$PWD/c.toml"; export PYTEST_ADDOPTS="--cov=app --cov-fail-under=90"; UV_PROJECT_ENVIRONMENT="$PWD/.venv-check" uv run pytest tests/unit && uv run pytest tests/integration',
            ],
        },
    )
    dyn_built = regression_commands.build_run(
        root, work, py_g, dyn_gate, "tests/unit/t.py", "test_p", "test_p[USD $10]"
    )
    assert dyn_built is not None
    script = dyn_built[0][2]
    assert "'tests/unit/t.py::test_p[USD $10]'" in script
    assert "--cov-fail-under" not in script
    assert "tests/integration" not in script
    assert dyn_built[1]["UV_PROJECT_ENVIRONMENT"] == str(
        (root / ".venv-check").resolve()
    )

    env_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", 'env PYTHONPATH="$PWD/src" pytest'],
        },
    )
    env_built = regression_commands.build_run(
        root, work, py_g, env_gate, "tests/t.py", "test_x", "test_x"
    )
    assert env_built is not None
    assert "_he_py" in env_built[0][2]

    venv_bin = root / ".venv/bin"
    venv_bin.mkdir(parents=True)
    (root / ".venv/pyvenv.cfg").write_text("home = /usr/bin\n")
    fake_pytest = venv_bin / "pytest"
    fake_pytest.write_text("#!/bin/sh\n")
    fake_pytest.chmod(0o755)
    monkeypatch.delenv("VIRTUAL_ENV", raising=False)
    monkeypatch.setenv("PATH", str(venv_bin))
    path_gate = cast(Gate, {"name": "tests", "role": "tests", "command": ["pytest"]})
    path_built = regression_commands.build_run(
        root, work, py_g, path_gate, "tests/t.py", "test_x", "test_x"
    )
    assert path_built is not None
    assert path_built[1]["_HARD_ENG_LIVE_VENV"] == str((root / ".venv").resolve())


def test_r7_bun_xcode_swift_and_cocoapods(tmp_path: Path) -> None:
    import regression_commands
    import regression_red
    import regression_swift

    root, work = tmp_path / "r7b", tmp_path / "w7b"
    for d in (root, work):
        (d / "web/tests").mkdir(parents=True)
        (d / "App.xcodeproj").mkdir(parents=True)
        (d / "ios").mkdir(parents=True)
        (d / "spm/Tests/AppTests").mkdir(parents=True)
        (d / "spm/Tests/OtherTests").mkdir(parents=True)

    (root / "web/package.json").write_text(
        '{"scripts": {"test": "APP_CONFIG=\\"$PWD/tests/config.json\\" bun test"}}'
    )
    js_g = cast(Group, {"path": "web", "language": "javascript", "checks": []})
    js_gt = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["bun", "run", "test"]}
    )
    js_built = regression_commands.build_run(
        root, work, js_g, js_gt, "web/tests/a.test.ts", "t", "t"
    )
    assert js_built is not None
    assert js_built[1]["APP_CONFIG"] == f"{(work / 'web').resolve()}/tests/config.json"

    base_pbx = (
        "/* Begin PBXBuildFile section */\n"
        "\t\tBF01 = {isa = PBXBuildFile; fileRef = FR01; };\n"
        "/* End PBXBuildFile section */\n"
        "/* Begin PBXFileReference section */\n"
        '\t\tFR01 = {isa = PBXFileReference; path = TaxTests.swift; sourceTree = "<group>"; };\n'
        "/* End PBXFileReference section */\n"
        "/* Begin PBXGroup section */\n"
        '\t\tGR01 = {isa = PBXGroup; children = (\n\t\t\tFR01,\n\t\t); path = RunnerTests; sourceTree = "<group>"; };\n'
        "/* End PBXGroup section */\n"
        "/* Begin PBXNativeTarget section */\n"
        '\t\tNT01 = {isa = PBXNativeTarget; buildPhases = (BP01,); name = RunnerTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        "/* End PBXNativeTarget section */\n"
        "/* Begin PBXSourcesBuildPhase section */\n"
        "\t\tBP01 = {isa = PBXSourcesBuildPhase; files = (\n\t\t\tBF01,\n\t\t); };\n"
        "/* End PBXSourcesBuildPhase section */\n"
    )
    head_pbx = (
        base_pbx.replace(
            "/* End PBXBuildFile section */",
            "\t\tBF02 = {isa = PBXBuildFile; fileRef = FR02; };\n/* End PBXBuildFile section */",
        )
        .replace(
            "/* End PBXFileReference section */",
            '\t\tFR02 = {isa = PBXFileReference; path = Fixture.swift; sourceTree = "<group>"; };\n/* End PBXFileReference section */',
        )
        .replace(
            "/* End PBXGroup section */",
            '\t\tGR02 = {isa = PBXGroup; children = (\n\t\t\tFR02,\n\t\t); path = Fixtures; sourceTree = "<group>"; };\n/* End PBXGroup section */',
        )
        .replace("\t\t\tFR01,\n", "\t\t\tFR01,\n\t\t\tGR02,\n")
        .replace("\t\t\tBF01,\n", "\t\t\tBF01,\n\t\t\tBF02,\n")
    )
    (work / "App.xcodeproj/project.pbxproj").write_text(base_pbx)
    (root / "App.xcodeproj/project.pbxproj").write_text(head_pbx)
    regression_swift.sync_xcode_test_sources(
        root, work, {"RunnerTests/Fixtures/Fixture.swift"}, set()
    )
    synced = (work / "App.xcodeproj/project.pbxproj").read_text()
    assert "GR02 = {isa = PBXGroup;" in synced and "\t\t\tGR02,\n" in synced

    (work / "spm/Package.swift").write_text(
        '// swift-tools-version: 6.0\nlet package = Package(name: "S", targets: [.testTarget(name: "AppTests"), .testTarget(name: "OtherTests")])\n'
    )
    (work / "spm/Tests/AppTests/Top.swift").write_text("@Test func testTax() {}\n")
    spm_g = cast(Group, {"path": "spm", "language": "swift", "checks": []})
    spm_gt = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["swift", "test"]}
    )
    spm_built = regression_commands.build_run(
        root, work, spm_g, spm_gt, "spm/Tests/AppTests/Top.swift", "testTax", "testTax"
    )
    assert spm_built is not None
    flt = spm_built[0][spm_built[0].index("--filter") + 1]
    assert re.search(flt, "AppTests.testTax()") and not re.search(
        flt, "OtherTests.testTax()"
    )

    (root / "ios/Pods").mkdir()
    (root / "ios/Podfile.lock").write_text("PODS:\n  - A (2.0)\n")
    (work / "ios/Podfile.lock").write_text("PODS:\n  - A (1.0)\n")
    sw_g = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    regression_red.prepare_deps(root, work, sw_g, spm_gt, 60.0)
    assert not (work / "ios/Pods").exists()
    assert (work / "ios/Podfile.lock").read_text() == "PODS:\n  - A (1.0)\n"
