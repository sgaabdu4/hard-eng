"""Red-first regressions for round-8 review findings (#1106)."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import cast

import pytest
from gate_config import Gate, Group
from test_plan_order import commit, git, write
from test_regression_red import _fix_plan, _python_group


def test_r8_shard_membership_and_per_row_exclusions(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_order
    import regression_red
    import shards
    from gate_times import gate_store
    from project_files import keeping
    from test_regression_red import _write_py_report

    write(repository, "app.py", "def val() -> int:\n    return 0\n")
    write(repository, "tests/helpers.py", "def make() -> int:\n    return 1\n")
    write(repository, "tests/test_a.py", "def test_base() -> None:\n    assert True\n")
    write(
        repository, "tests/test_b.py", "def test_b_base() -> None:\n    assert True\n"
    )
    grp1, grp2 = _python_group(part="1"), _python_group(part="2")
    grp1["checks"][0]["shards"] = grp2["checks"][0]["shards"] = 2
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [grp1], "shared": []}),
    )
    base = commit(repository, "r8 base")
    write(
        repository,
        "features/r8/PLAN.md",
        _fix_plan(
            "- [ ] Regression: `tests/test_a.py::test_fix_app` `app.py`\n"
            "- [ ] Regression: `tests/test_b.py::test_fix_helper` `tests/helpers.py`"
        ),
    )
    commit(repository, "plan")
    write(
        repository,
        "tests/test_a.py",
        "from app import val\nfrom helpers import make\n\ndef test_fix_app() -> None:\n    assert val() == make()\n",
    )
    write(
        repository,
        "tests/test_b.py",
        "from helpers import make\n\ndef test_fix_helper() -> None:\n    assert make() == 2\n",
    )
    commit(repository, "red tests")
    write(repository, "app.py", "def val() -> int:\n    return 2\n")
    write(repository, "tests/helpers.py", "def make() -> int:\n    return 2\n")
    commit(repository, "fix both")

    for part, grp, fname, tname in (
        ("1", grp1, "tests/test_a.py", "test_fix_app"),
        ("2", grp2, "tests/test_b.py", "test_fix_helper"),
    ):
        sdir = shards.shard_folder(repository, part, grp)
        sdir.mkdir(parents=True, exist_ok=True)
        (sdir / "shard-files.txt").write_text(f"{fname}\n")
        _write_py_report(repository, fname, [tname], part=part)
    _write_py_report(repository, "tests/test_a.py", ["test_fix_app"])
    (repository / "coverage/tests.xml").write_text(
        "<testsuite>"
        '<testcase classname="tests.test_a" name="test_fix_app"/>'
        '<testcase classname="tests.test_b" name="test_fix_helper"/>'
        "</testsuite>\n"
    )

    seen_targets: list[tuple[str, frozenset[str]]] = []

    def fake_group(
        _r: Path, _pre: str, items: list[regression_red.Target], _t: float
    ) -> list[str]:
        seen_targets.extend((it.path, it.files) for it in items)
        return []

    monkeypatch.setattr(regression_red, "_run_group", fake_group)
    with keeping("references"):
        plan_order.order_problem(repository, base)
        regression_red.regression_red_problems(repository, base, [grp1], shard="1")
        assert [p for p, _ in seen_targets] == ["tests/test_a.py"]

        seen_targets.clear()
        regression_red.regression_red_problems(repository, base, [grp2], shard="2")
        assert [p for p, _ in seen_targets] == ["tests/test_b.py"]

        groups_seen: list[list[str]] = []

        def capture_groups(
            _r: Path, _pre: str, items: list[regression_red.Target], _t: float
        ) -> list[str]:
            groups_seen.append([it.path for it in items])
            return []

        monkeypatch.setattr(regression_red, "_run_group", capture_groups)
        (gate_store(repository) / regression_red.RECORD).unlink()
        regression_red.regression_red_problems(repository, base, [_python_group(".")])
        assert len(groups_seen) == 2


def test_r8_probe_eligibility_cleanups_and_branch_cache_zero_push_probe(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import branch_cache
    import regression_commands
    import regression_red

    write(repository, "app.py", "def val() -> int:\n    return 0\n")
    write(repository, "tests/test_a.py", "def test_base() -> None:\n    assert True\n")
    u_g = cast(
        Gate,
        {"name": "unit", "role": "tests", "command": ["pytest", "-m", "unit", "tests"]},
    )
    i_g = cast(
        Gate,
        {"name": "int", "role": "tests", "command": ["pytest", "-m", "int", "tests"]},
    )
    both = cast(Group, {"path": ".", "language": "python", "checks": [u_g, i_g]})
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [both], "shared": []}),
    )
    base = commit(repository, "probe base")
    write(
        repository,
        "features/prb/PLAN.md",
        _fix_plan("- [ ] Regression: `tests/test_a.py::test_x` `app.py`"),
    )
    commit(repository, "plan")
    write(repository, "tests/test_a.py", "def test_x() -> None:\n    assert True\n")
    commit(repository, "red")
    write(repository, "app.py", "def val() -> int:\n    return 1\n")
    commit(repository, "fix")

    import regression_reports

    assert not hasattr(regression_commands, "pytest_selects_test")
    assert regression_red.regression_red_problems(repository, base, [both]) == []
    assert not hasattr(regression_commands, "bun_invocation")
    assert not hasattr(regression_commands, "sync_xcode_test_sources")
    assert (
        regression_reports.judge_outcome("python", 1, "1 failed\n", "t.py", "t", base)
        is not None
    )
    monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/x")
    k_push = branch_cache.state_key(repository, base, [])
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    k_full = branch_cache.state_key(repository, base, [])
    assert k_push == k_full and k_push is not None and not k_push[1].endswith("-push")


def test_r8_plan_first_class_pin_scope_ids_str_and_inline_fixtures(
    repository: Path,
) -> None:
    import plan_order
    import test_boundaries

    write(repository, "src/tax.py", "def tax(x: int) -> int:\n    return x\n")
    write(
        repository,
        "tests/test_cls.py",
        "class TestRetail:\n    def test_tax(self) -> None:\n        assert True\n",
    )
    commit(repository, "retail test")
    base = git(repository, "rev-parse", "HEAD")
    from test_plan_order import ROW
    from test_plan_order import plan as plan_doc

    write(
        repository,
        "features/w/PLAN.md",
        plan_doc().replace(ROW, "- [ ] `tests/test_cls.py::TestWholesale::test_tax`"),
    )
    commit(repository, "wholesale plan first")
    write(
        repository,
        "tests/test_cls.py",
        "class TestRetail:\n    def test_tax(self) -> None:\n        assert True\n\n"
        "class TestWholesale:\n    def test_tax(self) -> None:\n        assert True\n",
    )
    commit(repository, "wholesale test after plan")
    import plan_order_full

    found = plan_order_full._full_judged(
        repository, {"features/w/PLAN.md", "tests/test_cls.py"}
    )
    assert found.plans == {
        "features/w/PLAN.md": [("tests/test_cls.py", "TestWholesale::test_tax")]
    }
    branch = plan_order.Branch(
        repository,
        base,
        plan_order.read_history(
            repository, base, {"features/w/PLAN.md", "tests/test_cls.py"}
        ),
    )
    assert plan_order_full.full_plan_first(branch, found.plans) == []

    write(repository, "src/loop.ts", "export const v = 1;\n")
    write(
        repository,
        "tests/loop.test.ts",
        'const fixtures = { cash: 1, coupon: 2 };\nfor (const kind of ["coupon"]) {\n  test(`adds tax with ${kind}`, () => { expect(fixtures).toBeDefined(); });\n}\n',
    )
    commit(repository, "loop base")
    base2 = git(repository, "rev-parse", "HEAD")
    write(repository, "src/loop.ts", "export const v = 2;\n")
    commit(repository, "refactor loop")
    write(
        repository,
        "tests/loop.test.ts",
        'const fixtures = { cash: 1, coupon: 2 };\nfor (const kind of ["coupon", "cash"]) {\n  test(`adds tax with ${kind}`, () => { expect(fixtures).toBeDefined(); });\n}\n',
    )
    commit(repository, "add cash to loop after refactor")
    import plan_order_full
    import py_test_splice

    p_loop = plan_order_full.pin_first(
        plan_order.Branch(
            repository,
            base2,
            plan_order.read_history(
                repository, base2, {"tests/loop.test.ts", "src/loop.ts"}
            ),
        ),
        {
            "features/l/PLAN.md": (
                [
                    (
                        "tests/loop.test.ts",
                        "adds tax with cash",
                        "adds tax with cash",
                        frozenset({"src/loop.ts"}),
                    )
                ],
                False,
            )
        },
    )
    assert any("pin first" in p for p in p_loop)

    py_str_before = (
        'import pytest\n\n@pytest.mark.parametrize("value", [1], ids=str)\n'
        "def test_total(value: int) -> None:\n    assert value >= 0\n"
    )
    py_str_after = (
        'import pytest\n\n@pytest.mark.parametrize("value", [1, 0], ids=str)\n'
        "def test_total(value: int) -> None:\n    assert value >= 0\n"
    )
    import py_test_boundaries

    assert not py_test_boundaries.has_py_test(py_str_before, "test_total[0]")
    assert py_test_boundaries.has_py_test(py_str_after, "test_total[0]")

    pre_inline = "def total(x: int) -> int:\n    return x\n"
    with_fix = (
        "import pytest\n\ndef total(x: int) -> int:\n    return x\n\n"
        "@pytest.fixture\ndef cart() -> int:\n    return 3\n\n"
        "def test_pin(cart: int) -> None:\n    assert total(cart) == 3\n"
    )
    assert test_boundaries.same_non_test_code(
        "calc.py", pre_inline, with_fix, {"test_pin"}
    )
    head_inline = with_fix.replace("return x", "return x * 2")
    spliced = py_test_splice.splice_python_tests(pre_inline, head_inline, {"test_pin"})
    assert spliced is not None and "def cart()" in spliced


def test_r8_python_shell_set_a_pwd_cd_addopts_ds_uv_project_and_env_u(
    tmp_path: Path,
) -> None:
    import regression_commands
    import regression_red

    root, work = tmp_path / "r8p", tmp_path / "w8p"
    for d in (root, work):
        (d / "config").mkdir(parents=True)
        (d / "app/tests/unit").mkdir(parents=True)
        (d / "app/tests/integration").mkdir(parents=True)
    (root / "config/pytest.ini").write_text("[pytest]\naddopts = -p pytester\n")
    (work / "config/pytest.ini").write_text("[pytest]\naddopts = -p pytester\n")
    (root / "app/.venv/lib/python3.12/site-packages").mkdir(parents=True)
    py_g = cast(Group, {"path": ".", "language": "python", "checks": []})

    env_file_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "set -a; . ./tests/test.env; set +a; pytest tests"],
        },
    )
    ef_built = regression_commands.build_run(
        root, work, py_g, env_file_gate, "tests/t.py", "test_x", "test_x"
    )
    assert (
        ef_built is not None
        and ef_built[0][0] == "sh"
        and ". ./tests/test.env" in ef_built[0][2]
    )

    cfg_cd_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export PYTEST_CFG="$PWD/config/pytest.ini"; cd app && pytest -c "$PYTEST_CFG" tests',
            ],
        },
    )
    assert "config/pytest.ini" in regression_commands.setup_overlay_paths(
        root, py_g, cfg_cd_gate
    )
    cfg_cd_built = regression_commands.build_run(
        root, work, py_g, cfg_cd_gate, "app/tests/unit/t.py", "test_x", "test_x"
    )
    assert cfg_cd_built is not None and "-p pytester" in cfg_cd_built[0][2]

    addopts_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export TEST_OPTS="-p pytester --cov=app --cov-fail-under=90"; export PYTEST_ADDOPTS="$TEST_OPTS"; pytest tests',
            ],
        },
    )
    ao_built = regression_commands.build_run(
        root, work, py_g, addopts_gate, "tests/t.py", "test_x", "test_x"
    )
    assert ao_built is not None
    assert "export PYTEST_ADDOPTS='-p pytester'" in ao_built[0][2]

    ds_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest", "--ds", "project.settings.test", "app/tests/unit"],
        },
    )
    ds_built = regression_commands.build_run(
        root, work, py_g, ds_gate, "app/tests/unit/t.py", "test_x", "test_x"
    )
    assert (
        ds_built is not None
        and "--ds" in ds_built[0]
        and "project.settings.test" in ds_built[0]
    )

    uv_proj_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["uv", "run", "--project", "app", "pytest", "app/tests"],
        },
    )
    uv_built = regression_commands.build_run(
        root, work, py_g, uv_proj_gate, "app/tests/unit/t.py", "test_x", "test_x"
    )
    assert uv_built is not None and uv_built[1]["UV_PROJECT_ENVIRONMENT"] == str(
        (root / "app/.venv").resolve()
    )

    env_u_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", 'env -u PYTHONHOME PYTHONPATH="$PWD/src" pytest'],
        },
    )
    eu_built = regression_commands.build_run(
        root, work, py_g, env_u_gate, "tests/t.py", "test_x", "test_x"
    )
    assert (
        eu_built is not None
        and "_he_py" in eu_built[0][2]
        and "-u PYTHONHOME" in eu_built[0][2]
    )

    u_pwd = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": ["sh", "-c", 'pytest "$PWD/app/tests/unit"'],
            "report": {"type": "python-tests", "tests": "u.xml"},
        },
    )
    i_pwd = cast(
        Gate,
        {
            "name": "int",
            "role": "tests",
            "command": ["sh", "-c", 'pytest "$PWD/app/tests/integration"'],
            "report": {"type": "python-tests", "tests": "i.xml"},
        },
    )
    owned = regression_red._ranked_owners(
        "app/tests/integration/t.py", [(py_g, u_pwd), (py_g, i_pwd)], root
    )
    assert owned and owned[0][1]["name"] == "int"


def test_r8_bun_dart_swift_extension_pkg_path_xcode_groups_and_symlink_pbx(
    tmp_path: Path,
) -> None:
    import regression_commands
    import regression_red
    import regression_swift

    root, work = tmp_path / "r8s", tmp_path / "w8s"
    for d in (root, work):
        (d / "web/tests").mkdir(parents=True)
        (d / "api/tests").mkdir(parents=True)
        (d / "dart_app/test").mkdir(parents=True)
        (d / "mono/Packages/Cart/Tests/CartTests").mkdir(parents=True)
        (d / "App.xcodeproj").mkdir(parents=True)
    (root / "web/package.json").write_text(
        '{"scripts": {"test": "bun test --preload \\"$PWD/tests/setup.ts\\""}}'
    )
    (root / "api/package.json").write_text('{"scripts": {"test": "bun test"}}')

    js_g = cast(Group, {"path": ".", "language": "javascript", "checks": []})
    web_gt = cast(
        Gate,
        {
            "name": "web",
            "role": "tests",
            "command": ["bun", "--cwd=web", "run", "test"],
        },
    )
    api_gt = cast(
        Gate,
        {
            "name": "api",
            "role": "tests",
            "command": ["bun", "--cwd=api", "run", "test"],
        },
    )
    owned_js = regression_red._ranked_owners(
        "api/tests/a.test.ts", [(js_g, web_gt), (js_g, api_gt)], root
    )
    assert owned_js and owned_js[0][1]["name"] == "api"

    web_built = regression_commands.build_run(
        root, work, js_g, web_gt, "web/tests/a.test.ts", "t", "t"
    )
    assert (
        web_built is not None
        and f"{(work / 'web').resolve()}/tests/setup.ts" in web_built[0]
    )

    sh_bun = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "mkdir -p coverage && bun test --coverage"],
        },
    )
    assert regression_commands.supported_runner(root / "web", js_g, sh_bun) is True

    dart_g = cast(Group, {"path": "dart_app", "language": "dart", "checks": []})
    dart_gt = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "export API_URL=http://127.0.0.1:9 && dart test"],
        },
    )
    dart_built = regression_commands.build_run(
        root, work, dart_g, dart_gt, "dart_app/test/a_test.dart", "t", "t"
    )
    assert (
        dart_built is not None and dart_built[1].get("API_URL") == "http://127.0.0.1:9"
    )

    (work / "mono/Packages/Cart/Package.swift").write_text(
        'let package = Package(name: "Cart", targets: [.testTarget(name: "CartTests")])\n'
    )
    (work / "mono/Packages/Cart/Tests/CartTests/CartTests+Refunds.swift").write_text(
        "extension CartTests {\n    func testRefund() {}\n}\n"
    )
    sw_g = cast(Group, {"path": "mono", "language": "swift", "checks": []})
    sw_gt = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["swift", "test", "--package-path", "Packages/Cart"],
        },
    )
    sw_built = regression_commands.build_run(
        root,
        work,
        sw_g,
        sw_gt,
        "mono/Packages/Cart/Tests/CartTests/CartTests+Refunds.swift",
        "testRefund",
        "testRefund",
    )
    assert sw_built is not None
    assert "--package-path" in sw_built[0] and "Packages/Cart" in sw_built[0]
    flt = sw_built[0][sw_built[0].index("--filter") + 1]
    assert re.search(flt, "CartTests.CartTests/testRefund()")

    two_smoke_pbx = (
        'FR01 = {isa = PBXFileReference; path = SmokeTests.swift; sourceTree = "<group>"; };\n'
        'FR02 = {isa = PBXFileReference; path = SmokeTests.swift; sourceTree = "<group>"; };\n'
        "BF01 = {isa = PBXBuildFile; fileRef = FR01; };\n"
        "BF02 = {isa = PBXBuildFile; fileRef = FR02; };\n"
        'GR01 = {isa = PBXGroup; children = (FR01,); path = UnitTests; sourceTree = "<group>"; };\n'
        'GR02 = {isa = PBXGroup; children = (FR02,); path = UITests; sourceTree = "<group>"; };\n'
        "BP01 = {isa = PBXSourcesBuildPhase; files = (BF01,); };\n"
        "BP02 = {isa = PBXSourcesBuildPhase; files = (BF02,); };\n"
        'NT01 = {isa = PBXNativeTarget; buildPhases = (BP01,); name = UnitTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        'NT02 = {isa = PBXNativeTarget; buildPhases = (BP02,); name = UITests; productType = "com.apple.product-type.bundle.ui-testing"; };\n'
    )
    assert (
        regression_swift._pbxproj_target(two_smoke_pbx, "UITests/SmokeTests.swift")
        == "UITests"
    )

    outside = tmp_path / "outside.pbxproj"
    outside.write_text(
        "/* End PBXBuildFile section */\n/* End PBXFileReference section */\n"
    )
    (work / "App.xcodeproj/project.pbxproj").symlink_to(outside)
    (root / "App.xcodeproj/project.pbxproj").write_text(
        two_smoke_pbx
        + "/* End PBXBuildFile section */\n/* End PBXFileReference section */\n"
    )
    regression_swift.sync_xcode_test_sources(
        root, work, {"UnitTests/SmokeTests.swift"}, set()
    )
    assert "FR01" not in outside.read_text()
