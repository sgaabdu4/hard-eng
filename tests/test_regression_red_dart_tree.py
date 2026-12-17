import json
import os
import shutil
import sys
from pathlib import Path
from typing import cast

import pytest
import regression_red
import regression_reports
from conftest import commit, git
from gate_config import Gate, Group
from test_plan_order import write

GROUP = cast(Group, {"path": "app", "language": "dart", "checks": []})
GATE = cast(Gate, {"name": "tests", "role": "tests", "command": ["flutter", "test"]})
L10N = (
    "app/lib/l10n/app_localizations.g.dart",
    "app/lib/l10n/app_localizations_en.g.dart",
)
PARTS = ("app/lib/model.g.dart", "app/lib/cart.freezed.dart")
CONFIG = {
    "configVersion": 2,
    "packages": [
        {
            "name": "build_runner",
            "rootUri": "file:///pub/build_runner-2.17.2",
            "packageUri": "lib/",
        }
    ],
}
LOADER = [
    {"type": "testStart", "test": {"id": 1, "name": "loading /t/test/a_test.dart"}},
    {
        "type": "error",
        "testID": 1,
        "error": 'Failed to load "/t/test/a_test.dart":\nlib/a.dart:1:8: '
        "Error: Error when reading 'lib/l10n/app_localizations.g.dart': "
        "No such file or directory",
    },
    {
        "type": "testDone",
        "testID": 1,
        "result": "error",
        "hidden": False,
        "skipped": False,
    },
    {"type": "done", "success": False},
]


def _project(
    root: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    differ: bool,
    pubspec: str = "name: app\ndev_dependencies:\n  build_runner: ^2.17.0\n",
    dart: str = "",
) -> tuple[Path, str, Path]:
    write(root, ".gitignore", "**.g.dart\n**.freezed.dart\n.dart_tool/\n")
    write(root, "app/pubspec.yaml", pubspec)
    write(root, "app/l10n.yaml", "output-localization-file: app_localizations.g.dart\n")
    write(root, "app/lib/l10n/app_en.arb", '{"hi": "Hi"}\n')
    write(root, "app/lib/model.dart", "part 'model.g.dart';\n")
    write(root, "app/lib/cart.dart", "part 'cart.freezed.dart';\nint tax = 1;\n")
    pre_fix = commit(root, "pre-fix")
    if differ:
        write(root, "app/lib/cart.dart", "part 'cart.freezed.dart';\nint tax = 2;\n")
        write(root, "app/lib/l10n/app_en.arb", '{"hi": "Hello"}\n')
        commit(root, "fix")
    write(root, "app/.dart_tool/package_config.json", json.dumps(CONFIG))
    for rel in (*PARTS, *L10N, "app/.dart_tool/build/generated/app/lib/x.g.dart"):
        write(root, rel, f"// {rel}\n")
    tree = tmp_path / "tree"
    git(root, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
    log = tmp_path / "tools.log"
    for name, body in (("dart", dart), ("flutter", "")):
        write(
            tmp_path,
            f"bin/{name}",
            f'#!/bin/sh\necho "{name} $*" >> {log}\npwd >> {log}\n'
            f"[ -e lib/model.g.dart ] && echo early >> {log}\n{body}\n",
        )
        (tmp_path / "bin" / name).chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
    return tree, pre_fix, log


def test_the_pre_fix_tree_gets_the_dart_package_graph(tmp_path: Path) -> None:
    root, tree = tmp_path / "root", tmp_path / "tree"
    write(root, "app/.dart_tool/package_config.json", '{"configVersion": 2}\n')
    write(root, "app/.dart_tool/package_graph.json", '{"packages": []}\n')
    (tree / "app").mkdir(parents=True)
    regression_red.prepare_deps(root, tree, GROUP, GATE, 60.0)
    graph = tree / "app/.dart_tool/package_graph.json"
    assert graph.read_text() == '{"packages": []}\n'
    (root / "app/.dart_tool/package_graph.json").unlink()
    shutil.rmtree(tree / "app/.dart_tool")
    regression_red.prepare_deps(root, tree, GROUP, GATE, 60.0)
    assert (tree / "app/.dart_tool/package_config.json").is_file()
    assert not graph.exists()


def test_the_pre_fix_tree_copies_generated_dart_files_whose_source_matches(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(repository, tmp_path, monkeypatch, differ=False)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    for rel in (*PARTS, *L10N):
        assert (tree / rel).read_text() == f"// {rel}\n"
    assert not (tree / "app/.dart_tool/build").exists()
    assert not log.exists()


def test_the_pre_fix_tree_makes_generated_dart_files_whose_source_differs(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(repository, tmp_path, monkeypatch, differ=True)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    app = (tree / "app").resolve()
    assert log.read_text().splitlines() == [
        "flutter gen-l10n",
        str(app),
        (
            f"dart --packages={app}/.dart_tool/package_config.json "
            "/pub/build_runner-2.17.2/bin/build_runner.dart build "
            "--build-filter=lib/cart.freezed.dart"
        ),
        str(app),
    ]
    assert (tree / "app/lib/model.g.dart").read_text() == "// app/lib/model.g.dart\n"
    assert not any(
        (tree / rel).exists() for rel in ("app/lib/cart.freezed.dart", *L10N)
    )


def test_a_failed_dart_generator_refuses_each_test_of_its_package(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failing = (
        "echo '[INFO] Generating build script'\necho '[SEVERE] Error: boom'\nexit 1"
    )
    tree, pre_fix, log = _project(
        repository, tmp_path, monkeypatch, differ=True, dart=failing
    )
    git(repository, "worktree", "remove", "--force", str(tree))
    ran: list[object] = []

    def _no_run(*args: object, **_kw: object) -> None:
        ran.append(args)

    monkeypatch.setattr(regression_red, "build_run", _no_run)
    items = [
        regression_red.Target(
            f"app/test/{n}_test.dart", n, n, frozenset(), pre_fix, GROUP, GATE
        )
        for n in ("a", "b")
    ]
    problems = regression_red._run_group(repository, pre_fix, items, 60.0)
    assert problems == [
        f"`app/test/{n}_test.dart::{n}` could not start on the pre-fix tree at "
        f"`{pre_fix[:12]}`: build_runner failed (exit 1): [SEVERE] Error: boom"
        for n in ("a", "b")
    ]
    assert ran == []
    assert sum(line.startswith("dart ") for line in log.read_text().splitlines()) == 1
    shutil.rmtree(tmp_path / "tree", ignore_errors=True)
    write(tmp_path, "bin/dart", "#!/bin/sh\nexec sleep 30\n")
    stopped = tmp_path / "stopped"
    git(repository, "worktree", "add", "--detach", "--quiet", str(stopped), pre_fix)
    assert regression_red.prepare_deps(repository, stopped, GROUP, GATE, 1.0) == (
        "build_runner did not finish within 1 s"
    )
    write(stopped, "app/pubspec.yaml", "name: app\n")
    assert regression_red.prepare_deps(repository, stopped, GROUP, GATE, 60.0) == (
        "`app/lib/cart.freezed.dart` needs build_runner, "
        "and `app/pubspec.yaml` lists none"
    )


def test_a_dart_run_that_cannot_start_names_the_tool_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    graph = (
        'Flutter failed to read file at "/t/.dart_tool/package_graph.json". '
        "PathNotFoundException"
    )
    assert regression_reports.judge_outcome(
        "dart", 1, graph + "\n", "test/a_test.dart", "a", "deadbeef1234"
    ) == (
        "`test/a_test.dart::a` could not start on the pre-fix tree at "
        f"`deadbeef1234` (exit 1): {graph}"
    )
    loader = "".join(json.dumps(event) + "\n" for event in LOADER)
    script = f"import sys; sys.stdout.write({loader!r}); sys.exit(1)"

    def _loader_run(
        *_args: object, **_kw: object
    ) -> tuple[list[str], dict[str, str], Path]:
        return ([sys.executable, "-c", script], {}, tmp_path)

    monkeypatch.setattr(regression_red, "build_run", _loader_run)
    item = regression_red.Target(
        "test/a_test.dart", "a", "a", frozenset(), "deadbeef1234", GROUP, GATE
    )
    assert regression_red._run_one_target(tmp_path, tmp_path, item, 30.0) == (
        "`test/a_test.dart::a` could not start on the pre-fix tree at "
        "`deadbeef1234` (exit 1): lib/a.dart:1:8: Error: Error when reading "
        "'lib/l10n/app_localizations.g.dart': No such file or directory"
    )
    passing = [
        {"type": "testStart", "test": {"id": 2, "name": "a", "line": 3}},
        {"type": "testDone", "testID": 2, "result": "success", "hidden": False},
    ]
    passed = "".join(json.dumps(event) + "\n" for event in passing)
    assert "passes on the code before the fix" in (
        regression_reports.judge_outcome(
            "dart", 0, passed, "test/a_test.dart", "a", "deadbeef1234"
        )
        or ""
    )
