import json
import subprocess
from pathlib import Path

import dart_test_report
import pytest
import regression_red
from conftest import git
from test_plan_order import write
from test_regression_red_dart_tree import (
    BUILDS_LIKE_BUILD_RUNNER,
    GATE,
    GROUP,
    L10N,
    L10N_YAML,
    MAKES_FILTERED,
    _items,
    _passing_run,
    _project,
)

NO_BUILD_RUNNER = '{"packages": []}\n'


def _log_text(log: Path) -> str:
    return log.read_text() if log.is_file() else ""


def _dart_starts(log: Path) -> list[str]:
    return [line for line in _log_text(log).splitlines() if line.startswith("dart ")]


def test_an_output_of_a_nested_example_package_is_not_made_for_the_plugin(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    mocks = "app/example/test/x_test.mocks.dart"
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={
            "app/example/pubspec.yaml": "name: example\n",
            "app/example/test/x_test.dart": "import 'x_test.mocks.dart';\n",
        },
        outputs=(mocks,),
    )
    write(repository, "app/.dart_tool/package_config.json", NO_BUILD_RUNNER)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert _dart_starts(log) == []


def test_a_part_line_inside_a_test_string_refuses_no_target(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sample = "const sample = '''\npart 'example.g.dart';\n''';\n"
    tree, _, _ = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={"app/test/gen_test.dart": sample},
    )
    write(repository, "app/.dart_tool/package_config.json", NO_BUILD_RUNNER)
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None


def test_an_arb_fixture_outside_the_arb_folder_starts_no_gen_l10n(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = "app/test/fixtures/x.arb"
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        files={fixture: '{"a": "1"}\n'},
        fix={fixture: '{"a": "2"}\n'},
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert "flutter gen-l10n" not in _log_text(log)
    assert all((tree / rel).is_file() for rel in L10N)


def test_a_fix_that_first_enables_gen_l10n_starts_no_gen_l10n_in_the_tree(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    tree, _, log = _project(
        repository,
        tmp_path,
        monkeypatch,
        differ=False,
        l10n=False,
        fix={"app/l10n.yaml": L10N_YAML, "app/lib/l10n/app_en.arb": '{"hi": "Hi"}\n'},
    )
    assert regression_red.prepare_deps(repository, tree, GROUP, GATE, 60.0) is None
    assert "flutter gen-l10n" not in _log_text(log)
    assert not any((tree / rel).exists() for rel in L10N)
