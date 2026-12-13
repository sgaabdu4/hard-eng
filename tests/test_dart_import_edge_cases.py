"""Regression tests for Dart header scanning, YAML manifest worker, and plan_order history."""

from pathlib import Path
from typing import Self, SupportsIndex, override

import pytest
import ui_proof
from test_dart_import_visible import WIDGET_BODY, _git, _init_dart_repo, _patch
from ui_proof import Change, is_visible

REL = "lib/features/settings/settings_screen.dart"


def test_nested_comment_multiline_if_and_disjoint_basename_no_manifest_read(
    tmp_path: Path,
) -> None:
    old_nested = (
        "/* outer /* inner */ final map = {'a': 1}; */\n"
        "import 'package:app/src/app_switch.dart';\n" + WIDGET_BODY
    )
    new_nested = old_nested.replace("/src/", "/core/")
    assert not is_visible(Change(REL, _patch(old_nested, new_nested), new_nested))

    old_multiline_if = (
        "import 'dart:io'\n"
        "    if (\n"
        "      // platform check\n"
        "      dart.library.io)\n"
        "        'package:app/src/io/app_switch.dart';\n\n" + WIDGET_BODY
    )
    new_multiline_if = old_multiline_if.replace("/src/io/", "/core/io/")
    assert not is_visible(
        Change(REL, _patch(old_multiline_if, new_multiline_if), new_multiline_if)
    )

    reads = 0

    def spy_read(rel: str) -> str | None:
        nonlocal reads
        reads += 1
        return "name: app\n" if rel == "pubspec.yaml" else None

    old_disjoint = (
        "import 'src/app_switch.dart';\n"
        "import 'package:app/src/app_header.dart';\n" + WIDGET_BODY
    )
    new_disjoint = (
        "import 'core/app_switch.dart';\n"
        "import 'package:app/core/app_header.dart';\n" + WIDGET_BODY
    )
    assert (
        ui_proof.visible_files(
            [Change(REL, _patch(old_disjoint, new_disjoint), new_disjoint)],
            tmp_path,
            spy_read,
        )
        == []
    )
    assert reads == 0


def test_yaml_worker_fallback_and_pr_text_repo_root(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import dart_pubspec
    import pr_text
    from test_ui_quality import NO_UX

    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    same_patch = _patch(old_rel, new_pkg)

    seen_roots: list[Path] = []
    real_safe_yaml = dart_pubspec._safe_import_yaml

    def spy_safe_yaml(root: Path) -> object:
        seen_roots.append(root)
        return real_safe_yaml(root)

    monkeypatch.setattr(dart_pubspec, "_safe_import_yaml", spy_safe_yaml)
    fake_root = tmp_path / "pr_root"
    fake_root.mkdir()
    contents = {
        "pubspec.yaml": "name: app\n",
        REL: new_pkg,
        "features/x/PLAN.md": f"## ux_reference\n{NO_UX}\n",
    }
    assert (
        pr_text._ui_form_problems(
            [
                {"filename": REL, "status": "modified", "patch": same_patch},
                {"filename": "features/x/PLAN.md", "status": "modified"},
            ],
            "UI appearance: unchanged — moved widget.",
            ["lib/**"],
            contents.__getitem__,
            root=fake_root,
        )
        == []
    )
    assert seen_roots == [fake_root]

    def no_yaml(_root: Path) -> None:
        return None

    monkeypatch.setattr(dart_pubspec, "_safe_import_yaml", no_yaml)
    folded_root = tmp_path / "folded_yaml"
    (folded_root / "lib/features/settings").mkdir(parents=True)
    (folded_root / "pubspec.yaml").write_text(
        "name: >-\n  app\ndependencies:\n  flutter:\n    sdk: flutter\n"
    )
    (folded_root / REL).write_text(new_pkg)
    _, folded_vis = ui_proof.visible_changes(
        folded_root, [{"filename": REL, "patch": same_patch}], ["lib/**"]
    )
    assert folded_vis == []


def test_plan_order_reuses_history_without_cat_file_and_keeps_swift_behavior(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_order

    held_calls = 0
    real_held = plan_order._held

    def count_held(root: Path, point: str, name: str) -> str | None:
        nonlocal held_calls
        held_calls += 1
        return real_held(root, point, name)

    monkeypatch.setattr(plan_order, "_held", count_held)
    repo = tmp_path / "comment_and_two_moves"
    screen, base = _init_dart_repo(repo, REL, "// old\n" + WIDGET_BODY)
    screen.write_text("// new\n" + WIDGET_BODY)
    _git(repo, "add", REL)
    _git(repo, "commit", "-m", "comment edit")
    screen.write_text("import 'v1/app_switch.dart';\n" + WIDGET_BODY)
    _git(repo, "add", REL)
    _git(repo, "commit", "-m", "add import")
    base2 = _git(repo, "rev-parse", "HEAD")
    screen.write_text("import 'v2/app_switch.dart';\n" + WIDGET_BODY)
    _git(repo, "add", REL)
    _git(repo, "commit", "-m", "move 1")
    screen.write_text("import 'v3/app_switch.dart';\n" + WIDGET_BODY)
    _git(repo, "add", REL)
    _git(repo, "commit", "-m", "move 2")

    comment_commits = plan_order.read_history(repo, base, {REL})
    assert (
        plan_order._screen_change(repo, ["lib/**"], comment_commits)(comment_commits[0])
        is None
    )
    move_commits = plan_order.read_history(repo, base2, {REL})
    shown = plan_order._screen_change(repo, ["lib/**"], move_commits)
    assert shown(move_commits[0]) is None
    assert shown(move_commits[1]) is None
    assert held_calls == 0

    swift_repo = tmp_path / "swift_model_then_view"
    swift_file, swift_base = _init_dart_repo(
        swift_repo, "Sources/Model.swift", "struct Model {}\n"
    )
    swift_file.write_text("struct Model { let x = 1 }\n")
    _git(swift_repo, "add", "Sources/Model.swift")
    _git(swift_repo, "commit", "-m", "edit model")
    swift_file.write_text(
        "import SwiftUI\nstruct Model { let x = 1 }\n"
        'struct Panel: View { var body: some View { Text("Hi") } }\n'
    )
    _git(swift_repo, "add", "Sources/Model.swift")
    _git(swift_repo, "commit", "-m", "add view")
    swift_commits = plan_order.read_history(
        swift_repo, swift_base, {"Sources/Model.swift"}
    )
    assert (
        plan_order._screen_change(swift_repo, ["Sources/**"], swift_commits)(
            swift_commits[0]
        )
        == "Sources/Model.swift"
    )


def test_closing_cond_line_disjoint_cond_slots_and_single_comment_recon(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import native_ui
    import plan_order

    old_closing = (
        "import 'dart:io'\n"
        "    if (\n"
        "      // platform comment\n"
        "      dart.library.io\n"
        "    ) 'src/native/app_switch.dart';\n\n" + WIDGET_BODY
    )
    new_closing = old_closing.replace("'src/native/", "'core/native/")
    assert not is_visible(Change(REL, _patch(old_closing, new_closing), new_closing))

    reads = 0

    def spy_read(rel: str) -> str | None:
        nonlocal reads
        reads += 1
        return "name: app\n" if rel == "pubspec.yaml" else None

    old_same_base = (
        "import 'local/old/app_switch.dart' "
        "if (dart.library.html) 'package:app/web/old/app_switch.dart';\n" + WIDGET_BODY
    )
    new_same_base = (
        "import 'local/new/app_switch.dart' "
        "if (dart.library.html) 'package:app/web/new/app_switch.dart';\n" + WIDGET_BODY
    )
    assert (
        ui_proof.visible_files(
            [Change(REL, _patch(old_same_base, new_same_base), new_same_base)],
            tmp_path,
            spy_read,
        )
        == []
    )
    assert reads == 0

    recon_calls = 0
    real_recon = native_ui._reconstruct_old_lines

    def count_recon(patch: str, new_lines: list[str]) -> list[str] | None:
        nonlocal recon_calls
        recon_calls += 1
        return real_recon(patch, new_lines)

    monkeypatch.setattr(native_ui, "_reconstruct_old_lines", count_recon)
    repo = tmp_path / "single_comment"
    screen, base = _init_dart_repo(repo, REL, "// old\n" + WIDGET_BODY)
    screen.write_text("// new\n" + WIDGET_BODY)
    _git(repo, "add", REL)
    _git(repo, "commit", "-m", "comment only")
    commits = plan_order.read_history(repo, base, {REL})
    assert plan_order._screen_change(repo, ["lib/**"], commits)(commits[0]) is None
    assert recon_calls == 1


def _assert_deleted_screen_history(repo: Path, old_src: str, new_src: str) -> None:
    import plan_order

    screen, base = _init_dart_repo(repo, REL, old_src)
    screen.write_text(new_src)
    _git(repo, "add", REL)
    _git(repo, "commit", "-m", "import move before delete")
    _git(repo, "rm", REL)
    _git(repo, "commit", "-m", "delete screen")
    commits = plan_order.read_history(repo, base, {REL})
    assert len(commits) == 2
    shown = plan_order._screen_change(repo, ["lib/**"], commits)
    assert shown(commits[0]) is None
    assert shown(commits[1]) == REL


def _spy_pubspec_parses(monkeypatch: pytest.MonkeyPatch) -> list[int]:
    import dart_pubspec

    calls = [0]
    real_parse = dart_pubspec.parse_pubspec_name

    def count_parse(root: Path, text: str) -> str | None:
        calls[0] += 1
        return real_parse(root, text)

    monkeypatch.setattr(dart_pubspec, "parse_pubspec_name", count_parse)
    return calls


def test_deleted_screen_history_and_single_manifest_parse(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_text
    from test_ui_quality import NO_UX

    _assert_deleted_screen_history(
        tmp_path / "later_deleted",
        "import 'v1/app_switch.dart';\n" + WIDGET_BODY,
        "import 'v2/app_switch.dart';\n" + WIDGET_BODY,
    )

    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    same_patch = _patch(old_rel, new_pkg)
    parse_calls = _spy_pubspec_parses(monkeypatch)
    rel_b = "lib/features/settings/profile_screen.dart"
    contents = {
        "pubspec.yaml": "name: app\n",
        REL: new_pkg,
        rel_b: new_pkg,
        "features/x/PLAN.md": f"## ux_reference\n{NO_UX}\n",
    }
    assert (
        pr_text._ui_form_problems(
            [
                {"filename": REL, "status": "modified", "patch": same_patch},
                {"filename": rel_b, "status": "modified", "patch": same_patch},
                {"filename": "features/x/PLAN.md", "status": "modified"},
            ],
            "UI appearance: unchanged — moved widget.",
            ["lib/**"],
            contents.__getitem__,
            root=tmp_path,
        )
        == []
    )
    assert parse_calls[0] == 1


def test_gitlab_mr_text_passes_repo_root(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import gitlab_ship
    import pr_text
    import shipping

    seen_gitlab_roots: list[Path | None] = []

    def spy_form(*_args: object, **kwargs: object) -> list[str]:
        root_arg = kwargs.get("root")
        seen_gitlab_roots.append(root_arg if isinstance(root_arg, Path) else None)
        return []

    def fake_policy(_root: Path, required: bool = False) -> dict[str, object]:
        del required
        return {"base": "main", "ui_paths": ["lib/**"]}

    def fake_body(_body: str) -> list[str]:
        return []

    monkeypatch.setattr(pr_text, "_ui_form_problems", spy_form)
    monkeypatch.setattr(gitlab_ship, "load_policy", fake_policy)
    monkeypatch.setattr(pr_text, "body_problems", fake_body)
    pull = shipping._PullRequest(
        state="open",
        draft=False,
        head_ref="feat/x",
        head_sha="a" * 40,
        head_repository="g/r",
        base_ref="main",
        base_repository="g/r",
        body="UI appearance: unchanged — move.",
        mergeable=True,
        mergeable_state="clean",
        merged=False,
        merged_at=None,
        merge_commit_sha=None,
        commits=1,
        rebaseable=True,
        base_sha="b" * 40,
    )
    gitlab_ship.gitlab_mr_text_problem(
        pull, tmp_path, "gitlab.example", "g/r", 1, files=[]
    )
    assert seen_gitlab_roots == [tmp_path]


def test_deleted_screen_markdown_divider_and_nested_lib_swap(tmp_path: Path) -> None:
    old_doc = "/*\n---\nSection\n*/\nimport 'v1/app_switch.dart';\n" + WIDGET_BODY
    _assert_deleted_screen_history(
        tmp_path / "divider_deleted", old_doc, old_doc.replace("'v1/", "'v2/")
    )

    nested_root = tmp_path / "nested_lib"
    nested_root.mkdir()
    nested_rel = "lib/editor/lib/editor_screen.dart"
    (nested_root / "pubspec.yaml").write_text("name: app\n")
    old_nested_swap = (
        "import 'native/app_switch.dart' "
        "if (dart.library.html) 'package:app/editor/lib/web/app_switch.dart';\n"
        + WIDGET_BODY
    )
    new_nested_swap = (
        "import 'web/app_switch.dart' "
        "if (dart.library.html) 'package:app/editor/lib/native/app_switch.dart';\n"
        + WIDGET_BODY
    )
    nested_file = nested_root / nested_rel
    nested_file.parent.mkdir(parents=True, exist_ok=True)
    nested_file.write_text(new_nested_swap)
    swap_patch = _patch(old_nested_swap, new_nested_swap)
    _, vis_nested = ui_proof.visible_changes(
        nested_root,
        [{"filename": nested_rel, "status": "modified", "patch": swap_patch}],
        ["lib/**"],
    )
    assert vis_nested == [nested_rel]
    assert is_visible(Change(nested_rel, swap_patch, new_nested_swap))


def test_prefixed_same_basename_skips_manifest_and_plan_order_short_circuits(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plan_order

    parse_calls = _spy_pubspec_parses(monkeypatch)

    pref_root = tmp_path / "prefixed"
    pref_root.mkdir()
    (pref_root / "pubspec.yaml").write_text("name: app\n")
    old_pref = (
        "import 'local/old/app_switch.dart' as local_sw;\n"
        "import 'package:app/web/old/app_switch.dart' as web_sw;\n" + WIDGET_BODY
    )
    new_pref = (
        "import 'local/new/app_switch.dart' as local_sw;\n"
        "import 'package:app/web/new/app_switch.dart' as web_sw;\n" + WIDGET_BODY
    )
    pref_file = pref_root / REL
    pref_file.parent.mkdir(parents=True, exist_ok=True)
    pref_file.write_text(new_pref)
    _, vis_pref = ui_proof.visible_changes(
        pref_root,
        [{"filename": REL, "status": "modified", "patch": _patch(old_pref, new_pref)}],
        ["lib/**"],
    )
    assert vis_pref == []
    assert parse_calls[0] == 0

    old_cross_swap = (
        "import 'native/app_switch.dart' as local_sw;\n"
        "import 'package:app/features/settings/web/app_switch.dart' as web_sw;\n"
        + WIDGET_BODY
    )
    new_cross_swap = (
        "import 'web/app_switch.dart' as local_sw;\n"
        "import 'package:app/features/settings/native/app_switch.dart' as web_sw;\n"
        + WIDGET_BODY
    )
    pref_file.write_text(new_cross_swap)
    _, vis_cross = ui_proof.visible_changes(
        pref_root,
        [
            {
                "filename": REL,
                "status": "modified",
                "patch": _patch(old_cross_swap, new_cross_swap),
            }
        ],
        ["lib/**"],
    )
    assert vis_cross == [REL]
    assert parse_calls[0] == 1

    repo = tmp_path / "plan_order_short_circuit"
    rel_a, rel_b = "lib/a_screen.dart", "lib/b_screen.dart"
    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    other_pkg = "import 'package:other/shared/app_switch.dart';\n" + WIDGET_BODY
    same_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    screen_a, _ = _init_dart_repo(repo, rel_a, old_rel)
    screen_b = repo / rel_b
    screen_b.write_text(old_rel)
    _git(repo, "add", rel_b)
    _git(repo, "commit", "--amend", "--no-edit")
    base = _git(repo, "rev-parse", "HEAD")
    screen_a.write_text(other_pkg)
    screen_b.write_text(same_pkg)
    _git(repo, "add", rel_a, rel_b)
    _git(repo, "commit", "-m", "cross-package swap in first screen")
    opened_screens: list[str] = []
    real_hist = plan_order._dart_history_texts

    def spy_hist(
        root: Path, commits: list[plan_order.Commit], name: str
    ) -> dict[str, str | None]:
        opened_screens.append(name)
        return real_hist(root, commits, name)

    monkeypatch.setattr(plan_order, "_dart_history_texts", spy_hist)
    commits = plan_order.read_history(repo, base, {rel_a, rel_b})
    assert plan_order._screen_change(repo, ["lib/**"], commits)(commits[0]) == rel_a
    assert opened_screens == [rel_a]


def test_direct_is_visible_innermost_wave_and_single_rel_resolve(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import inspect

    import dart_imports
    import flutter_screens

    repo = tmp_path / "direct_visible"
    repo.mkdir()
    (repo / "pubspec.yaml").write_text("name: app\n")
    old_rel = "import 'widgets/app_switch.dart';\n" + WIDGET_BODY
    new_pkg = "import 'package:app/shared/app_switch.dart';\n" + WIDGET_BODY
    assert not is_visible(Change(REL, _patch(old_rel, new_pkg), new_pkg), repo)
    assert (
        inspect.signature(ui_proof.visible_files).parameters["root"].default
        is inspect.Parameter.empty
    )
    assert (
        inspect.signature(flutter_screens.resolve_dart_pending)
        .parameters["root"]
        .default
        is inspect.Parameter.empty
    )
    assert "packages" not in inspect.signature(dart_imports.dart_patch_check).parameters

    fetched: list[str] = []
    nested_manifests = {
        "lib/editor/pubspec.yaml": "name: editor\n",
        "pubspec.yaml": "name: app\n",
    }

    def spy_fetch(rel: str) -> str | None:
        fetched.append(rel)
        return nested_manifests.get(rel)

    nested_rel = "lib/editor/lib/editor_screen.dart"
    new_editor_pkg = "import 'package:editor/shared/app_switch.dart';\n" + WIDGET_BODY
    assert (
        ui_proof.visible_files(
            [Change(nested_rel, _patch(old_rel, new_editor_pkg), new_editor_pkg)],
            repo,
            spy_fetch,
        )
        == []
    )
    assert fetched == ["lib/editor/pubspec.yaml"]

    resolve_calls = 0
    real_resolve = dart_imports._resolve_relative_in_lib

    def count_resolve(uri: str, base_dirs: tuple[str, ...]) -> str | None:
        nonlocal resolve_calls
        resolve_calls += 1
        return real_resolve(uri, base_dirs)

    monkeypatch.setattr(dart_imports, "_resolve_relative_in_lib", count_resolve)
    new_rel = "import 'shared/app_switch.dart';\n" + WIDGET_BODY
    assert not is_visible(Change(REL, _patch(old_rel, new_rel), new_rel))
    assert resolve_calls == 4


class _PrefixGuard(str):
    stop_after: int

    def __new__(cls, text: str, stop_after: int) -> Self:
        obj = super().__new__(cls, text)
        obj.stop_after = stop_after
        return obj

    def _guard(self, pos: int) -> None:
        if pos > self.stop_after:
            raise AssertionError(f"scanned past index {self.stop_after}: {pos}")

    @override
    def __getitem__(self, key: SupportsIndex | slice, /) -> str:
        if isinstance(key, slice):
            if key.start is not None:
                self._guard(int(key.start))
            return super().__getitem__(key)
        self._guard(int(key))
        return super().__getitem__(key)

    @override
    def find(
        self,
        sub: str,
        start: SupportsIndex | None = None,
        end: SupportsIndex | None = None,
        /,
    ) -> int:
        if start is not None:
            self._guard(int(start))
        return super().find(sub, start, end)

    @override
    def startswith(
        self,
        prefix: str | tuple[str, ...],
        start: SupportsIndex | None = None,
        end: SupportsIndex | None = None,
        /,
    ) -> bool:
        if start is not None:
            self._guard(int(start))
        return super().startswith(prefix, start, end)


def test_no_manifest_cache_root_required_and_header_stops_early() -> None:
    import inspect
    import sys

    import flutter_screens
    import pr_text

    assert not hasattr(flutter_screens, "manifest_name_reader")
    assert (
        inspect.signature(pr_text._ui_form_problems).parameters["root"].default
        is inspect.Parameter.empty
    )

    padding = "\n".join(f"  final line{i} = {i};" for i in range(400))
    old_tail = (
        "import 'package:flutter/material.dart';\n"
        "class TailWidget extends StatelessWidget {\n"
        f"{padding}\n"
        "  final label =\n"
        "      'Open '\n"
        "      'old_settings.dart';\n"
        "  Widget build(BuildContext context) => Text(label);\n"
        "}\n"
    )
    new_tail = old_tail.replace("'old_settings.dart'", "'new_settings.dart'")
    sys.modules.pop("dart_imports", None)
    assert is_visible(Change(REL, _patch(old_tail, new_tail), new_tail))
    assert "dart_imports" not in sys.modules
    assert not flutter_screens._in_dart_header(
        _PrefixGuard(new_tail, new_tail.index("{")), 404
    )

    help_text = "const help = '''\nimport 'a.dart';\n" + padding + "\n''';\n"
    assert not flutter_screens._in_dart_header(
        _PrefixGuard(help_text, help_text.index("\n") + 1), 1
    )
    assert flutter_screens._in_dart_header(
        "// license\n/* outer /* inner */\n*/\n@Deprecated('''\nold\n''')\nimport 'a.dart';\n",
        6,
    )
    assert not flutter_screens._in_dart_header("/* comment\nimport 'a.dart';\n*/\n", 1)
    assert not flutter_screens._in_dart_header("import 'a.dart';\n", 5)
