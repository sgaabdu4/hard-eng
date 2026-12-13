"""Round-2 and round-3 regressions for pre-fix Regression red verification (#1106)."""

import sys
from pathlib import Path
from typing import cast

import gate_times
import process_group
import project_files
import pytest
import regression_red
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import PLAN, write
from test_regression_red import RAN_ROOT, _fix_plan, _python_group, _stub_finish_check


def test_inline_module_splice_with_branch_imports_and_worktree_remove_error(
    repository: Path, tmp_path: Path
) -> None:
    write(repository, "tests/mod.py", "def helper() -> int:\n    return 0\n")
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
    assert (
        regression_red.regression_red_problems(
            repository, base, [_python_group()], ran=RAN_ROOT
        )
        == []
    )
    write(
        repository,
        "tests/mod.py",
        "import pytest\n\ndef helper() -> int:\n    return 1\n\n"
        "@pytest.mark.parametrize('want', [0])\n"
        "def test_h(want: int) -> None:\n    assert helper() >= want\n",
    )
    commit(repository, "accidentally weaken inline test")
    assert regression_red.regression_red_problems(
        repository, base, [_python_group()], ran=RAN_ROOT
    ) == [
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
    try:
        monkeypatch.delenv("CI", raising=False)
        saved_mod = sys.modules.pop("regression_red", None)
        try:
            for push_ref, partial in ((None, True), ("refs/heads/fix/x", False)):
                if push_ref is None:
                    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
                else:
                    monkeypatch.setenv("HARD_ENG_PUSH_REF", push_ref)
                process_group.clean_start(
                    lock_file, repository, base, "Complete", partial
                )
                gate_times.settle_gate_time(repository, "./tests", False, 1.0)
                assert "./tests" not in process_group.SETTLED
                failed = process_group.finish_check(
                    lock_file,
                    repository,
                    base,
                    (None, frozenset(), 0.0, True),
                    (False, "Complete", [], [], []),
                    (False, False, None, None, groups),
                )
                assert not failed
                assert "regression_red" not in sys.modules

            monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
            monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(repository))
            process_group.clean_start(lock_file, repository, base, "Complete", False)
            assert process_group.RED[0] is True
            gate_times.settle_gate_time(repository, "./tests", False, 1.0)
            assert process_group.SETTLED.get("./tests") is False
        finally:
            if saved_mod is not None:
                sys.modules["regression_red"] = saved_mod
            process_group.SETTLED.clear()
            process_group.RED[0] = False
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
                    {"name": "js-tests", "role": "tests", "command": ["bun", "test"]},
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
    commit(repository, "child fix")

    owner = regression_red._owner_for(
        "tests/calc.test.ts", regression_red._all_test_groups(full)
    )
    assert owner is not None and owner[0]["language"] == "javascript"

    with project_files.keeping("references"):
        project_files.KEPT["references"][("config_groups", str(repository))] = full
        assert (
            regression_red.regression_red_problems(
                repository, sub_base, [root_py], shard="rest", ran={"./tests": False}
            )
            == []
        )
        shard1 = regression_red.regression_red_problems(
            repository,
            sub_base,
            [sub_py_shard1],
            shard="1",
            ran={"sub/tests@shard": False},
        )
        shard2 = regression_red.regression_red_problems(
            repository,
            sub_base,
            [sub_py_shard2],
            shard="2",
            ran={"sub/tests@shard": False},
        )
        assert sorted([len(shard1), len(shard2)]) == [0, 1]
        found = shard1 or shard2
        assert found == [
            f"`sub/tests/test_z.py::test_v` passes on the code before the fix at `{sub_pre[:12]}`; it does not reproduce the bug."
        ]


def test_python_shell_bare_cov_uv_frozen_poetry_workspace_and_bun_cwd(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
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
    sh_built = regression_red.single_test_command(
        root, work, py_group, sh_gate, "py/tests/test_a.py", "test_x", "test_x"
    )
    assert sh_built is not None
    assert "--no-sync" in sh_built[0]
    assert "-c" in sh_built[0] and "config/pytest.ini" in sh_built[0]
    assert "--cov" not in sh_built[0] and "tests/" not in sh_built[0]
    assert str((work / "packages/sib/src").resolve()) in sh_built[1]["PYTHONPATH"]

    poetry_venv = tmp_path / "poetry-venv"
    (poetry_venv / "bin").mkdir(parents=True)

    def fake_poetry(_root_pkg: Path) -> Path:
        return poetry_venv

    monkeypatch.setattr(regression_red, "_poetry_venv", fake_poetry)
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
    poetry_built = regression_red.single_test_command(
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
    run_spec = regression_red._build_run(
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
    assert cmd[-3:] == ["tests/a.test.ts", "-t", r"^calls\ >\ saves\ a\ note$"]
    assert "web/test-support/setup.ts" in regression_red._setup_overlay_paths(
        root, js_root, cwd_gate
    )

    regression_red._copy_if_regular(
        root, root.resolve(), work.resolve(), "tests/link.txt"
    )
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
    dart_group = cast(Group, {"path": "app", "language": "dart", "checks": []})
    regression_red._prepare_deps(root, work, dart_group)
    assert outside.read_text() == '{"keep": true}\n'
    assert not (work / "app/.dart_tool/package_config.json").is_symlink()

    chrome_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["dart", "test", "--platform=chrome"],
        },
    )
    chrome_built = regression_red.single_test_command(
        root,
        work,
        dart_group,
        chrome_gate,
        "app/test/plain_web_test.dart",
        "tax",
        "tax",
    )
    assert chrome_built is not None and "--platform=chrome" in chrome_built[0]

    define_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["flutter", "test", "--dart-define=MODE=strict", "--coverage"],
        },
    )
    define_built = regression_red.single_test_command(
        root,
        work,
        dart_group,
        define_gate,
        "app/test/plain_web_test.dart",
        "tax",
        "tax",
    )
    assert define_built is not None and "--dart-define=MODE=strict" in define_built[0]

    dart_target = regression_red.Target(
        "app/test/plain_web_test.dart",
        "tax",
        "tax",
        frozenset(),
        "deadbeef1234",
        dart_group,
        chrome_gate,
    )
    array_pass = (
        '[{"type":"testStart","test":{"id":2,"name":"tax"}},'
        '{"type":"testDone","testID":2,"result":"success","hidden":false,"skipped":false}]\n'
    )
    assert "passes on the code before the fix" in (
        regression_red._judge_outcome("dart", 0, array_pass, dart_target) or ""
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
    ios_built = regression_red.single_test_command(
        root,
        work,
        ios_group,
        custom_xcode,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert ios_built is not None
    assert "reports/custom.xcresult" not in ios_built[0][2]
    assert ios_built[0][2].count("-resultBundlePath") == 1

    spm_target = regression_red.Target(
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
        frozenset(),
        "deadbeef1234",
        ios_group,
        custom_xcode,
    )
    swift_testing_pass = (
        "Executed 0 tests, with 0 failures (0 unexpected) in 0.000 seconds\n"
        "✔ Test testTax() passed after 0.001 seconds.\n"
    )
    assert "passes on the code before the fix" in (
        regression_red._judge_outcome("swift", 0, swift_testing_pass, spm_target) or ""
    )
