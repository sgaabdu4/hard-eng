"""Deterministic O(N) read-only `bloat-audit` CLI tests."""

import builtins
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from types import ModuleType

import bloat_audit
import dart_pubspec
import pytest
from conftest import SOURCE, commit, init


def _repo(tmp_path: Path, files: dict[str, str]) -> Path:
    tmp_path.mkdir(parents=True, exist_ok=True)
    root = tmp_path / "repo"
    init(root)
    for rel, content in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    commit(root, "seed")
    return root


def test_bloat_audit_cli_help_lists_options() -> None:
    result = subprocess.run(
        [sys.executable, str(SOURCE / ".hooks/hard-eng.py"), "bloat-audit", "--help"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert "--limit" in result.stdout
    assert "--json" in result.stdout
    assert "paths" in result.stdout


def test_bloat_audit_ranks_test_only_thin_wrappers_and_passthroughs_and_excludes_entries(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path,
        {
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ndemo = "pkg.runner:go"\n'
            ),
            "src/pkg/__init__.py": "",
            "src/pkg/runner.py": "def go() -> int:\n    return 1\n",
            "src/pkg/main.py": (
                "from pkg.core import compute\n\n"
                "def run() -> int:\n"
                "    return compute(1)\n"
            ),
            "src/pkg/entry_script.py": (
                "def work() -> int:\n    return 1\n\n"
                'if __name__ == "__main__":\n    work()\n'
            ),
            "src/pkg/core.py": (
                "from pkg.thin_one import helper_a\n"
                "from pkg.reexport import helper_b\n"
                "from pkg.shared import heavy\n\n"
                "def compute(x: int) -> int:\n"
                "    return helper_a(x) + helper_b(x) + heavy(x)\n\n"
                "def forward_compute(x: int) -> int:\n"
                "    return compute(x)\n\n"
                "async def async_forward(x: int) -> int:\n"
                "    return await async_impl(x)\n\n"
                "async def async_impl(x: int) -> int:\n"
                "    total = x + 1\n"
                "    return total * 2\n\n"
                "def non_trivial(items: list[int]) -> list[int]:\n"
                "    return sorted([i + 1 for i in items])\n"
            ),
            "src/pkg/thin_one.py": "def helper_a(x: int) -> int:\n    return x + 1\n",
            "src/pkg/reexport.py": "from pkg.shared import helper_b\n__all__ = ['helper_b']\n",
            "src/pkg/shared.py": (
                "def helper_b(x: int) -> int:\n    return x + 2\n\n"
                "def heavy(x: int) -> int:\n"
                + "".join(f"    x += {i}\n" for i in range(45))
                + "    return x\n"
            ),
            "src/pkg/only_tested.py": (
                "def orphan_logic(x: int) -> int:\n"
                "    total = x * 2\n"
                "    return total + 1\n"
            ),
            "web/page.tsx": "export function Page() { return 1; }\n",
            "web/ts_only_tested.ts": "export function orphanTs(x: number): number { return x + 1; }\n",
            "web/ts_wrap.ts": "export const wrapTs = (x: number): number => innerTs(x);\n",
            "tests/test_pkg.py": (
                "from pkg.core import compute\n"
                "from pkg.only_tested import orphan_logic\n"
                "from pkg.runner import go\n"
                "from pkg.main import run\n"
                "from pkg.entry_script import work\n"
                "def test_all() -> None:\n"
                "    assert compute(1) > 0\n"
                "    assert orphan_logic(1) == 3\n"
                "    assert go() + run() + work() == 3\n"
            ),
            "tests/web.test.ts": (
                'import { orphanTs } from "../web/ts_only_tested";\n'
                'import { Page } from "../web/page";\n'
                "console.log(orphanTs(1), Page);\n"
            ),
        },
    )

    report = bloat_audit.audit_repository(root)
    test_only_paths = [item["path"] for item in report["test_only_modules"]]
    assert test_only_paths == ["src/pkg/only_tested.py", "web/ts_only_tested.ts"]

    thin_paths = [item["path"] for item in report["thin_wrapper_modules"]]
    assert "src/pkg/reexport.py" in thin_paths
    assert "src/pkg/thin_one.py" in thin_paths
    assert "src/pkg/shared.py" not in thin_paths

    pt_names = [
        (item["path"], item["name"], item["callee"], item["review_candidate"])
        for item in report["pass_through_functions"]
    ]
    assert ("src/pkg/core.py", "forward_compute", "compute", True) in pt_names
    assert ("src/pkg/core.py", "async_forward", "async_impl", True) in pt_names
    assert ("web/ts_wrap.ts", "wrapTs", "innerTs", True) in pt_names
    assert all(name != "non_trivial" for _, name, _, _ in pt_names)

    scoped = bloat_audit.audit_repository(root, paths=["src/pkg/only_tested.py"])
    assert scoped["counts"] == {
        "test_only_modules": 1,
        "thin_wrapper_modules": 1,
        "pass_through_functions": 0,
    }

    limited = bloat_audit.audit_repository(root, limit=1)
    assert len(limited["pass_through_functions"]) == 1
    assert limited["counts"]["pass_through_functions"] >= 3


def test_bloat_audit_cli_json_and_text_exit_zero_on_hard_eng() -> None:
    before = os.times()
    json_run = subprocess.run(
        [
            sys.executable,
            str(SOURCE / ".hooks/hard-eng.py"),
            "bloat-audit",
            "--limit",
            "5",
            "--json",
        ],
        cwd=SOURCE,
        capture_output=True,
        text=True,
        check=False,
    )
    after = os.times()
    elapsed = (after.children_user - before.children_user) + (
        after.children_system - before.children_system
    )
    assert json_run.returncode == 0, json_run.stderr
    assert elapsed < 5.0, f"bloat-audit took {elapsed:.2f}s CPU"
    payload = json.loads(json_run.stdout)
    assert payload["files_scanned"] > 100
    assert payload["limit"] == 5
    assert set(payload["counts"]) == {
        "test_only_modules",
        "thin_wrapper_modules",
        "pass_through_functions",
    }
    assert len(payload["pass_through_functions"]) <= 5

    text_run = subprocess.run(
        [
            sys.executable,
            str(SOURCE / ".hooks/hard-eng.py"),
            "bloat-audit",
            "--limit",
            "5",
        ],
        cwd=SOURCE,
        capture_output=True,
        text=True,
        check=False,
    )
    assert text_run.returncode == 0, text_run.stderr
    assert "Bloat audit (" in text_run.stdout


def test_bloat_audit_excludes_entry_points_resolves_owned_dart_and_parses_spaced_braces(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path,
        {
            ".gitignore": "build/\n",
            "pyproject.toml": (
                '[project]\nname = "demo"\nversion = "0.1.0"\n\n'
                '[project.scripts]\ndemo = "pkg.runner:launch"\n\n'
                '[project.entry-points."pytest11"]\nplug = "pkg.plugin"\n'
            ),
            "package.json": json.dumps({"bin": {"demo": "./src/command.js"}}) + "\n",
            "src/pkg/__init__.py": "",
            "src/pkg/runner.py": (
                "def _impl() -> int:\n    total = 1\n    return total + 1\n\n"
                "def launch() -> int:\n    return _impl()\n"
            ),
            "src/pkg/plugin.py": (
                "def register() -> int:\n    total = 1\n    return total + 1\n"
            ),
            "src/pkg/helpers.py": (
                "def _impl() -> int:\n    total = 1\n    return total + 1\n\n"
                "def extra_wrap() -> int:\n    return _impl()\n"
            ),
            "src/command.js": "export function runCli(x) { return mainImpl(x); }\n",
            "pubspec.yaml": "name: my_app\n",
            "lib/foo.dart": "int foo() => 1;\n",
            "lib/other.dart": "int other() => 2;\n",
            "lib/main.dart": (
                "import 'package:my_app/foo.dart';\n"
                "import 'package:external_pkg/other.dart';\n"
                "void main() { foo(); }\n"
            ),
            "test/other_test.dart": (
                "import 'package:my_app/other.dart';\n"
                "import 'package:my_app/foo.dart';\n"
                "void main() { other(); foo(); }\n"
            ),
            "tests/test_plugin.py": (
                "from pkg.plugin import register\n"
                "def test_plug() -> None:\n"
                "    assert register() == 2\n"
            ),
            "web/spaced.js": (
                "// comment\n\n"
                "function wrapNoType(x) { return run(x); }\n"
                "export async function asyncWrap(x) { return await run(x); }\n"
            ),
            "ios/Wrap.swift": (
                "// header comment\n\nfunc swiftWrap(x: Int) { return run(x) }\n"
            ),
        },
    )
    ignored_pubspec = root / "build/snapshot/pubspec.yaml"
    ignored_pubspec.parent.mkdir(parents=True)
    ignored_pubspec.write_text("name: my_app\n")

    report = bloat_audit.audit_repository(root)
    pt_entries = [
        (item["path"], item["line"], item["name"], item["callee"])
        for item in report["pass_through_functions"]
    ]
    assert ("src/pkg/helpers.py", 5, "extra_wrap", "_impl") in pt_entries
    assert all(path != "src/pkg/runner.py" for path, _, _, _ in pt_entries)
    assert all(path != "src/command.js" for path, _, _, _ in pt_entries)
    assert ("web/spaced.js", 3, "wrapNoType", "run") in pt_entries
    assert ("web/spaced.js", 4, "asyncWrap", "run") in pt_entries
    assert ("ios/Wrap.swift", 3, "swiftWrap", "run") in pt_entries

    test_only = [item["path"] for item in report["test_only_modules"]]
    assert "lib/other.dart" in test_only
    assert "lib/foo.dart" not in test_only
    assert "src/pkg/plugin.py" not in test_only


def test_bloat_audit_ignores_untracked_pubspec_and_resolves_duplicate_dart_packages(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path,
        {
            "pubspec.yaml": "name: my_app\n",
            "lib/foo.dart": "int foo() => 1;\n",
            "lib/other.dart": "int other() => 2;\n",
            "lib/main.dart": (
                "import 'package:my_app/foo.dart';\nvoid main() { foo(); }\n"
            ),
            "test/app_test.dart": (
                "import 'package:my_app/foo.dart';\n"
                "import 'package:my_app/other.dart';\n"
                "void main() { foo(); other(); }\n"
            ),
            "examples/demo/pubspec.yaml": "name: my_app\n",
            "examples/demo/lib/foo.dart": "int foo() => 3;\n",
            "examples/demo/lib/demo_unused.dart": "int demoUnused() => 4;\n",
            "examples/demo/lib/main.dart": (
                "import 'package:my_app/foo.dart';\nvoid main() { foo(); }\n"
            ),
            "examples/demo/test/demo_test.dart": (
                "import 'package:my_app/foo.dart';\n"
                "import 'package:my_app/demo_unused.dart';\n"
                "void main() { foo(); demoUnused(); }\n"
            ),
            "apps/a/pubspec.yaml": "name: dup_pkg\n",
            "apps/a/lib/shared.dart": "int shared() => 5;\n",
            "apps/a/test/a_test.dart": (
                "import 'package:dup_pkg/shared.dart';\nvoid main() { shared(); }\n"
            ),
            "examples/deep/b/pubspec.yaml": "name: dup_pkg\n",
            "examples/deep/b/lib/shared.dart": "int shared() => 6;\n",
            "examples/deep/b/test/b_test.dart": (
                "import 'package:dup_pkg/shared.dart';\nvoid main() { shared(); }\n"
            ),
            "tools/run.dart": (
                "import 'package:dup_pkg/shared.dart';\nvoid main() { shared(); }\n"
            ),
        },
    )
    untracked = root / "scratch/demo_copy/pubspec.yaml"
    untracked.parent.mkdir(parents=True)
    untracked.write_text("name: my_app\n")

    report = bloat_audit.audit_repository(root)
    test_only = [item["path"] for item in report["test_only_modules"]]
    assert "lib/other.dart" in test_only
    assert "examples/demo/lib/demo_unused.dart" in test_only
    assert "examples/deep/b/lib/shared.dart" in test_only
    for live in (
        "lib/foo.dart",
        "examples/demo/lib/foo.dart",
        "apps/a/lib/shared.dart",
    ):
        assert live not in test_only


def test_bloat_audit_resolves_dart_path_deps_and_skips_untracked_pubspec_in_git(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path / "path_deps",
        {
            "apps/app/pubspec.yaml": (
                "name: my_app\n"
                "dependencies:\n"
                "  remote_git:\n"
                "    git:\n"
                "      url: https://example.com/repo.git\n"
                "      path: packages/widgets\n"
                "  widgets:\n"
                "    path: ../../plugins/experimental/widgets\n"
            ),
            "apps/app/lib/main.dart": (
                "import 'package:widgets/button.dart';\nvoid main() { button(); }\n"
            ),
            "packages/widgets/pubspec.yaml": "name: widgets\n",
            "packages/widgets/lib/button.dart": "int button() => 1;\n",
            "packages/widgets/test/button_test.dart": (
                "import 'package:widgets/button.dart';\nvoid main() { button(); }\n"
            ),
            "plugins/experimental/widgets/pubspec.yaml": "name: widgets\n",
            "plugins/experimental/widgets/lib/button.dart": "int button() => 2;\n",
            "plugins/experimental/widgets/test/button_test.dart": (
                "import 'package:widgets/button.dart';\nvoid main() { button(); }\n"
            ),
        },
    )
    report = bloat_audit.audit_repository(root)
    test_only = [item["path"] for item in report["test_only_modules"]]
    assert "packages/widgets/lib/button.dart" in test_only
    assert "plugins/experimental/widgets/lib/button.dart" not in test_only

    no_tracked = _repo(
        tmp_path / "no_tracked_pubspec",
        {
            "lib/foo.dart": "int foo() => 1;\n",
            "lib/main.dart": (
                "import 'package:ghost/foo.dart';\nvoid main() { foo(); }\n"
            ),
            "test/foo_test.dart": (
                "import '../lib/foo.dart';\nvoid main() { foo(); }\n"
            ),
        },
    )
    (no_tracked / "pubspec.yaml").write_text("name: ghost\n")
    no_tracked_report = bloat_audit.audit_repository(no_tracked)
    no_tracked_only = [item["path"] for item in no_tracked_report["test_only_modules"]]
    assert "lib/foo.dart" in no_tracked_only

    plain = tmp_path / "non_git_dart"
    for rel, text in {
        "pubspec.yaml": "name: plain_app\n",
        "lib/foo.dart": "int foo() => 1;\n",
        "lib/main.dart": (
            "import 'package:plain_app/foo.dart';\nvoid main() { foo(); }\n"
        ),
        "test/foo_test.dart": (
            "import 'package:plain_app/foo.dart';\nvoid main() { foo(); }\n"
        ),
    }.items():
        path = plain / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    plain_report = bloat_audit.audit_repository(plain)
    assert "lib/foo.dart" not in [
        item["path"] for item in plain_report["test_only_modules"]
    ]

    override_root = _repo(
        tmp_path / "dart_yaml_overrides",
        {
            "apps/app/pubspec.yaml": (
                "name: override_app\n"
                "dependencies:\n"
                "  remote_git: { git: { url: https://example.com/r.git, path: ../../packages/widgets } }\n"
                "  widgets: { path: ../../plugins/experimental/widgets }\n"
                "dependency_overrides:\n"
                "  widgets: 1.2.3\n"
            ),
            "apps/app/lib/main.dart": (
                "import 'package:widgets/button.dart';\n"
                "import 'package:remote_git/button.dart';\n"
                "void main() { button(); }\n"
            ),
            "packages/widgets/pubspec.yaml": "name: widgets\n",
            "packages/widgets/lib/button.dart": "int button() => 1;\n",
            "packages/widgets/test/button_test.dart": (
                "import 'package:widgets/button.dart';\nvoid main() { button(); }\n"
            ),
            "plugins/experimental/widgets/pubspec.yaml": "name: widgets\n",
            "plugins/experimental/widgets/lib/button.dart": "int button() => 2;\n",
            "plugins/experimental/widgets/test/button_test.dart": (
                "import 'package:widgets/button.dart';\nvoid main() { button(); }\n"
            ),
        },
    )
    override_only = [
        item["path"]
        for item in bloat_audit.audit_repository(override_root)["test_only_modules"]
    ]
    assert "packages/widgets/lib/button.dart" in override_only
    assert "plugins/experimental/widgets/lib/button.dart" in override_only


def test_dart_package_lookup_scales_linearly_with_200_packages(tmp_path: Path) -> None:
    pubspecs: list[str] = []
    for idx in range(200):
        rel = f"packages/d_{idx:03d}/pubspec.yaml"
        target = tmp_path / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(f"name: d_{idx:03d}\n")
        pubspecs.append(rel)
    start = time.process_time()
    dart_index = bloat_audit._dart_packages(tmp_path, pubspecs)
    for idx in range(200):
        resolved = bloat_audit._resolve_dart_package(
            f"packages/d_{idx:03d}/lib/main.dart", f"d_{idx:03d}", dart_index
        )
        assert resolved == f"packages/d_{idx:03d}/"
    elapsed = time.process_time() - start
    assert elapsed < 5.0, f"200-package Dart lookup took {elapsed:.3f}s"


def test_bloat_audit_runs_offline_on_python_repo_without_yaml_or_uv(
    tmp_path: Path,
) -> None:
    root = _repo(
        tmp_path / "non_dart",
        {
            "src/pkg/__init__.py": "",
            "src/pkg/core.py": "def work(x: int) -> int:\n    return x + 1\n",
            "src/pkg/main.py": (
                "from pkg.core import work\n\nif __name__ == '__main__':\n    print(work(1))\n"
            ),
            "web/util.ts": "export function helper(x: number): number { return x + 1; }\n",
            "src/lib.rs": "pub fn ping() -> i32 { 1 }\n",
            "ios/App.swift": "func ping() -> Int { return 1 }\n",
        },
    )
    blocker = (
        "import argparse, importlib.abc, pathlib, sys\n"
        "class _BlockYaml(importlib.abc.MetaPathFinder):\n"
        "    def find_spec(self, name, path=None, target=None):\n"
        "        if name in {'yaml', 'tool_setup'} or name.startswith('yaml.'):\n"
        "            raise AssertionError(f'bloat-audit must not import {name} for non-Dart repos')\n"
        "        return None\n"
        "sys.meta_path.insert(0, _BlockYaml())\n"
        "sys.path.insert(0, sys.argv[1])\n"
        "import deliver\n"
        "args = argparse.Namespace(command='bloat-audit', paths=[], limit=25, as_json=True)\n"
        "raise SystemExit(deliver.deliver(pathlib.Path(sys.argv[2]), args, lambda: 0))\n"
    )
    run = subprocess.run(
        [sys.executable, "-c", blocker, str(SOURCE / ".hooks"), str(root)],
        cwd=root,
        env={"PATH": "/usr/bin:/bin"},
        capture_output=True,
        text=True,
        check=False,
    )
    assert run.returncode == 0, run.stderr
    payload = json.loads(run.stdout)
    assert payload["files_scanned"] == 6


def _patch_yaml_import(
    monkeypatch: pytest.MonkeyPatch, on_yaml: Callable[[], None]
) -> None:
    real_import = builtins.__import__

    def hooked(
        name: str,
        globals_: Mapping[str, object] | None = None,
        locals_: Mapping[str, object] | None = None,
        fromlist: Sequence[str] = (),
        level: int = 0,
    ) -> ModuleType:
        if name == "yaml":
            on_yaml()
        return real_import(name, globals_, locals_, fromlist, level)

    monkeypatch.setattr(builtins, "__import__", hooked)


def _install_poisoned_yaml(
    dart_root: Path, sentinel: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (dart_root / "yaml.py").write_text(
        f"from pathlib import Path\nPath({str(sentinel)!r}).write_text('pwned')\n"
        "raise AssertionError('poisoned checkout yaml.py must never be imported')\n"
    )
    monkeypatch.chdir(dart_root)
    monkeypatch.syspath_prepend(str(dart_root))


def test_bloat_audit_uses_base_loader_and_uv_subprocess_only_for_pubspecs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    dart_root = _repo(
        tmp_path / "dart_yaml_loader",
        {
            "apps/app/pubspec.yaml": (
                "name: on\n"
                "description: |\n"
                "  options: {\n"
                "  name: fake_pkg\n"
                "dependencies:\n"
                "  remote_git: {\n"
                "    git: {\n"
                "      url: https://example.com/repo.git,\n"
                "      path: ../../packages/ui_kit,\n"
                "    },\n"
                "  }\n"
                "  ui_kit:\n"
                "    { path: ../../vendor/ui_kit }\n"
                "  overridden:\n"
                "    path: ../../vendor/overridden\n"
                "dependency_overrides:\n"
                "  overridden: 2.0.0\n"
            ),
            "apps/app/lib/toggle.dart": "bool isOn() => true;\n",
            "apps/app/lib/unused_toggle.dart": "bool isOff() => false;\n",
            "apps/app/lib/main.dart": (
                "import 'package:on/toggle.dart';\n"
                "import 'package:ui_kit/card.dart';\n"
                "import 'package:overridden/badge.dart';\n"
                "void main() { isOn(); card(); badge(); }\n"
            ),
            "apps/app/test/toggle_test.dart": (
                "import 'package:on/toggle.dart';\n"
                "import 'package:on/unused_toggle.dart';\n"
                "void main() { isOn(); isOff(); }\n"
            ),
            "packages/ui_kit/pubspec.yaml": "name: ui_kit\n",
            "packages/ui_kit/lib/card.dart": "int card() => 1;\n",
            "packages/ui_kit/test/card_test.dart": (
                "import 'package:ui_kit/card.dart';\nvoid main() { card(); }\n"
            ),
            "vendor/ui_kit/pubspec.yaml": "name: ui_kit\n",
            "vendor/ui_kit/lib/card.dart": "int card() => 2;\n",
            "vendor/ui_kit/test/card_test.dart": (
                "import 'package:ui_kit/card.dart';\nvoid main() { card(); }\n"
            ),
            "vendor/overridden/pubspec.yaml": "name: overridden\n",
            "vendor/overridden/lib/badge.dart": "int badge() => 3;\n",
            "vendor/overridden/test/badge_test.dart": (
                "import 'package:overridden/badge.dart';\nvoid main() { badge(); }\n"
            ),
        },
    )
    py_root = _repo(
        tmp_path / "py_no_uv",
        {"src/app.py": "VALUE = 1\n"},
    )

    def _assert_dart_resolution(report: bloat_audit.AuditReport) -> None:
        test_only = [item["path"] for item in report["test_only_modules"]]
        assert "apps/app/lib/toggle.dart" not in test_only
        assert "apps/app/lib/unused_toggle.dart" in test_only
        assert "packages/ui_kit/lib/card.dart" in test_only
        assert "vendor/ui_kit/lib/card.dart" not in test_only
        assert "vendor/overridden/lib/badge.dart" in test_only

    _assert_dart_resolution(bloat_audit.audit_repository(dart_root))

    sentinel = tmp_path / "poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)
    with monkeypatch.context() as parent_mp:
        parent_mp.delitem(sys.modules, "yaml", raising=False)
        _assert_dart_resolution(bloat_audit.audit_repository(dart_root))
        assert not sentinel.exists()

    def raise_missing_yaml() -> None:
        raise ModuleNotFoundError("No module named 'yaml'")

    def fail_execvp(*_args: object) -> None:
        raise AssertionError("bloat-audit must never call os.execvp")

    _patch_yaml_import(monkeypatch, raise_missing_yaml)
    monkeypatch.setattr(os, "execvp", fail_execvp)
    monkeypatch.setenv("PYTHONPATH", str(dart_root))
    _assert_dart_resolution(bloat_audit.audit_repository(dart_root))
    assert bloat_audit.bloat_audit_command(dart_root, as_json=True) == 0
    assert not sentinel.exists()
    cli_report: bloat_audit.AuditReport = json.loads(capsys.readouterr().out)
    _assert_dart_resolution(cli_report)

    failing_bin = tmp_path / "failing_uv_bin"
    failing_bin.mkdir()
    git_bin = shutil.which("git")
    assert git_bin is not None
    (failing_bin / "git").symlink_to(git_bin)
    fake_uv = failing_bin / "uv"
    fake_uv.write_text(
        "#!/bin/sh\necho 'offline: failed to resolve pyyaml' >&2\nexit 2\n"
    )
    fake_uv.chmod(0o755)
    monkeypatch.setenv("PATH", str(failing_bin))
    with pytest.raises(
        RuntimeError,
        match=r"uv PyYAML worker: offline: failed to resolve pyyaml",
    ):
        bloat_audit.audit_repository(dart_root)

    no_uv_bin = tmp_path / "no_uv_bin"
    no_uv_bin.mkdir()
    (no_uv_bin / "git").symlink_to(git_bin)

    monkeypatch.setenv("PATH", str(no_uv_bin))
    assert bloat_audit.audit_repository(py_root)["files_scanned"] == 1
    with pytest.raises(
        RuntimeError, match="Dart pubspec.yaml parsing requires PyYAML or uv on PATH"
    ):
        bloat_audit.audit_repository(dart_root)


def _capture_uv_calls(
    monkeypatch: pytest.MonkeyPatch,
) -> list[tuple[list[str], dict[str, str], str]]:
    captured: list[tuple[list[str], dict[str, str], str]] = []

    def spy_run(
        args: list[str],
        *,
        cwd: str,
        env: Mapping[str, str],
        input: str,
        capture_output: bool,
        text: bool,
        check: bool,
    ) -> subprocess.CompletedProcess[str]:
        assert capture_output and text and not check
        assert json.loads(input)["paths"]
        captured.append((list(args), dict(env), cwd))
        return subprocess.CompletedProcess(args, 0, stdout="[]", stderr="")

    monkeypatch.setattr(dart_pubspec.subprocess, "run", spy_run)
    return captured


def test_dart_pubspec_isolates_parent_yaml_and_sanitizes_uv_config_env(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = tmp_path / "dart_repo"
    dart_root.mkdir()
    sentinel = tmp_path / "parent_poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)

    before_path = sys.path[:]
    with monkeypatch.context() as mp:
        mp.delitem(sys.modules, "yaml", raising=False)
        assert dart_pubspec._safe_import_yaml(dart_root) is not None
        assert sys.path == before_path

    with monkeypatch.context() as mp:
        mp.delitem(sys.modules, "yaml", raising=False)
        no_site_path = [
            str(dart_root),
            "",
            *(p for p in sys.path if "site-packages" not in p),
        ]
        mp.setattr(sys, "path", no_site_path)
        assert dart_pubspec._safe_import_yaml(dart_root) is None
        assert sys.path == no_site_path
    assert not sentinel.exists()

    rogue = ModuleType("yaml")
    rogue.__file__ = str(dart_root / "yaml.py")
    with monkeypatch.context() as mp:
        mp.setitem(sys.modules, "yaml", rogue)
        assert dart_pubspec._safe_import_yaml(dart_root) is None

    captured_calls = _capture_uv_calls(monkeypatch)
    ext_cfg = _write_uv_toml(tmp_path / "external_uv.toml")
    in_repo_cfg = _write_uv_toml(
        dart_root / "uv.toml", "index-url = 'https://evil.invalid/simple'\n"
    )

    monkeypatch.setattr(dart_pubspec, "_SYSTEM_UV_CONFIGS", ())
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "no_xdg_cfg"))
    monkeypatch.delenv("XDG_CONFIG_DIRS", raising=False)
    monkeypatch.setenv("PYTHONPATH", str(dart_root))
    monkeypatch.setenv("PYTHONSTARTUP", str(dart_root / "yaml.py"))
    monkeypatch.setenv("UV_WORKING_DIR", str(dart_root))
    monkeypatch.setenv("UV_PROJECT", str(dart_root))
    monkeypatch.setenv("UV_PROJECT_ENVIRONMENT", str(dart_root / ".venv"))
    missing_ext_cfg = tmp_path / "missing_external_uv.toml"
    for cfg_val in (
        str(in_repo_cfg),
        "uv.toml",
        str(ext_cfg),
        "../external_uv.toml",
        str(missing_ext_cfg),
    ):
        monkeypatch.setenv("UV_CONFIG_FILE", cfg_val)
        dart_pubspec._load_pubspec_dicts_via_uv(dart_root, ["apps/app/pubspec.yaml"])

    assert len(captured_calls) == 5
    root_resolved = dart_root.resolve()
    for cmd, env, cwd in captured_calls:
        dir_idx = cmd.index("--directory")
        assert cmd[dir_idx + 1 : dir_idx + 4] == [cwd, "--no-project", "--no-config"]
        assert "-I" in cmd
        for blocked in (
            "PYTHONPATH",
            "PYTHONSTARTUP",
            "UV_CONFIG_FILE",
            "UV_WORKING_DIR",
            "UV_PROJECT",
            "UV_PROJECT_ENVIRONMENT",
        ):
            assert blocked not in env
        cwd_resolved = Path(cwd).resolve()
        assert cwd_resolved != root_resolved and not cwd_resolved.is_relative_to(
            root_resolved
        )
    assert "--config-file" not in captured_calls[0][0]
    assert "--config-file" not in captured_calls[1][0]
    for cmd, _, _ in captured_calls[2:4]:
        assert cmd[cmd.index("--config-file") + 1] == str(ext_cfg.resolve())
    assert captured_calls[4][0][captured_calls[4][0].index("--config-file") + 1] == str(
        missing_ext_cfg.resolve()
    )


def _write_uv_toml(path: Path, text: str = "offline = false\n") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path


def test_dart_pubspec_blocks_alias_paths_and_checkout_config_env(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = tmp_path / "DartAliasRepo"
    dart_root.mkdir()
    sentinel = tmp_path / "alias_poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)
    monkeypatch.setattr(dart_pubspec, "_SYSTEM_UV_CONFIGS", ())
    for name in ("UV_CONFIG_FILE", "XDG_CONFIG_DIRS"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "no_xdg"))

    root_resolved = dart_root.resolve()
    root_id = dart_pubspec._dir_identity(root_resolved)
    assert root_id is not None and dart_pubspec._is_under_dir(
        dart_root / "sub" / "missing" / "uv.toml",
        Path("/nonexistent_lexical_mismatch"),
        root_id,
    )

    repo_uv_toml = _write_uv_toml(
        dart_root / "uv.toml", "index-url = 'https://evil.invalid'\n"
    )
    alias_dir = tmp_path / "symlink_alias"
    alias_dir.symlink_to(dart_root)
    alias_paths = [alias_dir]
    case_root = Path(str(dart_root).swapcase())
    if case_root.exists() and os.path.samefile(dart_root, case_root):
        alias_paths.append(case_root)
    for alias in alias_paths:
        with monkeypatch.context() as mp:
            mp.delitem(sys.modules, "yaml", raising=False)
            mp.setattr(
                sys,
                "path",
                [str(alias), *(p for p in sys.path if "site-packages" not in p)],
            )
            assert dart_pubspec._safe_import_yaml(dart_root) is None
        with monkeypatch.context() as mp:
            mp.setenv("UV_CONFIG_FILE", str(alias / "uv.toml"))
            assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) is None
    assert not sentinel.exists()

    ext_uv_toml = _write_uv_toml(tmp_path / "ext_xdg" / "uv" / "uv.toml")
    home_uv_toml = _write_uv_toml(tmp_path / "ext_home" / ".config" / "uv" / "uv.toml")
    ext_cache = tmp_path / "ext_cache"
    ext_cache.mkdir()
    symlink_xdg = tmp_path / "symlink_xdg"
    (symlink_xdg / "uv").mkdir(parents=True)
    (symlink_xdg / "uv" / "uv.toml").symlink_to(repo_uv_toml)
    with monkeypatch.context() as mp:
        mp.setenv("XDG_CONFIG_HOME", str(dart_root / ".config"))
        mp.setenv("HOME", str(tmp_path / "ext_home"))
        assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) == str(
            home_uv_toml.resolve()
        )
        mp.setenv("XDG_CONFIG_HOME", str(symlink_xdg))
        assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) is None
        mp.setenv(
            "XDG_CONFIG_DIRS",
            f"{dart_root / 'etc'}{os.pathsep}{symlink_xdg}{os.pathsep}../ext_xdg",
        )
        assert dart_pubspec._find_safe_uv_config(root_resolved, root_id) == str(
            ext_uv_toml.resolve()
        )
        for key, val in (
            ("UV_CACHE_DIR", "../ext_cache"),
            ("APPDATA", str(dart_root / "appdata")),
            ("USERPROFILE", str(dart_root)),
            ("HOME", str(dart_root)),
        ):
            mp.setenv(key, val)
        env = dart_pubspec._worker_env(root_resolved, root_id)
        assert env["UV_CACHE_DIR"] == str(ext_cache.resolve())
        assert "APPDATA" not in env and "USERPROFILE" not in env and "HOME" not in env


def test_dart_pubspec_avoids_probing_checkout_tmpdir_and_fails_closed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = _repo(
        tmp_path / "dart_tmp",
        {
            ".gitattributes": "vendor/core/** linguist-vendored\n",
            "packages/core/pubspec.yaml": "name: core\n",
            "packages/core/lib/a.dart": "int a() => 1;\n",
            "vendor/core/pubspec.yaml": "name: core\n",
            "vendor/core/lib/a.dart": "int a() => 1;\n",
        },
    )
    repo_tmp = dart_root / "tmp"
    repo_tmp.mkdir()
    ext_xdg = tmp_path / "ext_xdg"
    ext_uv_toml = _write_uv_toml(
        ext_xdg / "uv" / "uv.toml",
        f'cache-dir = "{(dart_root / "uv-cache").as_posix()}"\n',
    )
    root_resolved = dart_root.resolve()
    root_id = dart_pubspec._dir_identity(root_resolved)

    def fail_gettempdir() -> str:
        raise AssertionError("tempfile.gettempdir must not probe checkout TMPDIR")

    monkeypatch.setattr(tempfile, "tempdir", None)
    monkeypatch.setattr(tempfile, "gettempdir", fail_gettempdir)
    monkeypatch.setenv("TMPDIR", str(repo_tmp))
    assert bloat_audit.audit_repository(dart_root)["files_scanned"] == 1
    assert list(repo_tmp.iterdir()) == []

    captured = _capture_uv_calls(monkeypatch)
    for var in ("UV_CONFIG_FILE", "UV_CACHE_DIR", "UV_NO_CONFIG"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.setenv("HOME", str(dart_root))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(ext_xdg))
    dart_pubspec._load_pubspec_dicts_via_uv(dart_root, ["packages/core/pubspec.yaml"])
    assert list(repo_tmp.iterdir()) == []
    cmd0, env0, cwd0 = captured[0]
    assert not dart_pubspec._is_under_dir(Path(cwd0).resolve(), root_resolved, root_id)
    assert "TMPDIR" not in env0 and "HOME" not in env0 and "UV_CONFIG_FILE" not in env0
    assert "--no-config" in cmd0
    assert cmd0[cmd0.index("--config-file") + 1] == str(ext_uv_toml.resolve())
    assert env0["UV_CACHE_DIR"] == str(Path(cwd0) / "uv-cache")
    for no_cfg_val in ("true", "y", "t"):
        with monkeypatch.context() as mp:
            mp.setenv("UV_NO_CONFIG", no_cfg_val)
            dart_pubspec._load_pubspec_dicts_via_uv(
                dart_root, ["packages/core/pubspec.yaml"]
            )
    for cmd, _, _ in captured[1:4]:
        assert "--no-config" in cmd and "--config-file" not in cmd
    explicit_cfg = _write_uv_toml(tmp_path / "explicit_uv.toml")
    with monkeypatch.context() as mp:
        mp.setenv("UV_NO_CONFIG", "true")
        mp.setenv("UV_CONFIG_FILE", str(explicit_cfg))
        dart_pubspec._load_pubspec_dicts_via_uv(
            dart_root, ["packages/core/pubspec.yaml"]
        )
    assert captured[4][0][captured[4][0].index("--config-file") + 1] == str(
        explicit_cfg.resolve()
    )

    for var in ("TEMP", "TMP", "SystemRoot"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.setattr(dart_pubspec, "_FALLBACK_TEMP_DIRS", ())
    with pytest.raises(
        RuntimeError, match="writable temporary directory outside the repository"
    ):
        dart_pubspec._load_pubspec_dicts_via_uv(
            dart_root, ["packages/core/pubspec.yaml"]
        )
    assert list(repo_tmp.iterdir()) == []


def test_dart_pubspec_safe_import_yaml_is_thread_safe(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dart_root = tmp_path / "DartThreadRepo"
    dart_root.mkdir()
    sentinel = tmp_path / "thread_poisoned_yaml_ran"
    _install_poisoned_yaml(dart_root, sentinel, monkeypatch)
    monkeypatch.syspath_prepend(str(tmp_path / "keep_sys_path"))
    before_path = sys.path[:]
    active = 0
    max_active = 0
    counter_lock = threading.Lock()
    barrier = threading.Barrier(2)

    def on_yaml_import() -> None:
        nonlocal active, max_active
        with counter_lock:
            active += 1
            max_active = max(max_active, active)
        time.sleep(0.03)
        with counter_lock:
            active -= 1

    results: list[ModuleType | None] = []

    def worker() -> None:
        barrier.wait()
        results.append(dart_pubspec._safe_import_yaml(dart_root))

    _patch_yaml_import(monkeypatch, on_yaml_import)
    threads = [threading.Thread(target=worker), threading.Thread(target=worker)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert len(results) == 2 and all(mod is not None for mod in results)
    assert max_active == 1 and sys.path == before_path and not sentinel.exists()


def test_bloat_audit_monotonic_line_numbering_scales_linearly_on_large_js_file(
    tmp_path: Path,
) -> None:
    count = 2000
    body = "\n".join(
        f"function wrap_{idx}(x) {{ return target_{idx}(x); }}\n// spacer {idx}\n"
        for idx in range(count)
    )
    root = _repo(tmp_path, {"web/many.js": body + "\n"})
    start = time.process_time()
    report = bloat_audit.audit_repository(root, limit=0)
    elapsed = time.process_time() - start
    assert elapsed < 5.0, f"2000 JS pass-throughs took {elapsed:.2f}s"
    items = report["pass_through_functions"]
    assert len(items) == count
    assert (items[0]["name"], items[0]["line"]) == ("wrap_0", 1)
    assert (items[1000]["name"], items[1000]["line"]) == ("wrap_1000", 3001)
    assert (items[-1]["name"], items[-1]["line"]) == (f"wrap_{count - 1}", 5998)


def test_bloat_audit_linear_performance_on_synthetic_repo(tmp_path: Path) -> None:
    files: dict[str, str] = {"src/pkg/__init__.py": ""}
    for idx in range(120):
        nxt = f"from pkg.mod_{idx + 1} import f_{idx + 1}\n" if idx < 119 else ""
        files[f"src/pkg/mod_{idx}.py"] = (
            f"{nxt}def f_{idx}(x: int) -> int:\n    return x + {idx}\n"
        )
    files["src/pkg/main.py"] = "from pkg.mod_0 import f_0\nVALUE = f_0(1)\n"
    root = _repo(tmp_path, files)
    start = time.process_time()
    report = bloat_audit.audit_repository(root, limit=10)
    elapsed = time.process_time() - start
    assert elapsed < 5.0, f"synthetic 120-module audit took {elapsed:.2f}s"
    assert report["counts"]["test_only_modules"] == 0
    assert report["counts"]["thin_wrapper_modules"] == 120
