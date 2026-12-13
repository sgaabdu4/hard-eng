"""A lib/ Dart file is a Flutter screen only when it holds widget code, and its guideline test must import it."""

import json
from pathlib import Path

import pytest
from conftest import commit
from plan_order import order_problem
from test_plan_order import PLAN, plan, write
from ui_proof import Change, guideline_problem, is_visible

SERVICE = "class XService {\n  void sync() => log('sync started');\n}\n"
OBSERVER = "class Sync with WidgetsBindingObserver {\n  void start() => WidgetsBinding.instance.addObserver(this);\n}\n"
LOG_EDIT = "@@ -2 +2 @@\n-  void sync() => log('sync begun');\n+  void sync() => log('sync started');\n"
LOG_REMOVAL = "@@ -3,1 +2,0 @@\n-  void stop() => log('stopped');\n"
WIDGET_REMOVAL = "@@ -1,2 +1,1 @@\n int v = 1;\n-Widget card() => Text('a');\n"
GUIDELINE_TEST = "import 'package:shop/ui/card.dart';\n" + "".join(
    f"meetsGuideline({name}Guideline);\n"
    for name in ("textContrast", "labeledTapTarget", "iOSTapTarget", "androidTapTarget")
)
OTHER_SCREEN = GUIDELINE_TEST.replace("ui/card.dart", "ui/other.dart")


@pytest.mark.parametrize(
    ("patch", "source", "seen"),
    [
        (LOG_EDIT, SERVICE, False),
        (LOG_REMOVAL, SERVICE, False),
        (WIDGET_REMOVAL, "int v = 1;\n", True),
        ("@@ -2 +2 @@\n-  void start() {}\n+  void start() => 1;\n", OBSERVER, False),
    ],
    ids=["log-string", "removed-log", "removed-widget", "widgets-binding-observer"],
)
def test_a_lib_dart_change_is_visible_only_with_widget_code_at_the_head_or_removed(
    patch: str, source: str, seen: bool
) -> None:
    assert is_visible(Change("app/lib/core/x.dart", patch, source)) is seen


@pytest.mark.parametrize(
    ("changed", "test", "needed"),
    [
        ("app/lib/ui/card.dart", GUIDELINE_TEST, False),
        ("app/lib/ui/card.dart", f"// ui/card.dart\n{OTHER_SCREEN}", True),
        ("app/lib/ui/card.dart", GUIDELINE_TEST.replace(":shop/", ":kit/"), True),
        ("app/lib/core/theme/app_theme.dart", "", False),
    ],
    ids=["imported", "named-in-a-comment", "other-package", "theme-file"],
)
def test_a_guideline_test_counts_only_when_it_imports_the_widget_file(
    tmp_path: Path, changed: str, test: str, needed: bool
) -> None:
    files = {
        "hard-eng.gates.json": json.dumps(
            {"packages": [{"name": "shop", "path": "app", "language": "dart"}]}
        ),
        "app/pubspec.yaml": "name: shop\ndependencies:\n  flutter:\n    sdk: flutter\n",
        "app/lib/ui/card.dart": "Widget card() => Text('New');\n",
        "app/lib/core/theme/app_theme.dart": "const brand = Color(0xFF0000FF);\n",
        "app/test/ui/card_test.dart": test,
    }
    for path, text in files.items():
        (tmp_path / path).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / path).write_text(text)
    problem = guideline_problem(tmp_path, [changed])
    assert "imports it" in (problem or "") if needed else problem is None


def test_a_flutter_service_change_needs_no_mock(repository: Path) -> None:
    gates = {"shipping": {"ui_paths": ["app/lib/**"]}}
    write(repository, "hard-eng.gates.json", json.dumps(gates))
    base = commit(repository, "screen files")
    write(repository, PLAN, plan())
    commit(repository, "plan")
    service = "app/lib/core/services/x_service.dart"
    write(repository, service, SERVICE)
    commit(repository, "service")
    write(repository, service, SERVICE.replace("started", "begun"))
    commit(repository, "service log text")
    order_problem(repository, base)
