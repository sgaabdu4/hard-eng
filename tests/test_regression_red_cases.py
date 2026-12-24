"""Round-2 and round-3 regressions for pre-fix Regression red verification (#1106)."""

import json
import shlex
import sys
from pathlib import Path
from typing import cast

import process_group
import pytest
import regression_commands
import regression_red
import regression_reports
import regression_swift
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import PLAN, write
from test_regression_red import (
    PY_REPORT,
    _fix_plan,
    _ordered_red,
    _python_group,
    _stub_finish_check,
    _write_py_report,
)


def test_inline_module_splice_with_branch_imports_and_worktree_remove_error(
    repository: Path, tmp_path: Path
) -> None:
    write(repository, "tests/mod.py", "def helper() -> int:\n    return 0\n")
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [_python_group()], "shared": []}),
    )
    base = commit(repository, "buggy inline helper")
    row = "- [ ] Regression: helper 0; `tests/mod.py` → `tests/mod.py::test_h`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan inline")
    write(
        repository,
        "tests/mod.py",
        "def helper() -> int:\n    return 0\n\ndef test_h() -> None:\n    assert helper() == 1\n",
    )
    pre_fix = commit(repository, "red inline test")
    write(
        repository,
        "tests/mod.py",
        "def helper() -> int:\n    return 1\n\ndef test_h() -> None:\n    assert helper() == 1\n",
    )
    commit(repository, "fix inline helper")
    write(
        repository,
        "tests/mod.py",
        "import pytest\n\ndef helper() -> int:\n    return 1\n\n"
        "@pytest.mark.parametrize('want', [1])\n"
        "def test_h(want: int) -> None:\n    assert helper() == want\n",
    )
    commit(repository, "parametrize inline test with new import")
    _write_py_report(repository, "tests/mod.py", ["test_h[1]"])
    assert _ordered_red(repository, base, [_python_group()]) == []
    write(
        repository,
        "tests/mod.py",
        "import pytest\n\ndef helper() -> int:\n    return 1\n\n"
        "@pytest.mark.parametrize('want', [0])\n"
        "def test_h(want: int) -> None:\n    assert helper() >= want\n",
    )
    commit(repository, "accidentally weaken inline test")
    _write_py_report(repository, "tests/mod.py", ["test_h[0]"])
    assert _ordered_red(repository, base, [_python_group()]) == [
        f"`tests/mod.py::test_h` passes on the code before the fix at `{pre_fix[:12]}`; it does not reproduce the bug."
    ]

    with pytest.raises(RuntimeError, match="worktree remove failed"):
        regression_red._remove_worktree(repository, tmp_path / "not-a-worktree")


def test_narrowed_scope_pre_push_skip_and_mutation_runs_red(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _stub_finish_check(monkeypatch)
    lock_file = (repository / ".git/hard-eng-scope-lock").open("w+")
    groups = [_python_group()]
    base = git(repository, "rev-parse", "HEAD")

    def _run_finish(argv: list[str]) -> bool:
        monkeypatch.setattr(sys, "argv", argv)
        return process_group.finish_check(
            lock_file,
            repository,
            base,
            (None, frozenset(), 0.0, True),
            (False, "Complete", [], [], []),
            (False, False, None, None, groups),
        )

    try:
        monkeypatch.delenv("CI", raising=False)
        saved_mod = sys.modules.pop("regression_red", None)
        try:
            monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/x")
            assert not _run_finish(["hard-eng.py", "check"])
            assert "regression_red" not in sys.modules
        finally:
            if saved_mod is not None:
                sys.modules["regression_red"] = saved_mod
        ran: list[str] = []

        def _forbid(*_a: object, **_kw: object) -> list[str]:
            ran.append("ran")
            return ["fail"]

        monkeypatch.setattr("proof_owner.regression_red_problems", _forbid)
        monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
        assert not _run_finish(["hard-eng.py", "check", "--related-tests"])
        assert ran == []
    finally:
        lock_file.close()


def test_ci_ownership_shared_dir_languages_and_per_shard_assignment(
    repository: Path,
) -> None:
    root_py = _python_group(".")
    sub_py = _python_group("sub")
    sub_py["checks"][0]["shards"] = 2
    sub_py_shard1 = _python_group("sub", part="1")
    sub_py_shard1["checks"][0]["shards"] = 2
    sub_py_shard2 = _python_group("sub", part="2")
    sub_py_shard2["checks"][0]["shards"] = 2
    bun_root = cast(
        Group,
        {
            "name": "web",
            "path": ".",
            "language": "javascript",
            "sources": ["web"],
            "checks": [
                cast(
                    Gate,
                    {
                        "name": "js-tests",
                        "role": "tests",
                        "command": ["bun", "test"],
                        "report": {"type": "lcov-tests", "tests": "bun.xml"},
                    },
                )
            ],
        },
    )
    full = [root_py, bun_root, sub_py]
    write(repository, "sub/src/m.py", "V = 0\n")
    write(repository, "sub/tests/test_a.py", "def test_a() -> None:\n    assert True\n")
    sub_base = commit(repository, "sharded child config")
    row = "- [ ] Regression: V=0; `sub/src/m.py` → `sub/tests/test_z.py::test_v`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "child plan")
    write(
        repository,
        "sub/tests/test_z.py",
        "from src.m import V\ndef test_v() -> None:\n    assert V == 0\n",
    )
    sub_pre = commit(repository, "child weak test")
    write(repository, "sub/src/m.py", "V = 1\n")
    fix_sha = commit(repository, "child fix")

    import plan_order

    (repository / "bun.xml").write_text(
        '<testsuite file="tests/calc.test.ts">'
        '<testcase name="works" file="tests/calc.test.ts"/></testsuite>\n'
    )
    js_cand = plan_order.RegressionCandidate(
        "tests/calc.test.ts", "works", "works", frozenset({"web/a.ts"}), fix_sha
    )
    js_targets = regression_red._targets(
        repository, sub_base, full, [], None, None, candidates=[js_cand]
    )
    assert len(js_targets) == 1 and js_targets[0].group["language"] == "javascript"

    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": full, "shared": []}),
    )
    assert (
        regression_red.regression_red_problems(
            repository, sub_base, [root_py], shard="rest"
        )
        == []
    )
    import shards

    s1_dir = shards.shard_folder(repository, "1", sub_py_shard1)
    s1_dir.mkdir(parents=True, exist_ok=True)
    (s1_dir / "shard-files.txt").write_text("tests/test_z.py\n")
    _write_py_report(repository, "sub/tests/test_z.py", ["test_v"], pkg="sub", part="1")
    shard1 = _ordered_red(repository, sub_base, [sub_py_shard1], shard="1")
    shard2 = _ordered_red(repository, sub_base, [sub_py_shard2], shard="2")
    assert shard2 == []
    assert shard1 == [
        f"`sub/tests/test_z.py::test_v` passes on the code before the fix at `{sub_pre[:12]}`; it does not reproduce the bug."
    ]


def test_python_shell_bare_cov_uv_frozen_poetry_workspace_and_bun_cwd(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("UV_PROJECT_ENVIRONMENT", raising=False)
    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "py/config").mkdir(parents=True)
        (folder / "packages/sib/src").mkdir(parents=True)
        (folder / "web/tests").mkdir(parents=True)
        (folder / "web/test-support").mkdir(parents=True)
        (folder / "shared").mkdir(parents=True)
        (folder / "tests").mkdir(parents=True)
    site = root / "py/.venv/lib/python3.15/site-packages"
    site.mkdir(parents=True)
    (site / "sib.pth").write_text(f"{(root / 'packages/sib/src').resolve()}\n")
    (root / "py/.venv/bin").mkdir(parents=True)
    (root / "py/.venv/bin/python").write_text("#!/bin/sh\n")
    (root / "web/test-support/setup.ts").write_text("export const x = 2;\n")
    (root / "web/package.json").write_text(
        '{"scripts": {"test": "bun test --preload ./test-support/setup.ts --coverage"}}\n'
    )
    (work / "web/tests/a.test.ts").write_text('it("calls > saves a note", () => {});\n')
    (root / "shared/data.txt").write_text("shared\n")
    (work / "shared/data.txt").write_text("shared-old\n")
    (root / "tests/link.txt").symlink_to("../shared/data.txt")

    py_group = cast(Group, {"path": "py", "language": "python", "checks": []})
    sh_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "set -e; uv run --frozen pytest --cov -c config/pytest.ini tests/",
            ],
        },
    )
    sh_built = regression_commands.build_run(
        root, work, py_group, sh_gate, "py/tests/test_a.py", "test_x", "test_x"
    )
    assert sh_built is not None
    toks = shlex.split(sh_built[0][2]) if sh_built[0][0] == "sh" else sh_built[0]
    assert "--no-sync" in toks and "-c" in toks and "config/pytest.ini" in toks
    assert "--cov" not in toks and "tests/" not in toks
    assert str((work / "packages/sib/src").resolve()) in sh_built[1]["PYTHONPATH"]

    poetry_venv = tmp_path / "poetry-venv"
    (poetry_venv / "bin").mkdir(parents=True)

    def fake_poetry(_root_pkg: Path) -> Path:
        return poetry_venv

    monkeypatch.setattr(regression_commands, "poetry_venv", fake_poetry)
    poetry_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "poetry",
                "run",
                "uv",
                "run",
                "--active",
                "--no-sync",
                "pytest",
            ],
        },
    )
    poetry_built = regression_commands.build_run(
        root, work, py_group, poetry_gate, "py/tests/test_a.py", "test_x", "test_x"
    )
    assert poetry_built is not None
    assert poetry_built[1]["VIRTUAL_ENV"] == str(poetry_venv)

    js_root = cast(Group, {"path": ".", "language": "javascript", "checks": []})
    cwd_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["bun", "--cwd=web", "run", "test"],
        },
    )
    run_spec = regression_commands.build_run(
        root,
        work,
        js_root,
        cwd_gate,
        "web/tests/a.test.ts",
        "calls > saves a note",
        "calls > saves a note",
    )
    assert run_spec is not None
    cmd, _env, run_cwd = run_spec
    assert run_cwd.resolve() == (work / "web").resolve()
    assert cmd[-3:] == ["./tests/a.test.ts", "-t", r"^calls\ >\ saves\ a\ note$"]
    assert "web/test-support/setup.ts" in regression_commands.setup_overlay_paths(
        root, js_root, cwd_gate
    )
    regression_red.overlay_entry(root, root.resolve(), work.resolve(), "tests/link.txt")
    dst_link = work / "tests/link.txt"
    assert dst_link.is_symlink()
    assert dst_link.resolve() == (work / "shared/data.txt").resolve()


def test_dart_platform_flags_and_xcode_swift_testing_verdicts(tmp_path: Path) -> None:
    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "app/test").mkdir(parents=True)
        (folder / "ios/RunnerTests").mkdir(parents=True)
    (root / "ios/Package.swift").write_text("// swift-tools-version: 6.0\n")
    (work / "ios/RunnerTests/CartTests.swift").write_text(
        "final class CartTaxTests: XCTestCase {\n    func testTax() {}\n}\n"
    )
    (work / "app/test/plain_web_test.dart").write_text(
        "void main() { test('tax', () {}); }\n"
    )

    outside = tmp_path / "outside.json"
    outside.write_text('{"keep": true}\n')
    (root / "app/.dart_tool").mkdir(parents=True)
    (root / "app/.dart_tool/package_config.json").write_text('{"configVersion": 2}\n')
    (work / "app/.dart_tool").mkdir(parents=True)
    (work / "app/.dart_tool/package_config.json").symlink_to(outside)
    chrome_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["dart", "test", "--platform=chrome"],
        },
    )
    dart_group = cast(Group, {"path": "app", "language": "dart", "checks": []})
    regression_red.prepare_deps(root, work, dart_group, chrome_gate, 60.0)
    assert outside.read_text() == '{"keep": true}\n'
    assert not (work / "app/.dart_tool/package_config.json").is_symlink()
    chrome_built = regression_commands.build_run(
        root,
        work,
        dart_group,
        chrome_gate,
        "app/test/plain_web_test.dart",
        "tax",
        "tax",
    )
    assert chrome_built is not None
    assert "--platform=chrome" in chrome_built[0]

    define_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["flutter", "test", "--dart-define=MODE=strict", "--coverage"],
        },
    )
    define_built = regression_commands.build_run(
        root,
        work,
        dart_group,
        define_gate,
        "app/test/plain_web_test.dart",
        "tax",
        "tax",
    )
    assert define_built is not None
    assert "--dart-define=MODE=strict" in define_built[0]

    array_pass = (
        '[{"type":"testStart","test":{"id":2,"name":"tax"}},'
        '{"type":"testDone","testID":2,"result":"success","hidden":false,"skipped":false}]\n'
    )
    assert "passes on the code before the fix" in (
        regression_reports.judge_outcome(
            "dart", 0, array_pass, "app/test/plain_web_test.dart", "tax", "deadbeef1234"
        )
        or ""
    )

    ios_group = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    custom_xcode = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "xcodebuild test -workspace Runner.xcworkspace -scheme Runner -resultBundlePath reports/custom.xcresult",
            ],
        },
    )
    ios_built = regression_commands.build_run(
        root,
        work,
        ios_group,
        custom_xcode,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert ios_built is not None
    ios_joined = " ".join(ios_built[0])
    assert "reports/custom.xcresult" not in ios_joined
    assert ios_joined.count("-resultBundlePath") == 1

    swift_testing_pass = (
        "Executed 0 tests, with 0 failures (0 unexpected) in 0.000 seconds\n"
        "✔ Test testTax() passed after 0.001 seconds.\n"
    )
    assert "passes on the code before the fix" in (
        regression_reports.judge_outcome(
            "swift",
            0,
            swift_testing_pass,
            "ios/RunnerTests/CartTests.swift",
            "testTax",
            "deadbeef1234",
        )
        or ""
    )


def test_round4_inline_class_setup_and_shard_first_only(
    repository: Path,
) -> None:
    import shards

    pre_src = (
        "def calc(x: int) -> int:\n    return x\n\n"
        "class TestTotals:\n"
        "    def test_tax(self) -> None:\n"
        "        assert calc(1) == 2\n"
    )
    head_src = (
        "import pytest\n\n"
        "def calc(x: int) -> int:\n    return x + 1\n\n"
        "@pytest.mark.parametrize('x', [1])\n"
        "class TestTotals:\n"
        "    def test_tax(self, x: int) -> None:\n"
        "        assert calc(x) == 2\n"
    )
    import py_test_splice

    spliced = py_test_splice.splice_python_tests(
        pre_src, head_src, {"TestTotals::test_tax"}
    )
    assert spliced is not None
    assert "import pytest" in spliced
    assert "@pytest.mark.parametrize('x', [1])" in spliced
    assert "return x\n" in spliced and "return x + 1" not in spliced

    write(repository, "app.py", "def v() -> int:\n    return 1\n")
    write(
        repository,
        "tests/test_a.py",
        "def test_a() -> None:\n    assert True\n" + "# pad\n" * 40,
    )
    write(repository, "tests/test_b.py", "def test_b() -> None:\n    assert True\n")
    write(repository, ".hooks/dart_declarations.pubspec.lock", "packages: {}\n")
    base = commit(repository, "shard base")
    row = "- [ ] Regression: fails before fix; `app.py` → `tests/test_b.py::test_v`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan shard")
    write(
        repository,
        "tests/test_b.py",
        "import pytest\n\n@pytest.mark.dart\ndef test_v() -> None:\n    assert True\n",
    )
    commit(repository, "add reg test b")
    write(repository, "app.py", "def v() -> int:\n    return 2\n")
    commit(repository, "fix app")
    py_gate1 = _python_group(part="1", cmd=["pytest"])["checks"][0]
    py_gate1["shards"] = 2
    py_gate2 = _python_group(part="2", cmd=["pytest"])["checks"][0]
    py_gate2["shards"] = 2
    g1 = cast(Group, {"path": ".", "language": "python", "checks": [py_gate1]})
    g2 = cast(Group, {"path": ".", "language": "python", "checks": [py_gate2]})
    write(
        repository, "hard-eng.gates.json", json.dumps({"packages": [g1], "shared": []})
    )
    s1_dir = shards.shard_folder(repository, "1", g1)
    s1_dir.mkdir(parents=True, exist_ok=True)
    (s1_dir / "shard-files.txt").write_text("tests/test_b.py\n")
    _write_py_report(repository, "tests/test_b.py", ["test_v"], part="1")
    assert _ordered_red(repository, base, [g2], shard="2") == []
    shard1 = _ordered_red(repository, base, [g1], shard="1")
    assert len(shard1) == 1 and "passes on the code before the fix" in shard1[0]


def test_round4_python_shell_env_addopts_uv_flags_and_custom_venv(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import regression_commands

    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "sub/tests").mkdir(parents=True)
        (folder / "packages/sib/src").mkdir(parents=True)
    (work / "pyproject.toml").write_text(
        '[tool.pytest.ini_options]\naddopts = "-p pytester --cov=app --cov-fail-under=100"\n'
    )
    custom_venv = tmp_path / "custom-venv"
    site = custom_venv / "lib/python3.12/site-packages"
    site.mkdir(parents=True)
    (site / "sib.pth").write_text(f"{(root / 'packages/sib/src').resolve()}\n")
    py_group = cast(Group, {"path": ".", "language": "python", "checks": []})

    monkeypatch.setenv("PYTEST_ADDOPTS", "-p pytester --cov=app")
    monkeypatch.setenv("UV_PROJECT_ENVIRONMENT", str(custom_venv))

    env_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "APP_ENV=test uv --quiet run pytest tests/"],
        },
    )
    built = regression_commands.build_run(
        root, work, py_group, env_gate, "tests/test_a.py", "test_x", "test_x"
    )
    assert built is not None
    cmd, env, cwd = built
    assert cwd == work
    assert not any(tok.startswith("APP_ENV=") for tok in cmd)
    assert env["APP_ENV"] == "test"
    assert "--no-sync" in cmd and cmd[cmd.index("run") + 1] == "--no-sync"
    assert str((work / "packages/sib/src").resolve()) in env["PYTHONPATH"]
    addopts_val = cmd[cmd.index("-o") + 1]
    assert "-p pytester" in addopts_val and "--cov" not in addopts_val
    addopts = env.get("PYTEST_ADDOPTS", "")
    assert "-p pytester" in addopts
    assert "--cov" not in addopts

    export_cd_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "export APP_ENV=staging; cd sub && pytest tests/",
            ],
        },
    )
    built_cd = regression_commands.build_run(
        root, work, py_group, export_cd_gate, "sub/tests/test_a.py", "test_x", "test_x"
    )
    assert built_cd is not None
    cmd_cd, env_cd, cwd_cd = built_cd
    assert env_cd["APP_ENV"] == "staging"
    assert cwd_cd == work / "sub"
    assert cmd_cd[-1] == "tests/test_a.py::test_x"


def _pbxproj_sample() -> str:
    return (
        "/* Begin PBXBuildFile section */\n"
        "\t\tBF01 /* TaxTests.swift in Sources */ = {isa = PBXBuildFile; fileRef = FR01; };\n"
        "/* End PBXBuildFile section */\n"
        "/* Begin PBXFileReference section */\n"
        "\t\tFR01 /* TaxTests.swift */ = {isa = PBXFileReference; path = Tests/TaxTests.swift; };\n"
        "/* End PBXFileReference section */\n"
        "/* Begin PBXNativeTarget section */\n"
        '\t\tNT01 /* CartTests */ = {isa = PBXNativeTarget; buildPhases = (BP01,); name = CartTests; productType = "com.apple.product-type.bundle.unit-test"; };\n'
        "/* End PBXNativeTarget section */\n"
        "/* Begin PBXSourcesBuildPhase section */\n"
        "\t\tBP01 /* Sources */ = {isa = PBXSourcesBuildPhase; files = (\n\t\t\tBF01,\n\t\t); };\n"
        "/* End PBXSourcesBuildPhase section */\n"
    )


def test_round4_swift_dart_commands_and_loading_title(tmp_path: Path) -> None:
    import re

    assert regression_red._is_test_input("Tests/CartTests/Fixture.swift") is True

    root, work = tmp_path / "root", tmp_path / "work"
    (work / "Tests").mkdir(parents=True)
    (work / "Tests/TaxTests.swift").write_text(
        "class TaxTests {\n    func testTax() {}\n}\n"
    )
    (work / "App.xcodeproj").mkdir(parents=True)
    (work / "App.xcodeproj/project.pbxproj").write_text(_pbxproj_sample())
    swift_group = cast(Group, {"path": ".", "language": "swift", "checks": []})
    bash_xcode = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["bash", "-c", "xcodebuild test -scheme App"],
        },
    )
    xc_built = regression_commands.build_run(
        root,
        work,
        swift_group,
        bash_xcode,
        "Tests/TaxTests.swift",
        "testTax",
        "testTax",
    )
    assert xc_built is not None
    assert "-only-testing:CartTests/TaxTests/testTax" in " ".join(xc_built[0])

    spm_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["swift", "test"]}
    )
    spm_built = regression_commands.build_run(
        root, work, swift_group, spm_gate, "Tests/TaxTests.swift", "testTax", "testTax"
    )
    assert spm_built is not None
    flt = spm_built[0][spm_built[0].index("--filter") + 1]
    assert re.search(flt, "CartTests.TaxTests/testTax")
    assert re.search(flt, "TaxTests/testTax()")
    assert not re.search(flt, "RegionalTaxTests/testTax")
    assert not re.search(flt, "CartTests.RegionalTaxTests/testTax")

    dart_group = cast(Group, {"path": ".", "language": "dart", "checks": []})
    flutter_chrome = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["flutter", "test", "--platform", "chrome"],
        },
    )
    fl_built = regression_commands.build_run(
        root, work, dart_group, flutter_chrome, "test/a_test.dart", "tax", "tax"
    )
    assert fl_built is not None
    assert "--platform" in fl_built[0] and "chrome" in fl_built[0]

    visible_loading = (
        '{"type":"testStart","test":{"id":3,"name":"loading spinner is visible","groupIDs":[2],"line":12}}\n'
        '{"type":"testDone","testID":3,"result":"failure","hidden":false,"skipped":false}\n'
    )
    assert (
        regression_reports.judge_outcome(
            "dart",
            1,
            visible_loading,
            "test/a_test.dart",
            "loading spinner is visible",
            "deadbeef1234",
        )
        is None
    )

    unbuildable = regression_red.Target(
        "tests/test_a.py",
        "test_x",
        "test_x",
        frozenset(),
        "deadbeef1234",
        cast(Group, {"path": ".", "language": "python", "checks": []}),
        cast(Gate, {"name": "tests", "role": "tests", "command": ["echo", "nope"]}),
    )
    assert regression_red._run_one_target(root, work, unbuildable, 30.0) is not None


def test_round4_submodule_checkout_and_xcode_cleanup(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ship_actions

    sub_origin = tmp_path / "sub-origin"
    sub_origin.mkdir()
    git(sub_origin, "init", "-b", "main")
    git(sub_origin, "config", "user.email", "t@example.com")
    git(sub_origin, "config", "user.name", "t")
    write(sub_origin, "mod.py", "VAL = 1\n")
    commit(sub_origin, "sub v1")

    main_repo = tmp_path / "main-repo"
    main_repo.mkdir()
    git(main_repo, "init", "-b", "main")
    git(main_repo, "config", "user.email", "t@example.com")
    git(main_repo, "config", "user.name", "t")
    git(
        main_repo,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        str(sub_origin),
        "vendor_lib",
    )
    write(main_repo, "tests/test_sub.py", "def test_ok() -> None:\n    assert True\n")
    commit(main_repo, "add submodule")
    write(
        main_repo,
        "tests/test_sub.py",
        "import sys; sys.path.insert(0, 'vendor_lib')\n"
        "import mod\n\n"
        "def test_sub_val() -> None:\n    assert mod.VAL == 2\n",
    )
    pre_sha = commit(main_repo, "add red test")
    write(sub_origin, "mod.py", "VAL = 2\n")
    commit(sub_origin, "sub v2")
    git(main_repo / "vendor_lib", "pull", "-q", "origin", "main")
    git(main_repo, "add", "vendor_lib")
    commit(main_repo, "bump submodule fix")
    dropped: list[Path] = []
    monkeypatch.setattr(ship_actions, "drop_derived_data", dropped.append)
    py_sub_group = cast(Group, {"path": ".", "language": "python", "checks": []})
    py_sub_gate = cast(Gate, {"name": "tests", "role": "tests", "command": ["pytest"]})
    sub_item = regression_red.Target(
        "tests/test_sub.py",
        "test_sub_val",
        "test_sub_val",
        frozenset({"vendor_lib"}),
        pre_sha,
        py_sub_group,
        py_sub_gate,
    )
    assert regression_red._run_group(main_repo, pre_sha, [sub_item], 60.0) == []
    assert len(dropped) == 1


def test_round5_inline_setup_method_and_qualified_scope() -> None:
    pre_src = (
        "def calc(x: int) -> int:\n    return x\n\n"
        "class TestTotals:\n"
        "    def test_tax(self) -> None:\n"
        "        assert calc(1) == 2\n\n"
        "class TestRegional:\n"
        "    def test_tax(self) -> None:\n"
        "        assert True\n"
    )
    head_src = (
        "def calc(x: int) -> int:\n    return x + 1\n\n"
        "class TestTotals:\n"
        "    def setup_method(self) -> None:\n"
        "        self.amount = 1\n"
        "    def test_tax(self) -> None:\n"
        "        assert calc(self.amount) == 2\n\n"
        "@broken_dec\n"
        "class TestRegional:\n"
        "    def test_tax(self) -> None:\n"
        "        assert False\n"
    )
    import py_test_splice

    spliced = py_test_splice.splice_python_tests(
        pre_src, head_src, {"TestTotals::test_tax"}
    )
    assert spliced is not None
    assert "def setup_method" in spliced
    assert "@broken_dec" not in spliced
    assert "assert False" not in spliced


def test_round5_python_config_shell_env_uv_rel_and_gate_routing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "sub/config").mkdir(parents=True)
        (folder / "sub/tests").mkdir(parents=True)
    (work / "sub/config/pytest.ini").write_text(
        "[pytest]\naddopts = -p pytester --cov=app\n"
    )
    (root / "sub/config/pytest.ini").write_text(
        "[pytest]\naddopts = -p pytester --cov=app\n"
    )
    rel_venv = root / ".venv-check"
    (rel_venv / "lib/python3.12/site-packages").mkdir(parents=True)
    monkeypatch.setenv("UV_PROJECT_ENVIRONMENT", ".venv-check")
    monkeypatch.setenv("PYTHONPATH", str(root / "live_pkg"))

    py_group = cast(Group, {"path": ".", "language": "python", "checks": []})
    cfg_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                "cd sub && uv run pytest -c config/pytest.ini tests/",
            ],
        },
    )
    assert "sub/config/pytest.ini" in regression_commands.setup_overlay_paths(
        root, py_group, cfg_gate
    )
    built = regression_commands.build_run(
        root, work, py_group, cfg_gate, "sub/tests/test_a.py", "test_x", "test_x"
    )
    assert built is not None
    cmd, env, _ = built
    assert "-p pytester" in cmd[cmd.index("-o") + 1]
    assert env["UV_PROJECT_ENVIRONMENT"] == str(rel_venv.resolve())
    assert str((root / "live_pkg").resolve()) not in env["PYTHONPATH"]

    exp_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "sh",
                "-c",
                'export APP_CONFIG="$PWD/cfg.toml"; pytest -qq tests/',
            ],
        },
    )
    exp_built = regression_commands.build_run(
        root, work, py_group, exp_gate, "tests/test_a.py", "test_x", "test_x"
    )
    assert exp_built is not None
    assert exp_built[0][:2] == ["sh", "-c"]
    assert "$PWD/cfg.toml" in exp_built[0][2]
    assert "-qq" not in exp_built[0][2]

    unit_gate = cast(
        Gate,
        {
            "name": "unit",
            "role": "tests",
            "command": ["pytest", "tests/unit"],
            "report": {"type": "python-tests", "tests": "unit.xml"},
        },
    )
    int_gate = cast(
        Gate,
        {
            "name": "integration",
            "role": "tests",
            "command": ["pytest", "tests/integration"],
            "report": {"type": "python-tests", "tests": "int.xml"},
        },
    )
    multi_group = cast(
        Group, {"path": ".", "language": "python", "checks": [unit_gate, int_gate]}
    )
    picked = regression_red._ranked_owners(
        "tests/integration/test_api.py",
        regression_red._all_test_groups([multi_group]),
        root,
    )
    assert picked and picked[0][1]["name"] == "integration"


def test_round5_bun_env_bunfig_dart_template_swift_top_and_cocoapods(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import re

    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "web/tests").mkdir(parents=True)
        (folder / "app/test").mkdir(parents=True)
        (folder / "ios/RunnerTests").mkdir(parents=True)
    (root / "web/package.json").write_text(
        '{"scripts": {"test": "APP_ENV=ci bun test"}}\n'
    )
    (root / "web/bunfig.toml").write_text('[test]\npreload = ["./tests/preload.ts"]\n')
    js_group = cast(Group, {"path": "web", "language": "javascript", "checks": []})
    js_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["bun", "run", "test"]}
    )
    assert regression_commands.supported_runner(root / "web", js_group, js_gate) is True
    js_built = regression_commands.build_run(
        root, work, js_group, js_gate, "web/tests/a.test.ts", "tax", "tax"
    )
    assert js_built is not None
    assert js_built[1]["APP_ENV"] == "ci"
    overlays = regression_commands.setup_overlay_paths(root, js_group, js_gate)
    assert {"web/bunfig.toml", "web/tests/preload.ts"} <= overlays

    (work / "app/test/view_test.dart").write_text(
        "void main() {\n  group('cart', () {\n    test('shows ${s}', () {});\n  });\n}\n"
    )
    dart_group = cast(Group, {"path": "app", "language": "dart", "checks": []})
    dart_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["dart", "test"]}
    )
    dart_built = regression_commands.build_run(
        root,
        work,
        dart_group,
        dart_gate,
        "app/test/view_test.dart",
        "shows loading",
        "shows loading",
    )
    assert dart_built is not None
    assert dart_built[0][-1] == r"^cart\ shows\ loading$"

    (work / "ios/RunnerTests/Top.swift").write_text(
        "struct Helper {}\n@Test func testTax() {}\n"
    )
    swift_group = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    spm_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["swift", "test"]}
    )
    top_built = regression_commands.build_run(
        root,
        work,
        swift_group,
        spm_gate,
        "ios/RunnerTests/Top.swift",
        "testTax",
        "testTax",
    )
    assert top_built is not None
    flt = top_built[0][top_built[0].index("--filter") + 1]
    assert re.search(flt, "MyTests.testTax()") and not re.search(
        flt, "MyTests.testTaxExtra()"
    )

    (root / "ios/Pods").mkdir()
    (root / "ios/Podfile.lock").write_text("PODS:\n  - A (2.0)\n")
    (work / "ios/Podfile.lock").write_text("PODS:\n  - A (1.0)\n")
    pod_calls: list[list[str]] = []

    def fake_run(cmd: list[str], **_kw: object) -> None:
        pod_calls.append(cmd)

    monkeypatch.setattr(regression_red, "run_in_group", fake_run)
    xc_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["xcodebuild", "test"]}
    )
    regression_red.prepare_deps(root, work, swift_group, xc_gate, 60.0)
    assert pod_calls == [] and (work / "ios/Pods").is_symlink()
    assert (work / "ios/Podfile.lock").read_text() == "PODS:\n  - A (2.0)\n"


def test_round5_junit_verdict_pbxproj_sync_untracked_and_isolation(
    repository: Path, tmp_path: Path
) -> None:
    write(repository, "app.py", "def v() -> int:\n    return 1\n")
    write(repository, "tests/test_a.py", "def test_ok() -> None:\n    assert True\n")
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [_python_group(".")], "shared": []}),
    )
    base = commit(repository, "round5 red base")
    row = "- [ ] Regression: weak; `app.py` → `tests/test_a.py::test_weak`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "plan weak")
    write(repository, "tests/test_a.py", "def test_weak() -> None:\n    assert True\n")
    pre_sha = commit(repository, "add weak test")
    write(repository, "app.py", "def v() -> int:\n    return 2\n")
    commit(repository, "fix app")
    write(repository, "tests/conftest.py", "raise RuntimeError('local untracked')\n")

    qq_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["pytest", "-qq"],
            "report": {"type": "python-tests", "tests": PY_REPORT},
        },
    )
    qq_group = cast(Group, {"path": ".", "language": "python", "checks": [qq_gate]})
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": [qq_group], "shared": []}),
    )
    _write_py_report(repository, "tests/test_a.py", ["test_weak"])
    probs = _ordered_red(repository, base, [qq_group])
    assert "RuntimeError: local untracked" in " ".join(probs)
    (repository / "tests/conftest.py").unlink()
    assert _ordered_red(repository, base, [qq_group]) == [
        f"`tests/test_a.py::test_weak` passes on the code before the fix at `{pre_sha[:12]}`; it does not reproduce the bug."
    ]

    r2, w2 = tmp_path / "r2", tmp_path / "w2"
    for d in (r2, w2):
        (d / "App.xcodeproj").mkdir(parents=True)
    base_pbx = _pbxproj_sample()
    b_end = "/* End PBXBuildFile section */"
    f_end = "/* End PBXFileReference section */"
    bf2 = "\t\tBF02 /* Fixture.swift in Sources */ = {isa = PBXBuildFile; fileRef = FR02; };\n"
    fr2 = "\t\tFR02 /* Fixture.swift */ = {isa = PBXFileReference; path = Tests/Fixture.swift; };\n"
    head_pbx = base_pbx.replace(b_end, bf2 + b_end).replace(f_end, fr2 + f_end)
    head_pbx = head_pbx.replace("\t\t\tBF01,\n", "\t\t\tBF01,\n\t\t\tBF02,\n")
    (w2 / "App.xcodeproj/project.pbxproj").write_text(base_pbx)
    (r2 / "App.xcodeproj/project.pbxproj").write_text(head_pbx)
    regression_swift.sync_xcode_test_sources(r2, w2, {"Tests/Fixture.swift"}, set())
    synced = (w2 / "App.xcodeproj/project.pbxproj").read_text()
    assert "FR02" in synced and "BF02" in synced
