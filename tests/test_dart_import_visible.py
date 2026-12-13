"""Dart import/export URI-only path rewrites do not mark untouched Flutter widgets visible."""

import difflib
import json
import sys
from pathlib import Path

import flutter_screens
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
        "import 'package:app/features/e.dart';\n"
        "import 'package:app/features/f.dart';\n"
        "import 'package:app/features/g.dart';\n"
        "import 'package:app/features/h.dart';\n"
        "import 'package:app/src/shared/widgets/app_switch.dart'; // old path\n\n"
        + WIDGET_BODY,
        "import 'package:flutter/widgets.dart';\n"
        "import 'package:app/core/widgets/app_switch.dart';\n"
        "import 'package:app/features/a.dart';\n"
        "import 'package:app/features/b.dart';\n"
        "import 'package:app/features/c.dart';\n"
        "import 'package:app/features/d.dart';\n"
        "import 'package:app/features/e.dart';\n"
        "import 'package:app/features/f.dart';\n"
        "import 'package:app/features/g.dart';\n"
        "import 'package:app/features/h.dart';\n\n" + WIDGET_BODY,
    ),
    "multiline-comment-removed-in-body": (
        "lib/features/settings/settings_screen.dart",
        "import 'package:app/src/shared/widgets/app_switch.dart';\n\n"
        + WIDGET_BODY.replace(
            "=> const AppSwitch();",
            "=> /*\n    temporary note\n  */ const AppSwitch();",
        ),
        "import 'package:app/core/widgets/app_switch.dart';\n\n" + WIDGET_BODY,
    ),
    "export-barrel-move": (
        "lib/core/theme/widgets.dart",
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
    "relative-to-package-cross-pkg": (
        "import '../shared/app_switch.dart';\n" + WIDGET_BODY,
        "import 'package:design_system/widgets/app_switch.dart';\n" + WIDGET_BODY,
    ),
    "swapped-as-prefixes-existing-uris": (
        "import 'modern/app_switch.dart' as modern;\n"
        "import 'legacy/app_switch.dart' as legacy;\n" + WIDGET_BODY,
        "import 'legacy/app_switch.dart' as modern;\n"
        "import 'modern/app_switch.dart' as legacy;\n" + WIDGET_BODY,
    ),
    "pure-import-reorder-no-uri-change": (
        "import 'package:app/b.dart';\nimport 'package:app/a.dart';\n" + WIDGET_BODY,
        "import 'package:app/a.dart';\nimport 'package:app/b.dart';\n" + WIDGET_BODY,
    ),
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
        "import 'package:app/src/app_switch.dart';\n/*\nfinal extra = 1;\n*/\n"
        + WIDGET_BODY,
        "import 'package:app/core/app_switch.dart';\nfinal extra = 1;\n" + WIDGET_BODY,
    ),
}


def _evaluate_flutter_change(
    tmp_path: Path,
    rel_path: str,
    patch: str,
    new_text: str,
    extra_item: dict[str, object] | None = None,
) -> tuple[list[str], str | None]:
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
    target.write_text(new_text)
    item: dict[str, object] = {"filename": rel_path, "patch": patch}
    if extra_item:
        item.update(extra_item)
    _, visible = ui_proof.visible_changes(root, [item], ["lib/**"])
    return visible, flutter_screens.guideline_problem(root, visible)


@pytest.mark.parametrize(
    ("case_name", "rel_path", "old", "new"),
    [(name, *vals) for name, vals in NON_VISIBLE_CASES.items()],
    ids=NON_VISIBLE_CASES,
)
def test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem(
    tmp_path: Path, case_name: str, rel_path: str, old: str, new: str
) -> None:
    patch = _patch(old, new)
    if case_name == "reordered-across-hunks-with-comment":
        assert patch.count("@@ ") >= 2
    assert not is_visible(Change(rel_path, patch, new))
    visible, problem = _evaluate_flutter_change(tmp_path, rel_path, patch, new)
    assert visible == []
    assert problem is None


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
    visible, problem = _evaluate_flutter_change(tmp_path, rel_path, patch, new)
    assert visible == [rel_path]
    assert problem is not None and "meetsGuideline" in problem


def test_renamed_caller_outside_lib_theme_and_motion_exemption(tmp_path: Path) -> None:
    import pr_text
    from test_ui_quality import NO_UX

    old_theme = (
        "import 'app_switch.dart';\n"
        "import 'package:app/src/theme/colors.dart';\n" + WIDGET_BODY
    )
    new_theme = (
        "import 'app_switch.dart';\n"
        "import 'package:app/core/theme/colors.dart';\n" + WIDGET_BODY
    )
    rename_patch = _patch(old_theme, new_theme)
    moved_path = "lib/modern/settings_screen.dart"
    visible, problem = _evaluate_flutter_change(
        tmp_path / "renamed",
        moved_path,
        rename_patch,
        new_theme,
        {"status": "renamed", "previous_filename": "lib/classic/settings_screen.dart"},
    )
    assert visible == [moved_path]
    assert problem is not None and "meetsGuideline" in problem

    contents = {
        moved_path: new_theme,
        "features/x/PLAN.md": f"## ux_reference\n{NO_UX}\n",
    }
    pr_problems = pr_text._ui_form_problems(
        [
            {
                "filename": moved_path,
                "status": "renamed",
                "previous_filename": "lib/classic/settings_screen.dart",
                "patch": rename_patch,
            },
            {"filename": "features/x/PLAN.md", "status": "modified"},
        ],
        "UI appearance: unchanged — moved screen.",
        ["lib/**"],
        contents.__getitem__,
    )
    assert any("ux_reference says N/A" in item for item in pr_problems)

    assert is_visible(Change("tool/theme/preview.dart", rename_patch, new_theme))

    old_swiper = "import 'package:app/src/widgets/swiper.dart';\n" + WIDGET_BODY
    new_swiper = "import 'package:app/core/widgets/swiper.dart';\n" + WIDGET_BODY
    swiper_patch = _patch(old_swiper, new_swiper)
    swiper_root = tmp_path / "swiper"
    (swiper_root / "lib").mkdir(parents=True)
    (swiper_root / "lib/home.dart").write_text(new_swiper)
    motion = ui_proof.ship_problem(
        swiper_root,
        "a" * 40,
        "UI appearance: unchanged — moved swiper widget.",
        [{"filename": "lib/home.dart", "patch": swiper_patch}],
        ["lib/**"],
        f"## ux_reference\n{NO_UX}\n",
        [],
        "main",
    )
    assert motion is None


def test_hunkless_truncated_and_ordinary_dart_edit_behavior(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    new = "import 'package:app/core/widgets/app_switch.dart';\n\n" + WIDGET_BODY
    hunkless = (
        "-import 'package:app/src/shared/widgets/app_switch.dart';\n"
        "+import 'package:app/core/widgets/app_switch.dart';"
    )
    assert is_visible(
        Change("lib/features/settings/settings_screen.dart", hunkless, new)
    )

    edited_new = new.replace("const AppSwitch()", "const AppSwitch(enabled: false)")
    truncated_hunk = (
        "@@ -1,8 +1,8 @@\n"
        "-import 'package:app/src/shared/widgets/app_switch.dart';\n"
        "+import 'package:app/core/widgets/app_switch.dart';"
    )
    assert is_visible(
        Change("lib/features/settings/settings_screen.dart", truncated_hunk, edited_new)
    )

    monkeypatch.delitem(sys.modules, "dart_imports", raising=False)
    old_code = "import 'package:flutter/widgets.dart';\n" + WIDGET_BODY
    for old_text, new_text in (
        (old_code, old_code.replace("const AppSwitch()", "const Text('Hello')")),
        (
            old_code.replace(
                "const AppSwitch()", "const Text('An important update is ready')"
            ),
            old_code.replace(
                "const AppSwitch()",
                "const Text('An important security update is ready')",
            ),
        ),
    ):
        assert is_visible(
            Change(
                "lib/features/settings/settings_screen.dart",
                _patch(old_text, new_text),
                new_text,
            )
        )
        assert "dart_imports" not in sys.modules

    import dart_imports

    calls = 0
    real_strict = dart_imports._reconstruct_strict_old_lines
    real_native = native_ui._reconstruct_old_lines

    def count_strict(patch: str, new_lines: list[str]) -> list[str] | None:
        nonlocal calls
        calls += 1
        return real_strict(patch, new_lines)

    def count_native(patch: str, new_lines: list[str]) -> list[str] | None:
        nonlocal calls
        calls += 1
        return real_native(patch, new_lines)

    monkeypatch.setattr(dart_imports, "_reconstruct_strict_old_lines", count_strict)
    monkeypatch.setattr(native_ui, "_reconstruct_old_lines", count_native)
    old_both, new_both = VISIBLE_CASES["widget-edit-alongside-import"]
    assert is_visible(
        Change(
            "lib/features/settings/settings_screen.dart",
            _patch(old_both, new_both),
            new_both,
        )
    )
    assert calls == 1
