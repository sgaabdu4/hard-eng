"""Round-2 regressions for pre-fix Regression red verification: scope, splicing, overlays, and structured verdicts (#1106)."""

import json
import sys
from pathlib import Path
from typing import cast

import gate_times
import process_group
import pytest
import regression_red
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import PLAN, write
from test_regression_red import RAN_ROOT, _fix_plan, _python_group


def test_inline_module_splice_and_worktree_remove_error(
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
    assert (
        regression_red.regression_red_problems(
            repository, base, [_python_group()], ran=RAN_ROOT
        )
        == []
    )
    write(
        repository,
        "tests/mod.py",
        "def helper() -> int:\n    return 1\n\ndef test_h() -> None:\n    assert helper() >= 0\n",
    )
    commit(repository, "accidentally weaken inline test")
    assert regression_red.regression_red_problems(
        repository, base, [_python_group()], ran=RAN_ROOT
    ) == [
        f"`tests/mod.py::test_h` passes on the code before the fix at `{pre_fix[:12]}`; it does not reproduce the bug."
    ]

    with pytest.raises(RuntimeError, match="worktree remove failed"):
        regression_red._remove_worktree(repository, tmp_path / "not-a-worktree")


def test_narrowed_scope_and_pre_push_skip_before_import(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import plans

    def noop(*_args: object, **_kwargs: object) -> None:
        return None

    def nope(*_args: object, **_kwargs: object) -> bool:
        return False

    monkeypatch.setattr(process_group, "save_installed", noop)
    monkeypatch.setattr(process_group, "ci_duties", nope)
    monkeypatch.setattr(process_group, "record_pass", noop)
    monkeypatch.setattr(change_size, "plan_skips", nope)
    monkeypatch.setattr(plans, "report_stage", noop)

    lock_file = (repository / ".git/hard-eng-scope-lock").open("w+")
    groups = [_python_group()]
    base = git(repository, "rev-parse", "HEAD")
    try:
        monkeypatch.delenv("HARD_ENG_ONE_COMMIT", raising=False)
        monkeypatch.delenv("CI", raising=False)
        saved_mod = sys.modules.pop("regression_red", None)
        try:
            process_group.clean_start(lock_file, repository, base, "Complete", True)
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

            monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(repository))
            process_group.clean_start(lock_file, repository, base, "Complete", False)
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
        finally:
            if saved_mod is not None:
                sys.modules["regression_red"] = saved_mod
    finally:
        lock_file.close()


def test_ci_rest_resolves_ownership_from_full_gates_config(repository: Path) -> None:
    gates_cfg = {
        "packages": [
            {
                "name": "root",
                "path": ".",
                "language": "python",
                "sources": ["src"],
                "checks": [
                    {
                        "name": "tests",
                        "role": "tests",
                        "command": [sys.executable, "-m", "pytest"],
                    }
                ],
            },
            {
                "name": "sub",
                "path": "sub",
                "language": "python",
                "sources": ["src"],
                "checks": [
                    {
                        "name": "tests",
                        "role": "tests",
                        "shards": 2,
                        "command": [sys.executable, "-m", "pytest"],
                    }
                ],
            },
        ],
        "shared": [],
    }
    write(repository, "hard-eng.gates.json", json.dumps(gates_cfg))
    write(repository, "sub/src/m.py", "V = 0\n")
    sub_base = commit(repository, "sharded child config")
    row = "- [ ] Regression: V=0; `sub/src/m.py` → `sub/tests/test_m.py::test_v`"
    write(repository, PLAN, _fix_plan(row))
    commit(repository, "child plan")
    write(
        repository,
        "sub/tests/test_m.py",
        "from sub.src.m import V\ndef test_v() -> None:\n    assert V == 0\n",
    )
    sub_pre = commit(repository, "child weak test")
    write(repository, "sub/src/m.py", "V = 1\n")
    commit(repository, "child fix")
    assert (
        regression_red.regression_red_problems(
            repository,
            sub_base,
            [_python_group(".")],
            shard="rest",
            ran={"./tests": False},
        )
        == []
    )
    assert regression_red.regression_red_problems(
        repository,
        sub_base,
        [_python_group("sub", part="1")],
        shard="1",
        ran={"sub/tests@shard": False},
    ) == [
        f"`sub/tests/test_m.py::test_v` passes on the code before the fix at `{sub_pre[:12]}`; it does not reproduce the bug."
    ]


def test_python_and_bun_setup_flags_and_literal_titles(tmp_path: Path) -> None:
    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "py/config").mkdir(parents=True)
        (folder / "web/tests").mkdir(parents=True)
        (folder / "web/test-support").mkdir(parents=True)
    (root / "py/.venv/bin").mkdir(parents=True)
    (root / "py/.venv/bin/python").write_text("#!/bin/sh\n")
    (root / "web/test-support/setup.ts").write_text("export const x = 2;\n")
    (work / "web/tests/a.test.ts").write_text('it("calls > saves a note", () => {});\n')

    py_group = cast(Group, {"path": "py", "language": "python", "checks": []})
    sh_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": ["sh", "-c", "pytest -c config/pytest.ini --cov=src tests/"],
        },
    )
    sh_built = regression_red.single_test_command(
        root, work, py_group, sh_gate, "py/tests/test_a.py", "test_x", "test_x"
    )
    assert sh_built is not None
    assert "-c" in sh_built[0] and "config/pytest.ini" in sh_built[0]
    assert "--cov=src" not in sh_built[0] and "tests/" not in sh_built[0]

    uv_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["uv", "run", "pytest"]}
    )
    uv_built = regression_red.single_test_command(
        root, work, py_group, uv_gate, "py/tests/test_a.py", "test_x", "test_x"
    )
    assert uv_built is not None and "--no-sync" in uv_built[0]

    js_group = cast(Group, {"path": "web", "language": "javascript", "checks": []})
    env_gate = cast(
        Gate,
        {
            "name": "tests",
            "role": "tests",
            "command": [
                "bun",
                "--env-file=tests/local.env",
                "test",
                "--preload",
                "./test-support/setup.ts",
                "--coverage",
            ],
        },
    )
    js_built = regression_red.single_test_command(
        root,
        work,
        js_group,
        env_gate,
        "web/tests/a.test.ts",
        "calls > saves a note",
        "calls > saves a note",
    )
    assert js_built is not None
    assert "--env-file=tests/local.env" in js_built[0]
    assert "--preload" in js_built[0] and "./test-support/setup.ts" in js_built[0]
    assert js_built[0][-1] == r"^calls\ >\ saves\ a\ note$"
    assert "web/test-support/setup.ts" in regression_red._setup_overlay_paths(
        root, js_group, env_gate
    )


def test_dart_config_isolation_and_dart_xcode_structured_verdicts(
    tmp_path: Path,
) -> None:
    root, work = tmp_path / "root", tmp_path / "work"
    for folder in (root, work):
        (folder / "app/test").mkdir(parents=True)
        (folder / "ios/RunnerTests").mkdir(parents=True)
    (root / "ios/Package.swift").write_text("// swift-tools-version: 6.0\n")
    (work / "ios/RunnerTests/CartTests.swift").write_text(
        "final class CartTaxTests: XCTestCase {\n    func testTax() {}\n}\n"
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

    dart_gate = cast(
        Gate, {"name": "tests", "role": "tests", "command": ["dart", "test"]}
    )
    dart_built = regression_red.single_test_command(
        root, work, dart_group, dart_gate, "app/test/a_test.dart", "tax", "tax"
    )
    assert dart_built is not None and "--reporter=json" in dart_built[0]

    dart_target = regression_red.Target(
        "app/test/a_test.dart",
        "tax",
        "tax",
        frozenset(),
        "deadbeef1234",
        dart_group,
        dart_gate,
    )
    compile_err = (
        '{"type":"testStart","test":{"id":1,"name":"loading test/a_test.dart"}}\n'
        '{"type":"testDone","testID":1,"result":"error","hidden":false,"skipped":false}\n'
    )
    real_fail = (
        '{"type":"testStart","test":{"id":2,"name":"tax"}}\n'
        '{"type":"testDone","testID":2,"result":"failure","hidden":false,"skipped":false}\n'
    )
    real_pass = (
        '{"type":"testStart","test":{"id":2,"name":"tax"}}\n'
        '{"type":"testDone","testID":2,"result":"success","hidden":false,"skipped":false}\n'
    )
    assert "did not run and fail" in (
        regression_red._judge_outcome("dart", 1, compile_err, dart_target) or ""
    )
    assert regression_red._judge_outcome("dart", 1, real_fail, dart_target) is None
    assert "passes on the code before the fix" in (
        regression_red._judge_outcome("dart", 0, real_pass, dart_target) or ""
    )

    ios_group = cast(Group, {"path": "ios", "language": "swift", "checks": []})
    ios_gate = cast(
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
    ios_built = regression_red.single_test_command(
        root,
        work,
        ios_group,
        ios_gate,
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
    )
    assert ios_built is not None and ios_built[0][0] == "xcodebuild"
    assert "-resultBundlePath" in ios_built[0]
    ios_target = regression_red.Target(
        "ios/RunnerTests/CartTests.swift",
        "testTax",
        "testTax",
        frozenset(),
        "deadbeef1234",
        ios_group,
        ios_gate,
    )
    assert "did not run and fail" in (
        regression_red._judge_outcome("swift", 65, "** TEST FAILED **\n", ios_target)
        or ""
    )
    assert (
        regression_red._judge_xcode_summary(
            '{"result":"Failed","passedTests":0,"failedTests":1}', ios_target
        )
        is None
    )
    assert "passes on the code before the fix" in (
        regression_red._judge_xcode_summary(
            '{"result":"Passed","passedTests":1,"failedTests":0}', ios_target
        )
        or ""
    )
    assert "did not run and fail" in (
        regression_red._judge_xcode_summary(
            '{"result":"Failed","passedTests":0,"failedTests":0}', ios_target
        )
        or ""
    )
