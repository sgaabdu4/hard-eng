"""Dart import/export URI-only path rewrites do not mark untouched Flutter widgets visible."""

import difflib
import json
import subprocess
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
    "partial-move-shared-old-uri": (
        "lib/features/settings/settings_screen.dart",
        "import 'src/widgets.dart' show AppSwitch;\n"
        "export 'src/widgets.dart' show LegacySwitch;\n\n" + WIDGET_BODY,
        "import 'core/widgets.dart' show AppSwitch;\n"
        "export 'src/widgets.dart' show LegacySwitch;\n\n" + WIDGET_BODY,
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
        root=tmp_path,
    )
    assert any("ux_reference says N/A" in item for item in pr_problems)

    assert is_visible(Change("tool/theme/preview.dart", rename_patch, new_theme))

    old_swiper = "import 'package:app/src/widgets/swiper.dart';\n" + WIDGET_BODY
    new_swiper = "import 'package:app/core/widgets/swiper.dart';\n" + WIDGET_BODY
    swiper_patch = _patch(old_swiper, new_swiper)
    swiper_root = tmp_path / "swiper"
    (swiper_root / "lib").mkdir(parents=True)
    (swiper_root / "lib/home.dart").write_text(new_swiper)
    import dart_imports

    swiper_calls = 0
    real_strict = dart_imports._reconstruct_strict_old_lines

    def count_swiper(patch: str, new_lines: list[str]) -> list[str] | None:
        nonlocal swiper_calls
        swiper_calls += 1
        return real_strict(patch, new_lines)

    old_swift = "/*\n old note\n */\nstruct Demo {}\n"
    new_swift = "/*\n withAnimation\n */\nstruct Demo {}\n"
    (swiper_root / "Sources").mkdir()
    (swiper_root / "Sources/Demo.swift").write_text(new_swift)
    orig_strict = dart_imports._reconstruct_strict_old_lines
    dart_imports._reconstruct_strict_old_lines = count_swiper
    try:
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
    finally:
        dart_imports._reconstruct_strict_old_lines = orig_strict
    assert motion is None
    assert swiper_calls == 1

    swift_motion = ui_proof.ship_problem(
        swiper_root,
        "a" * 40,
        "UI appearance: unchanged — Swift comment note.",
        [{"filename": "Sources/Demo.swift", "patch": _patch(old_swift, new_swift)}],
        ["Sources/**"],
        f"## ux_reference\n{NO_UX}\n",
        [],
        "main",
    )
    assert swift_motion is not None and "drag, swipe or animation" in swift_motion


def test_ui_evidence_parses_swiper_import_rewrite_once(tmp_path: Path) -> None:
    from types import SimpleNamespace

    import dart_imports
    from test_ui_quality import NO_UX

    old_swiper = "import 'package:app/src/widgets/swiper.dart';\n" + WIDGET_BODY
    new_swiper = "import 'package:app/core/widgets/swiper.dart';\n" + WIDGET_BODY
    swiper_patch = _patch(old_swiper, new_swiper)
    swiper_root = tmp_path / "swiper_evidence"
    (swiper_root / "lib").mkdir(parents=True)
    (swiper_root / "lib/home.dart").write_text(new_swiper)
    subprocess.run(
        ["git", "init", "-b", "main"], cwd=swiper_root, check=True, capture_output=True
    )
    (swiper_root / "features/x").mkdir(parents=True)
    plan_file = swiper_root / "features/x/PLAN.md"
    plan_file.write_text(f"## ux_reference\n{NO_UX}\n")
    swiper_calls = 0
    orig_strict = dart_imports._reconstruct_strict_old_lines

    def count_swiper(patch: str, new_lines: list[str]) -> list[str] | None:
        nonlocal swiper_calls
        swiper_calls += 1
        return orig_strict(patch, new_lines)

    dart_imports._reconstruct_strict_old_lines = count_swiper
    try:
        ui_proof.ui_evidence(
            swiper_root,
            SimpleNamespace(
                body="UI appearance: unchanged — moved swiper widget.",
                head_sha="a" * 40,
                base_ref="main",
            ),
            [{"filename": "lib/home.dart", "patch": swiper_patch}],
            ["lib/**"],
            plan_file,
            lambda _root, _url: "",
        )
    finally:
        dart_imports._reconstruct_strict_old_lines = orig_strict
    assert swiper_calls == 1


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

    comment_new = "/// See 'controls.dart'\n" + WIDGET_BODY
    assert not is_visible(
        Change(
            "lib/features/settings/settings_screen.dart",
            "-/// See 'widgets.dart'\n+/// See 'controls.dart'",
            comment_new,
        )
    )
    block_comment_new = "/* import 'b.dart'; */\n" + WIDGET_BODY
    assert not is_visible(
        Change(
            "lib/features/settings/settings_screen.dart",
            "-/* import 'a.dart'; */\n+/* import 'b.dart'; */",
            block_comment_new,
        )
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
        (
            old_code.replace(
                "const AppSwitch()", "const SelectableText('settings.dart')"
            ),
            old_code.replace(
                "const AppSwitch()", "const SelectableText('preferences.dart')"
            ),
        ),
        (
            old_code.replace(
                "const AppSwitch()",
                "if (showHelp) const Text('settings.dart')",
            ),
            old_code.replace(
                "const AppSwitch()",
                "if (showHelp) const Text('preferences.dart')",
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

    calls = 0
    old_extracted = "import 'package:app/src/app_switch.dart';\n" + WIDGET_BODY
    new_extracted = "import 'package:app/core/app_switch.dart';\nint helper() => 1;\n"
    assert is_visible(
        Change(
            "lib/features/settings/settings_screen.dart",
            _patch(old_extracted, new_extracted),
            new_extracted,
        )
    )
    assert calls == 1


def test_wrapped_copy_theme_defer_and_relative_no_pubspec_open(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delitem(sys.modules, "dart_imports", raising=False)
    old_wrapped = (
        "import 'package:flutter/widgets.dart';\n"
        "class Demo extends StatelessWidget {\n"
        "  @override\n"
        "  Widget build(BuildContext context) => const Text(\n"
        "    'Open settings.dart'\n"
        "    ' now',\n"
        "  );\n"
        "}\n"
    )
    new_wrapped = old_wrapped.replace("'Open settings.dart'", "'Open preferences.dart'")
    theme_calls = 0
    real_theme = ui_proof.is_theme_path

    def count_theme(path: str) -> bool:
        nonlocal theme_calls
        theme_calls += 1
        return real_theme(path)

    monkeypatch.setattr(ui_proof, "is_theme_path", count_theme)
    assert is_visible(
        Change(
            "lib/features/settings/settings_screen.dart",
            _patch(old_wrapped, new_wrapped),
            new_wrapped,
        )
    )
    assert "dart_imports" not in sys.modules
    assert theme_calls == 1

    pubspec_reads = 0

    def count_read(rel: str) -> str | None:
        nonlocal pubspec_reads
        pubspec_reads += 1
        return "name: app\n" if rel == "pubspec.yaml" else None

    old_rel_move = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_rel_move = "import 'shared/app_switch.dart';\n" + WIDGET_BODY
    assert (
        ui_proof.visible_files(
            [
                Change(
                    "lib/features/settings/settings_screen.dart",
                    _patch(old_rel_move, new_rel_move),
                    new_rel_move,
                )
            ],
            tmp_path,
            count_read,
        )
        == []
    )
    assert pubspec_reads == 0


def test_same_package_relative_package_rewrite_and_plan_order(tmp_path: Path) -> None:
    import pr_text
    from test_ui_quality import NO_UX

    rel_path = "lib/features/settings/settings_screen.dart"
    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    same_pkg_patch = _patch(old_rel, new_pkg)
    visible, problem = _evaluate_flutter_change(
        tmp_path / "same_pkg", rel_path, same_pkg_patch, new_pkg
    )
    assert visible == []
    assert problem is None

    rev_patch = _patch(
        new_pkg, "import '../../shared/app_switch.dart';\n" + WIDGET_BODY
    )
    visible_rev, problem_rev = _evaluate_flutter_change(
        tmp_path / "same_pkg_rev",
        rel_path,
        rev_patch,
        "import '../../shared/app_switch.dart';\n" + WIDGET_BODY,
    )
    assert visible_rev == []
    assert problem_rev is None

    escaping_old = "import '../../../other/lib/app_switch.dart';\n" + WIDGET_BODY
    visible_esc, problem_esc = _evaluate_flutter_change(
        tmp_path / "escape_lib",
        rel_path,
        _patch(escaping_old, new_pkg),
        new_pkg,
    )
    assert visible_esc == [rel_path]
    assert problem_esc is not None and "meetsGuideline" in problem_esc

    old_swap = (
        "import 'modern/app_switch.dart' as modern;\n"
        "import 'legacy/app_switch.dart' as legacy;\n" + WIDGET_BODY
    )
    new_swap = (
        "import 'package:app/features/settings/legacy/app_switch.dart' as modern;\n"
        "import 'package:app/features/settings/modern/app_switch.dart' as legacy;\n"
        + WIDGET_BODY
    )
    visible_swap, problem_swap = _evaluate_flutter_change(
        tmp_path / "pkg_prefix_swap", rel_path, _patch(old_swap, new_swap), new_swap
    )
    assert visible_swap == [rel_path]
    assert problem_swap is not None and "meetsGuideline" in problem_swap

    bom_root = tmp_path / "bom_pkg"
    (bom_root / "lib/features/settings").mkdir(parents=True)
    (bom_root / "pubspec.yaml").write_text(
        "\ufeffname: app\ndependencies:\n  flutter:\n    sdk: flutter\n"
    )
    (bom_root / rel_path).write_text(new_pkg)
    _, bom_visible = ui_proof.visible_changes(
        bom_root, [{"filename": rel_path, "patch": same_pkg_patch}], ["lib/**"]
    )
    assert bom_visible == []

    rel_path_b = "lib/features/settings/profile_screen.dart"
    contents = {
        "pubspec.yaml": "name: app\n",
        rel_path: new_pkg,
        rel_path_b: new_pkg,
        "features/x/PLAN.md": f"## ux_reference\n{NO_UX}\n",
    }
    manifest_fetches = 0

    def counting_read(key: str) -> str:
        nonlocal manifest_fetches
        if key == "pubspec.yaml":
            manifest_fetches += 1
        return contents[key]

    pr_problems = pr_text._ui_form_problems(
        [
            {"filename": rel_path, "status": "modified", "patch": same_pkg_patch},
            {"filename": rel_path_b, "status": "modified", "patch": same_pkg_patch},
            {"filename": "features/x/PLAN.md", "status": "modified"},
        ],
        "UI appearance: unchanged — moved widget in same package.",
        ["lib/**"],
        counting_read,
        root=tmp_path,
    )
    assert pr_problems == []
    assert manifest_fetches == 1


def _git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=repo, check=True, capture_output=True, text=True
    ).stdout.strip()


def _init_dart_repo(repo: Path, rel_path: str, initial_text: str) -> tuple[Path, str]:
    (repo / rel_path).parent.mkdir(parents=True)
    (repo / "pubspec.yaml").write_text(
        "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n"
    )
    screen = repo / rel_path
    screen.write_text(initial_text)
    _git(repo, "init", "-b", "main")
    _git(repo, "config", "user.name", "Test")
    _git(repo, "config", "user.email", "test@example.com")
    _git(repo, "add", ".")
    _git(repo, "commit", "-m", "base")
    return screen, _git(repo, "rev-parse", "HEAD")


def test_plan_order_resolves_package_at_commit_and_keeps_hunks(tmp_path: Path) -> None:
    import plan_order

    rel_path = "lib/features/settings/settings_screen.dart"
    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    repo = tmp_path / "repo"
    screen, base = _init_dart_repo(repo, rel_path, new_pkg)
    screen.write_text(old_rel)
    _git(repo, "add", rel_path)
    _git(repo, "commit", "-m", "convert package import to relative")
    (repo / "pubspec.yaml").write_text(
        "name: renamed_app\ndependencies:\n  flutter:\n    sdk: flutter\n"
    )
    _git(repo, "add", "pubspec.yaml")
    _git(repo, "commit", "-m", "rename package")
    commits = plan_order.read_history(repo, base, {rel_path})
    assert len(commits) == 1
    assert plan_order._screen_change(repo, ["lib/**"], commits)(commits[0]) is None
    assert plan_order._test_line("test_foo")(
        plan_order.Touch(
            "M", patch=["@@ -10,0 +11,1 @@ def test_foo():", "+def test_foo():"]
        )
    )


def test_multiline_cond_triple_quote_and_narrow_manifest_reads(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    rel_path = "lib/features/settings/settings_screen.dart"
    old_cond = (
        "import 'dart:io'\n"
        "    if (dart.library.io)\n"
        "        'package:app/src/io/app_switch.dart';\n\n" + WIDGET_BODY
    )
    new_cond = old_cond.replace("/src/io/", "/core/io/")
    assert not is_visible(Change(rel_path, _patch(old_cond, new_cond), new_cond))

    monkeypatch.delitem(sys.modules, "dart_imports", raising=False)
    old_triple = (
        "import 'package:flutter/widgets.dart';\n"
        "class Demo extends StatelessWidget {\n"
        "  @override\n"
        "  Widget build(BuildContext context) => const Text('''\n"
        "import 'package:app/src/a.dart';\n"
        "''');\n"
        "}\n"
    )
    new_triple = old_triple.replace("/src/a.dart", "/core/a.dart")
    assert is_visible(Change(rel_path, _patch(old_triple, new_triple), new_triple))
    assert "dart_imports" not in sys.modules

    reads = 0

    def spy_read(rel: str) -> str | None:
        nonlocal reads
        reads += 1
        return "name: app\n" if rel == "pubspec.yaml" else None

    old_pkg_cond = (
        "import 'package:app/stub.dart' if (dart.library.html) 'web/a.dart';\n"
        + WIDGET_BODY
    )
    new_pkg_cond = old_pkg_cond.replace("'web/a.dart'", "'core/a.dart'")
    assert (
        ui_proof.visible_files(
            [Change(rel_path, _patch(old_pkg_cond, new_pkg_cond), new_pkg_cond)],
            tmp_path,
            spy_read,
        )
        == []
    )
    assert reads == 0

    old_esc = "import '../../../other/lib/a.dart';\n" + WIDGET_BODY
    new_in = "import '../shared/a.dart';\n" + WIDGET_BODY
    assert ui_proof.visible_files(
        [Change(rel_path, _patch(old_esc, new_in), new_in)], tmp_path, spy_read
    ) == [rel_path]
    assert reads == 0

    new_pkg_esc = "import 'package:app/shared/a.dart';\n" + WIDGET_BODY
    assert ui_proof.visible_files(
        [Change(rel_path, _patch(old_esc, new_pkg_esc), new_pkg_esc)],
        tmp_path,
        spy_read,
    ) == [rel_path]
    assert reads == 0


def test_conditional_prefix_swap_quoted_yaml_and_two_commit_move(
    tmp_path: Path,
) -> None:
    import plan_order

    rel_path = "lib/features/settings/settings_screen.dart"
    old_swap = (
        "import 'modern/app_switch.dart' "
        "if (dart.library.html) 'web/app_switch.dart' as modern;\n"
        "import 'legacy/app_switch.dart' as legacy;\n" + WIDGET_BODY
    )
    new_swap = (
        "import 'package:app/features/settings/legacy/app_switch.dart' "
        "if (dart.library.html) 'package:app/features/settings/web/app_switch.dart' as modern;\n"
        "import 'package:app/features/settings/modern/app_switch.dart' as legacy;\n"
        + WIDGET_BODY
    )
    visible_swap, problem_swap = _evaluate_flutter_change(
        tmp_path / "cond_swap", rel_path, _patch(old_swap, new_swap), new_swap
    )
    assert visible_swap == [rel_path]
    assert problem_swap is not None and "meetsGuideline" in problem_swap

    quoted_root = tmp_path / "quoted_yaml"
    (quoted_root / "lib/features/settings").mkdir(parents=True)
    (quoted_root / "pubspec.yaml").write_text(
        '"name": app\ndependencies:\n  flutter:\n    sdk: flutter\n'
    )
    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    (quoted_root / rel_path).write_text(new_pkg)
    _, quoted_vis = ui_proof.visible_changes(
        quoted_root,
        [{"filename": rel_path, "patch": _patch(old_rel, new_pkg)}],
        ["lib/**"],
    )
    assert quoted_vis == []

    repo = tmp_path / "two_moves"
    screen, base = _init_dart_repo(
        repo, rel_path, "import 'v1/app_switch.dart';\n" + WIDGET_BODY
    )
    screen.write_text("import 'v2/app_switch.dart';\n" + WIDGET_BODY)
    _git(repo, "add", rel_path)
    _git(repo, "commit", "-m", "move 1")
    screen.write_text("import 'v3/app_switch.dart';\n" + WIDGET_BODY)
    _git(repo, "add", rel_path)
    _git(repo, "commit", "-m", "move 2")
    commits = plan_order.read_history(repo, base, {rel_path})
    assert len(commits) == 2
    shown = plan_order._screen_change(repo, ["lib/**"], commits)
    assert shown(commits[0]) is None
    assert shown(commits[1]) is None
