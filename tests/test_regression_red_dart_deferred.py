from pathlib import Path

import pytest
import regression_red
from conftest import git
from test_plan_order import write
from test_regression_red_dart_tree import (
    BUILDER_PUBSPEC,
    GATE,
    GROUP,
    OPTIONS,
    _library,
    _project,
    _starts_needing,
    _steps,
)


def _deferred(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    dart: str = "",
    pubspec: str = BUILDER_PUBSPEC,
) -> tuple[str, Path]:
    tree, pre_fix, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={"app/.gitignore": "lib/options.dart\n", "app/pubspec.yaml": pubspec},
        dart=dart,
    )
    write(repository, OPTIONS, _library(OPTIONS))
    git(repository, "worktree", "remove", "--force", str(tree))
    return pre_fix, log


def _target(pre_fix: str, name: str) -> regression_red.Target:
    path = f"app/test/{name}_test.dart"
    return regression_red.Target(path, name, name, frozenset(), pre_fix, GROUP, GATE)


def _refusal(pre_fix: str, rel: str) -> str:
    return (
        f"`app/test/a_test.dart::a` could not start on the pre-fix tree at "
        f"`{pre_fix[:12]}` (exit 1): lib/a.dart:1:8: Error: Error when reading "
        f"'{rel}': No such file or directory"
    )


def test_a_test_that_starts_without_the_undecided_file_gets_no_build(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pre_fix, log = _deferred(repository, tmp_path, monkeypatch)
    _starts_needing(monkeypatch, log, "lib/cart.dart")
    items = [_target(pre_fix, "a")]
    assert regression_red._run_group(repository, pre_fix, items, 60.0) == []
    assert _steps(log) == ["start part 'cart.freezed.dart';"]


def test_a_failed_build_for_the_undecided_file_copies_nothing_and_keeps_the_refusal(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failing = "echo \"E lib/builder.dart:3:8: Error: Error when reading 'lib/options.dart'\"\nexit 1"
    pre_fix, log = _deferred(repository, tmp_path, monkeypatch, dart=failing)
    _starts_needing(monkeypatch, log, "lib/options.dart")
    items = [_target(pre_fix, "a")]
    message = (
        f"{_refusal(pre_fix, 'lib/options.dart')} The build that would make or copy "
        f"`{OPTIONS}` failed: build_runner failed (exit 1): E lib/builder.dart:3:8: "
        "Error: Error when reading 'lib/options.dart'"
    )
    assert regression_red._run_group(repository, pre_fix, items, 60.0) == [message]
    assert _steps(log) == ["start missing", "dart"]


def test_a_refusal_that_names_another_file_starts_no_build(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pre_fix, log = _deferred(repository, tmp_path, monkeypatch)
    _starts_needing(monkeypatch, log, "lib/other.dart")
    items = [_target(pre_fix, "a")]
    assert regression_red._run_group(repository, pre_fix, items, 60.0) == [
        _refusal(pre_fix, "lib/other.dart")
    ]
    assert _steps(log) == ["start missing"]


def test_two_tests_that_need_the_undecided_file_share_one_build(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pre_fix, log = _deferred(repository, tmp_path, monkeypatch)
    _starts_needing(monkeypatch, log, "lib/options.dart")
    items = [_target(pre_fix, "a"), _target(pre_fix, "b")]
    assert regression_red._run_group(repository, pre_fix, items, 60.0) == []
    copied = f"start // {OPTIONS}"
    assert _steps(log) == ["start missing", "dart", copied, copied]


def test_a_package_whose_own_pubspec_lacks_build_runner_gets_the_input_at_once(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pre_fix, log = _deferred(repository, tmp_path, monkeypatch, pubspec="name: app\n")
    assert (
        "build_runner"
        in (repository / "app/.dart_tool/package_config.json").read_text()
    )
    tree = tmp_path / "tree"
    git(repository, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert (tree / OPTIONS).read_text() == _library(OPTIONS)
    assert _steps(log) == []


@pytest.mark.parametrize(
    "pubspec",
    ["name: app\nresolution: workspace\n", "name: app\nworkspace:\n  - packages/a\n"],
)
def test_a_package_of_a_pub_workspace_gets_no_input_at_once(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, pubspec: str
) -> None:
    pre_fix, log = _deferred(repository, tmp_path, monkeypatch, pubspec=pubspec)
    tree = tmp_path / "tree"
    git(repository, "worktree", "add", "--detach", "--quiet", str(tree), pre_fix)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert not (tree / OPTIONS).exists()
    assert _steps(log) == []
