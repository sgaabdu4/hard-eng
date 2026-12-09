"""Deterministic O(N) read-only `bloat-audit` CLI tests."""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

import bloat_audit
from conftest import SOURCE, seed_repo

_repo = seed_repo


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


def _test_only(files: dict[str, str], tmp_path: Path) -> list[str]:
    report = bloat_audit.audit_repository(_repo(tmp_path, files))
    return [item["path"] for item in report["test_only_modules"]]


def _alias_package(
    tsconfig: str | None, folder: str = "packages/app", name: str = "b"
) -> dict[str, str]:
    files = {
        f"{folder}/package.json": '{"name": "app"}\n',
        f"{folder}/src/a.ts": f'import {{ value }} from "@/{name}";\nexport const a = value;\n',
        f"{folder}/src/{name}.test.ts": f'import {{ value }} from "./{name}";\nconsole.log(value);\n',
        f"{folder}/src/{name}.ts": "export const value = 1;\n",
        "web/page.ts": 'import { a } from "../packages/app/src/a";\nexport const p = a;\n',
    }
    if tsconfig is not None:
        files[f"{folder}/tsconfig.json"] = tsconfig
    return files


def test_an_alias_import_in_a_package_folder_resolves_from_that_package(
    tmp_path: Path,
) -> None:
    mapped = '{"compilerOptions": {"paths": {"@/*": ["src/*"]}}}\n'
    assert _test_only(_alias_package(mapped), tmp_path) == []


def test_an_alias_import_follows_the_package_tsconfig_mapping_and_falls_back_to_its_src(
    tmp_path: Path,
) -> None:
    files = _alias_package('{"compilerOptions": {"paths": {"@/*": ["lib/*"]}}}\n')
    files["packages/app/lib/b.ts"] = files.pop("packages/app/src/b.ts")
    files["packages/app/lib/b.test.ts"] = files.pop("packages/app/src/b.test.ts")
    assert _test_only(files, tmp_path / "mapped") == []
    assert _test_only(_alias_package(None), tmp_path / "package-only") == []


def test_an_alias_import_resolves_from_the_package_root_when_the_package_has_no_src_folder(
    tmp_path: Path,
) -> None:
    files = {
        "packages/app/package.json": '{"name": "app"}\n',
        "packages/app/a.ts": 'import { value } from "@/b";\nexport const a = value;\n',
        "packages/app/b.test.ts": 'import { value } from "./b";\nconsole.log(value);\n',
        "packages/app/b.ts": "export const value = 1;\n",
        "web/page.ts": 'import { a } from "../packages/app/a";\nexport const p = a;\n',
    }
    assert _test_only(files, tmp_path) == []


def test_an_alias_import_never_resolves_into_another_package(tmp_path: Path) -> None:
    files = _alias_package('{"compilerOptions": {"paths": {"@/*": ["src/*"]}}}\n')
    files["packages/app/src/a.ts"] = files["packages/app/src/a.ts"].replace(
        "@/b", "@/c"
    )
    files["packages/other/package.json"] = '{"name": "other"}\n'
    files["packages/other/src/c.ts"] = "export const value = 2;\n"
    files["packages/other/src/c.test.ts"] = (
        'import { value } from "./c";\nconsole.log(value);\n'
    )
    assert _test_only(files, tmp_path) == [
        "packages/app/src/b.ts",
        "packages/other/src/c.ts",
    ]


def test_an_alias_import_in_the_repo_root_still_resolves_from_src(
    tmp_path: Path,
) -> None:
    files = {
        "src/a.ts": 'import { value } from "@/b";\nexport const a = value;\n',
        "src/b.ts": "export const value = 1;\n",
        "src/b.test.ts": 'import { value } from "./b";\nconsole.log(value);\n',
        "web/page.ts": 'import { a } from "../src/a";\nexport const p = a;\n',
    }
    assert _test_only(files, tmp_path) == []


def test_an_alias_import_reads_a_tsconfig_with_comments_and_trailing_commas(
    tmp_path: Path,
) -> None:
    files = _alias_package(
        '{\n  // paths\n  "compilerOptions": {\n    /* map */\n    "paths": {"@/*": ["lib/*"],},\n  },\n}\n'
    )
    files["packages/app/lib/b.ts"] = files.pop("packages/app/src/b.ts")
    files["packages/app/lib/b.test.ts"] = files.pop("packages/app/src/b.test.ts")
    assert _test_only(files, tmp_path) == []


def _extended_package(extends: object, base: dict[str, str]) -> dict[str, str]:
    files = _alias_package(json.dumps({"extends": extends}))
    files["packages/app/lib/b.ts"] = files.pop("packages/app/src/b.ts")
    files["packages/app/lib/b.test.ts"] = files.pop("packages/app/src/b.test.ts")
    files.update(base)
    return files


BASE_PATHS = json.dumps({"compilerOptions": {"paths": {"@/*": ["packages/app/lib/*"]}}})


def test_an_alias_import_follows_the_paths_of_an_extended_tsconfig(
    tmp_path: Path,
) -> None:
    for number, (extends, base) in enumerate(
        [
            ("../../tsconfig.base.json", {"tsconfig.base.json": BASE_PATHS}),
            ("../../tsconfig.base", {"tsconfig.base.json": BASE_PATHS}),
            (
                ["../../tsconfig.old.json", "../../tsconfig.base.json"],
                {
                    "tsconfig.old.json": '{"compilerOptions": {"paths": {"@/*": ["packages/app/old/*"]}}}',
                    "tsconfig.base.json": BASE_PATHS,
                },
            ),
            (
                "./tsconfig.mid.json",
                {
                    "packages/app/tsconfig.mid.json": '{"extends": "../../tsconfig.base.json"}',
                    "tsconfig.base.json": BASE_PATHS,
                },
            ),
        ]
    ):
        files = _extended_package(extends, base)
        assert _test_only(files, tmp_path / str(number)) == [], extends


def test_an_alias_import_prefers_the_paths_of_the_package_over_its_extended_tsconfig(
    tmp_path: Path,
) -> None:
    files = _alias_package(
        '{"extends": "../../tsconfig.base.json", "compilerOptions": {"paths": {"@/*": ["src/*"]}}}'
    )
    files["tsconfig.base.json"] = BASE_PATHS
    files["packages/app/lib/b.ts"] = "export const other = 1;\n"
    assert _test_only(files, tmp_path) == []


def test_an_extends_cycle_or_a_missing_base_ends_the_lookup(tmp_path: Path) -> None:
    cycle = _extended_package(
        "./tsconfig.mid.json",
        {"packages/app/tsconfig.mid.json": '{"extends": "./tsconfig.json"}'},
    )
    assert _test_only(cycle, tmp_path / "cycle") == ["packages/app/lib/b.ts"]
    missing = _extended_package("../../absent.json", {})
    assert _test_only(missing, tmp_path / "missing") == ["packages/app/lib/b.ts"]


def _audit_in_new_process(root: Path, setup: str, report: str) -> list[str]:
    code = (
        f"import sys\nsys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        f"{setup}\nimport bloat_audit\nfrom pathlib import Path\n"
        f"bloat_audit.audit_repository(Path({str(root)!r}))\n{report}\n"
    )
    result = subprocess.run(
        [sys.executable, "-I", "-c", code], capture_output=True, text=True, check=True
    )
    return result.stdout.split()


def _packages(count: int, import_of_b: str) -> dict[str, str]:
    files: dict[str, str] = {}
    for index in range(count):
        folder = f"packages/p{index}"
        files[f"{folder}/package.json"] = '{"name": "p"}\n'
        files[f"{folder}/tsconfig.json"] = '{"compilerOptions": {}}\n'
        files[f"{folder}/src/b.ts"] = "export const value = 1;\n"
        files[f"{folder}/src/a.ts"] = (
            f'import {{ value }} from "{import_of_b}";\nexport const a = value;\n'
        )
    return files


def test_an_audit_of_a_project_with_no_alias_import_loads_no_alias_module(
    tmp_path: Path,
) -> None:
    report = "print(*sys.modules)"
    plain = _packages(3, "./b")
    aliased = _packages(3, "@/b")
    assert "bloat_alias" not in _audit_in_new_process(
        _repo(tmp_path, plain, "plain"), "", report
    )
    assert "bloat_alias" in _audit_in_new_process(
        _repo(tmp_path, aliased, "aliased"), "", report
    )


def test_a_project_with_no_alias_import_lists_no_package_files(tmp_path: Path) -> None:
    count = 40
    setup = (
        "import pathlib\n"
        "real = pathlib.PurePosixPath\n"
        "made = [0]\n"
        "class Counting(real):\n"
        "    def __init__(self, *parts):\n"
        "        made[0] += 1\n"
        "        super().__init__(*parts)\n"
        "pathlib.PurePosixPath = Counting\n"
    )
    report = "print(made[0])"
    plain = _packages(count, "./b")
    aliased = {**plain, "packages/p0/src/a.ts": 'import "@/b";\n'}
    without = int(
        _audit_in_new_process(_repo(tmp_path, plain, "plain"), setup, report)[0]
    )
    with_alias = int(
        _audit_in_new_process(_repo(tmp_path, aliased, "aliased"), setup, report)[0]
    )
    assert with_alias - without >= len(plain)
