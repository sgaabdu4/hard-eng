"""Pre-fix red runs (#1106): the replay picks the runner that ran the test and Bun's built-in test command."""

import json
from pathlib import Path

import pytest
from regression_js_dart import _expand_bun_script_segs, _pick_dart_seg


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


def test_bun_test_runs_the_built_in_runner_even_with_a_test_script(
    tmp_path: Path,
) -> None:
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"test": "bun run lint && vitest run"}})
    )
    segments, folder = _expand_bun_script_segs(["bun", "test"], tmp_path)
    assert segments == [["bun", "test"]]
    assert folder == tmp_path
