"""Dart import/export URI-only path rewrites do not mark untouched Flutter widgets visible."""

import difflib
import json
from pathlib import Path

import native_ui
import pytest
import ui_proof
from ui_proof import Change, is_visible

WIDGET_BODY = (
    "@immutable\n"
    "class SettingsScreen extends StatelessWidget {\n"
    "  const SettingsScreen({super.key});\n"
    "  @override\n"
    "  Widget build(BuildContext context) => const AppSwitch();\n"
    "}\n"
)


def _patch(old: str, new: str) -> str:
    lines = list(
        difflib.unified_diff(
            old.splitlines(),
            new.splitlines(),
            fromfile="a/lib/screen.dart",
            tofile="b/lib/screen.dart",
            lineterm="",
        )
    )
    return "\n".join(lines[2:])


NON_VISIBLE_CASES: dict[str, tuple[str, str, str]] = {
    "package-dir-move": (
        "lib/features/settings/settings_screen.dart",
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/src/shared/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/core/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
    ),
    "relative-dir-move": (
        "lib/features/settings/settings_screen.dart",
        "import 'package:flutter/widgets.dart';\n"
        "import '../shared/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n"
        "import '../../core/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
    ),
    "relative-to-package-move": (
        "lib/features/settings/settings_screen.dart",
        "import 'package:flutter/widgets.dart';\n"
        "import '../shared/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/core/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
    ),
    "wrapped-clauses-and-annotations": (
        "lib/features/settings/settings_screen.dart",
        "import 'dart:async';\n"
        "@deprecated\n"
        "import 'package:app/src/shared/widgets/app_switch.dart'\n"
        "    deferred as sw\n"
        "    show AppSwitch\n"
        "    hide LegacySwitch;\n\n" + WIDGET_BODY,
        "import 'dart:async';\n"
        "@deprecated\n"
        "import 'package:app/core/widgets/app_switch.dart' deferred as sw show AppSwitch hide LegacySwitch;\n\n"
        + WIDGET_BODY,
    ),
    "conditional-uri-move": (
        "lib/features/settings/settings_screen.dart",
        "import 'dart:io'\n"
        "    if (dart.library.html) 'package:app/src/web/app_switch.dart'\n"
        "    if (dart.library.js_interop == 'true') 'package:app/src/js/app_switch.dart';\n\n"
        + WIDGET_BODY,
        "import 'dart:io'\n"
        "    if (dart.library.html) 'package:app/core/web/app_switch.dart'\n"
        "    if (dart.library.js_interop == 'true') 'package:app/core/js/app_switch.dart';\n\n"
        + WIDGET_BODY,
    ),
    "reordered-across-hunks-with-comment": (
        "lib/features/settings/settings_screen.dart",
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/features/a.dart';\n"
        "import 'package:app/features/b.dart';\n"
        "import 'package:app/features/c.dart';\n"
        "import 'package:app/features/d.dart';\n"
        "import 'package:app/src/shared/widgets/app_switch.dart'; // old path\n\n"
        + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/core/widgets/app_switch.dart';\n"
        "import 'package:app/features/a.dart';\n"
        "import 'package:app/features/b.dart';\n"
        "import 'package:app/features/c.dart';\n"
        "import 'package:app/features/d.dart';\n\n" + WIDGET_BODY,
    ),
    "export-barrel-move": (
        "lib/core/widgets.dart",
        "export 'src/shared/widgets/app_switch.dart' show AppSwitch;\n",
        "export 'core/widgets/app_switch.dart' show AppSwitch;\n",
    ),
    "theme-path-import-move": (
        "lib/core/theme/app_theme.dart",
        "import 'package:flutter/material.dart';\n"
        "import 'package:app/src/shared/theme/app_colors.dart';\n\n" + WIDGET_BODY,
        "import 'package:flutter/material.dart';\n"
        "import 'package:app/core/theme/app_colors.dart';\n\n" + WIDGET_BODY,
    ),
}


VISIBLE_CASES: dict[str, tuple[str, str]] = {
    "changed-show-clause": (
        "import 'package:app/src/app_switch.dart' show AppSwitch;\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart' show AppSwitch, ExtraSwitch;\n"
        + WIDGET_BODY,
    ),
    "changed-hide-clause": (
        "import 'package:app/src/app_switch.dart' hide Legacy;\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart' show Legacy;\n" + WIDGET_BODY,
    ),
    "changed-as-prefix": (
        "import 'package:app/src/app_switch.dart' as sw;\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart' as sw2;\n" + WIDGET_BODY,
    ),
    "changed-deferred": (
        "import 'package:app/src/app_switch.dart' deferred as sw;\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart' as sw;\n" + WIDGET_BODY,
    ),
    "changed-conditional-if": (
        "import 'package:app/src/stub.dart' if (dart.library.io) 'package:app/src/io.dart';\n"
        + WIDGET_BODY,
        "import 'package:app/core/stub.dart' if (dart.library.html) 'package:app/core/io.dart';\n"
        + WIDGET_BODY,
    ),
    "changed-conditional-value": (
        "import 'package:app/src/stub.dart' if (dart.library.io == 'true') 'package:app/src/io.dart';\n"
        + WIDGET_BODY,
        "import 'package:app/core/stub.dart' if (dart.library.io == 'false') 'package:app/core/io.dart';\n"
        + WIDGET_BODY,
    ),
    "import-to-export": (
        "import 'package:app/src/app_switch.dart';\n" + WIDGET_BODY,
        "export 'package:app/core/app_switch.dart';\n" + WIDGET_BODY,
    ),
    "changed-annotation": (
        "@deprecated\nimport 'package:app/src/app_switch.dart';\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart';\n" + WIDGET_BODY,
    ),
    "widget-edit-alongside-import": (
        "import 'package:app/src/app_switch.dart';\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart';\n"
        + WIDGET_BODY.replace("const AppSwitch()", "const AppSwitch(enabled: false)"),
    ),
    "single-sided-added-import": (
        "import 'package:flutter/widgets.dart';\n" + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/core/app_switch.dart';\n" + WIDGET_BODY,
    ),
    "single-sided-removed-import": (
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/src/app_switch.dart';\n" + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n" + WIDGET_BODY,
    ),
    "filename-swap": (
        "import 'package:app/src/app_switch.dart';\n" + WIDGET_BODY,
        "import 'package:app/core/app_toggle.dart';\n" + WIDGET_BODY,
    ),
    "different-package-swap": (
        "import 'package:pkg_a/widgets/app_switch.dart';\n" + WIDGET_BODY,
        "import 'package:pkg_b/widgets/app_switch.dart';\n" + WIDGET_BODY,
    ),
    "dart-sdk-uri-swap": (
        "import 'dart:io';\n" + WIDGET_BODY,
        "import 'dart:html';\n" + WIDGET_BODY,
    ),
    "part-directive-edit": (
        "import 'package:flutter/widgets.dart';\npart 'old.g.dart';\n" + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\npart 'new.g.dart';\n" + WIDGET_BODY,
    ),
    "part-of-directive-edit": (
        "part of 'src/old_lib.dart';\n" + WIDGET_BODY,
        "part of 'core/old_lib.dart';\n" + WIDGET_BODY,
    ),
    "library-directive-edit": (
        "library old_ui;\nimport 'package:app/src/app_switch.dart';\n" + WIDGET_BODY,
        "library new_ui;\nimport 'package:app/core/app_switch.dart';\n" + WIDGET_BODY,
    ),
    "triple-quoted-string-spoof": (
        (
            "import 'package:flutter/widgets.dart';\n"
            "class Demo extends StatelessWidget {\n"
            "  static const sample = '''\n"
            "import 'package:app/src/shared/widgets/app_switch.dart';\n"
            "''';\n"
            "}\n"
        ),
        (
            "import 'package:flutter/widgets.dart';\n"
            "class Demo extends StatelessWidget {\n"
            "  static const sample = '''\n"
            "import 'package:app/core/widgets/app_switch.dart';\n"
            "''';\n"
            "}\n"
        ),
    ),
    "uncomment-code-spoof": (
        "import 'package:app/src/app_switch.dart';\n"
        "/*\n"
        "final extra = 1;\n"
        "*/\n" + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart';\nfinal extra = 1;\n" + WIDGET_BODY,
    ),
}


def _flutter_repo(tmp_path: Path, rel_path: str, text: str) -> Path:
    root = tmp_path / "app"
    (root / "test").mkdir(parents=True)
    (root / "pubspec.yaml").write_text(
        "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n"
    )
    (root / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [{"path": ".", "language": "dart", "gates": []}],
                "shared": [],
                "shipping": {"ui_paths": ["lib/**"]},
            }
        )
    )
    target = root / rel_path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(text)
    return root


@pytest.mark.parametrize(
    ("rel_path", "old", "new"),
    NON_VISIBLE_CASES.values(),
    ids=NON_VISIBLE_CASES,
)
def test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem(
    tmp_path: Path, rel_path: str, old: str, new: str
) -> None:
    patch = _patch(old, new)
    assert not is_visible(Change(rel_path, patch, new))
    root = _flutter_repo(tmp_path, rel_path, new)
    _, visible = ui_proof.visible_changes(
        root, [{"filename": rel_path, "patch": patch}], ["lib/**"]
    )
    assert visible == []
    assert native_ui.guideline_problem(root, visible) is None


@pytest.mark.parametrize(
    ("old", "new"),
    VISIBLE_CASES.values(),
    ids=VISIBLE_CASES,
)
def test_dart_non_uri_edits_and_spoofing_stay_visible(
    tmp_path: Path, old: str, new: str
) -> None:
    rel_path = "lib/features/settings/settings_screen.dart"
    patch = _patch(old, new)
    assert is_visible(Change(rel_path, patch, new))
    root = _flutter_repo(tmp_path, rel_path, new)
    _, visible = ui_proof.visible_changes(
        root, [{"filename": rel_path, "patch": patch}], ["lib/**"]
    )
    assert visible == [rel_path]
    problem = native_ui.guideline_problem(root, visible)
    assert problem is not None and "meetsGuideline" in problem


def test_hunkless_dart_import_patch_fails_closed() -> None:
    new = "import 'package:app/core/widgets/app_switch.dart';\n\n" + WIDGET_BODY
    hunkless = (
        "-import 'package:app/src/shared/widgets/app_switch.dart';\n"
        "+import 'package:app/core/widgets/app_switch.dart';"
    )
    assert is_visible(
        Change("lib/features/settings/settings_screen.dart", hunkless, new)
    )
