"""Pre-fix red runs (#1106): the replay picks the runner that ran the test and Bun's built-in test command."""

import json
from pathlib import Path

import plan_order
import pytest
from conftest import commit
from regression_js_dart import _expand_bun_script_segs, _pick_dart_seg
from test_plan_order import FIX, PLAN, TEST, pin_plan, write


@pytest.mark.parametrize(
    "flutter_import",
    ["package:flutter_test/flutter_test.dart", "helpers/pump_app.dart"],
)
def test_a_flutter_widget_test_replays_under_flutter_not_the_generated_vm_step(
    tmp_path: Path, flutter_import: str
) -> None:
    widget = tmp_path / "test/orders_test.dart"
    widget.parent.mkdir(parents=True)
    widget.write_text(
        f"import '{flutter_import}';\n"
        "void main() { testWidgets('shows orders', (tester) async {}); }\n"
    )
    env: dict[str, str] = {}
    flutter = (["flutter", "test", "--coverage"], env, set[str]())
    vm_step = ["dart", "test", "--coverage=coverage/vm", "--reporter=json", "$vm_tests"]
    picked = _pick_dart_seg(
        [flutter, (vm_step, env, set[str]())],
        "test/orders_test.dart",
        widget,
        "shows orders",
    )
    assert picked[0][0] == "flutter"


@pytest.mark.parametrize(
    "dart_first", [False, True], ids=["flutter-first", "dart-first"]
)
@pytest.mark.parametrize(
    ("rel", "runner"),
    [("test/parse_cli_test.dart", "dart"), ("test/orders_widget_test.dart", "flutter")],
)
def test_each_test_in_a_mixed_gate_replays_under_the_step_whose_glob_selects_it(
    tmp_path: Path, rel: str, runner: str, dart_first: bool
) -> None:
    test_file = tmp_path / rel
    test_file.parent.mkdir(parents=True)
    test_file.write_text(
        "import 'package:test/test.dart';\nvoid main() { test('parses', () {}); }\n"
    )
    flutter = (
        ["flutter", "test", "--machine", "test/*_widget_test.dart"],
        dict[str, str](),
        set[str](),
    )
    dart = (
        ["dart", "test", "--reporter=json", "test/*_cli_test.dart"],
        {"FIXTURE_DIR": "test/fixtures"},
        set[str](),
    )
    steps = [dart, flutter] if dart_first else [flutter, dart]
    assert _pick_dart_seg(steps, rel, test_file, "parses")[0][0] == runner


def test_a_pin_on_a_base_test_ignores_a_comment_naming_it_in_the_refactor(
    repository: Path,
) -> None:
    write(repository, FIX, "TOTAL = 0\n")
    write(repository, TEST, "def test_tax_pin():\n    assert True\n")
    base = commit(repository, "start")
    write(repository, PLAN, pin_plan())
    commit(repository, "plan first")
    write(repository, FIX, "TOTAL = 1\n")
    write(
        repository,
        TEST,
        "# test_tax_pin guards the total\ndef test_tax_pin():\n    assert True\n",
    )
    commit(repository, "refactor with a comment beside the pin test")
    plan_order.order_problem(repository, base)


def test_bun_test_runs_the_built_in_runner_even_with_a_test_script(
    tmp_path: Path,
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"test": "bun run lint && vitest run"}})
    )
    segments, folder = _expand_bun_script_segs(["bun", "test"], tmp_path)
    assert segments == [["bun", "test"]]
    assert folder == tmp_path
