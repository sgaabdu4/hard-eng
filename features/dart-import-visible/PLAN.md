# Treat Dart import/export URI-only rewrites as non-visible (#1282)

Status: Complete

## Outcome + scope

When a Flutter refactor moves shared widgets and updates only `import` or `export` URIs in untouched `.dart` files under `lib/`, `ui_proof.is_visible` now returns `False` so `flutter_screens.guideline_problem` and visual shipping checks do not block untouched caller files. Non-goals: changes to Swift/JS visibility rules, renaming a file to a different filename or package, or adding/removing imports, clauses, `part`/`part of` directives, or code.
Journeys: N/A — command-line diff visibility classifier; no product UI or user journey.

## Sources + coverage

Sources: issue #1282, read in full (no comments)
Reviewer: N/A — one issue, read in full
Deliverables: None

- Issue #1282, Dart import/export URI-only rewrites in untouched `lib/` widget files return non-visible so `guideline_problem` passes: In scope — Pure Dart `import`/`export` URI path rewrites in `lib/` widget files are non-visible and pass `guideline_problem`
- Issue #1282, keep `part`/`part of`, changed clauses (`as`/`show`/`hide`/`deferred`/`if`), added/removed directives, filename/package swaps, spoofing in strings/comments, and code edits visible: In scope — Non-URI Dart edits in visible widget/theme files (clauses, `part`/`part of`, single-sided imports, filename or package swaps, code edits, renamed callers, or triple-quoted string spoofing) stay visible
- Issue #1282, reproduction regression test before fix: In scope — `ui_proof.is_visible` marked pure Dart import URI rewrites in `lib/` widgets visible and triggered `guideline_problem`

## Repository context

Owners: `.hooks/dart_imports.py` (new focused owner registered in `pyproject.toml` `known_first_party`: `dart_patch_check` with strict hunk validation returning `None` on headerless/truncated patches to preserve comment fallback, single-pass lazy header tokenization via `native_ui._interp_spans`, token-level body comparison, lazy `pubspec.yaml` owning-package resolution for same-package relative-to-`package:` moves inside `lib/`, partial-move matching over remaining directives, and shared single-reconstruction fallback calling `is_dart_visible` on both sides); `.hooks/native_ui.py` (`dart_import_visible` zero-import directive-context prefilter under `lib/`, staying at 1,000 lines); `.hooks/ui_proof.py` (`Change.renamed`, `Change.read`, `_classify_visible`, `_build_changes` passing `dart_uri_only` once into `ship_problem` motion filtering without affecting Swift comments, keeping original suffix checks, `MERGE_ROUTE`, and bottom lines untouched at 999 lines); `.hooks/plan_order.py` (preserving `@@` hunks in `_commit`, guarding `_test_line` against `@` headers, and passing `read=root` in `_screen_change`); `.hooks/pr_text.py` (`_ui_form_problems` carrying `renamed` and optional `read`); `.hooks/local_ui_proof.py` (passing `read=root`); `tests/test_dart_import_visible.py` (dedicated test file because `tests/test_ui_visible.py` is 990 lines).
Same cause: No prior fix for `#1282`. Searched every caller of `is_visible` across `.hooks/` (`ui_proof.py`, `local_ui_proof.py`, `pr_text.py`, `ship_evidence.py`, `plan_order.py`); all route through `ui_proof.is_visible`, pass `read` for owning-package lookup, and `ui_proof.py` + `ui_needs.py` both pass its `visible` output to `flutter_screens.guideline_problem`, so fixing `ui_proof.is_visible` and preserving `@@` hunk headers in `plan_order._commit` fixes every local check, `plan_order`, `pr-text`, and `ship` path in one place.
Review declined: .hooks/ui_proof.py:134 Adding a name to a wrapped show list in an export barrel can remain invisible :: Source-verified: on develop (`cf7572b92`) before this change, `.hooks/ui_proof.py:134` calls `change_is_visible(patch, text, is_dart_visible)`, which already returns False for a non-widget Dart barrel file; #1282 only exempts Dart import/export URI-only path rewrites from existing visibility triggers and must not mark pure-logic `lib/` barrels visible.
Review declined: .hooks/pr_text.py:732 .hooks/ui_proof.py:943 A PR whose only configured UI-path changes are import rewrites still gets an attachment error when its body has no visual evidence or comparison note :: Source-verified: by Hard Eng design across all languages (`tests/test_shipping_ui_evidence.py`, `tests/test_ui_visible.py:287`), `attachment_urls` intentionally checks `file_names(files, patterns)` so any PR touching `ui_paths` still supplies Before/After attachments or `UI appearance: unchanged — <reason>`; `is_visible=False` unlocks `UI appearance: unchanged` alongside a not-applicable `ux_reference` and skips `guideline_problem`, which is what #1282 asks.
Single source: `.hooks/dart_imports.py::dart_patch_check` is the single Dart import/export URI-rewrite check; `.hooks/native_ui.py::dart_import_visible` is the single zero-import Dart directive prefilter; both reuse `native_ui._interp_spans`, `native_ui._canonical_stream`, `native_ui.is_dart_visible`, and `native_ui.HUNK_HEADER` rather than duplicating Dart lexing.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator assignment of 2026-12-13 ("implement Hard Eng issue `#1282` ... Write and commit a Ready `PLAN.md` (`features/dart-import-visible/PLAN.md`) first, then a failing red-first regression test commit, then the fix commit, then Complete plan.").

## Acceptance + steps

- [x] Logic: Pure Dart `import`/`export` URI path rewrites in `lib/` widget files are non-visible and pass `guideline_problem` (covers same-package `package:`, relative, and relative-to-`package:` moves resolved via `pubspec.yaml`, partial moves alongside an unchanged directive sharing the old URI, theme-path Dart files under `lib/`, wrapped multi-line directives, alphabetically reordered imports across multiple diff hunks, multiline block-comment removal in body alongside URI rewrites, `export` barrel rewrites, preserved `as`/`show`/`hide`/`deferred`/conditional `if` clauses, `plan_order` hunk preservation for single import-only commits, and single-pass motion exemption for accepted Dart URI rewrites like `swiper.dart` while keeping Swift comment motion checks intact) → `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem`, `tests/test_dart_import_visible.py::test_renamed_caller_outside_lib_theme_and_motion_exemption`, `tests/test_dart_import_visible.py::test_same_package_relative_package_rewrite_and_plan_order`
- [x] Logic: Non-URI Dart edits in visible widget/theme files (clauses, `part`/`part of`, single-sided imports, filename or package swaps, code edits, renamed callers, or triple-quoted string spoofing) stay visible (covers cross-package relative-to-`package:` and escaping-`lib/` swaps, swapped `as` prefixes on changed directives, pure import reorders with no URI change, changed `show`/`hide`/`as`/`deferred`/conditional `if`, `import`<->`export` kind swap, `part`/`part of` edits, `library` edits, edited or extracted widget alongside import rewrite with single reconstruction, single-sided added or removed import, different filename or different `package:` swap, `dart:` URI change, renamed callers in `ui_proof` and `pr_text`, Dart theme files outside `lib/`, truncated or hunkless patches with preserved comment-line fallback, triple-quoted string spoofing, and zero `dart_imports` import on ordinary Dart widget edits including `SelectableText('settings.dart')` and `if (showHelp) Text('settings.dart')`) → `tests/test_dart_import_visible.py::test_dart_non_uri_edits_and_spoofing_stay_visible`, `tests/test_dart_import_visible.py::test_renamed_caller_outside_lib_theme_and_motion_exemption`, `tests/test_dart_import_visible.py::test_hunkless_truncated_and_ordinary_dart_edit_behavior`, `tests/test_dart_import_visible.py::test_same_package_relative_package_rewrite_and_plan_order`
- [x] Regression: `ui_proof.is_visible` marked pure Dart import URI rewrites in `lib/` widgets visible and triggered `guideline_problem` (#1282); `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem` fails on `origin/develop` `d99b930fc` before the fix and passes after it

## Baseline + execution

Result: Passed
Evidence: Original base `origin/develop` `d99b930fc`, rebased cleanly onto `origin/develop` `cf7572b92` (`fix/dart-import-visible-1282`); on `cf7572b92`, `.hooks/ui_proof.py` is 963 lines (999 after `#1282`), `.hooks/native_ui.py` is 971 lines (1,000 after `#1282`), and `guideline_problem` lives in `.hooks/flutter_screens.py`.
Execution: Single builder on `fix/dart-import-visible-1282`: commit Ready plan, commit failing red-first tests in `tests/test_dart_import_visible.py`, commit `.hooks/dart_imports.py`, `.hooks/ui_proof.py`, and `pyproject.toml`, update plan to Complete, then run focused pytest, `check --base origin/develop --plan-stage Complete`, `hook_work.py --base origin/develop`, and `challenge --local` until clean.

## Risks + recovery

A too-permissive import parser could treat a real UI change or a swapped widget library as non-visible; we fail closed on any non-unified patch, unparseable directive, non-identical `prefix`/`body`, unmatched directive count, changed clause/metadata, `dart:` change, or filename/package mismatch. Recovery: revert the fix commit in `.hooks/ui_proof.py`, `.hooks/dart_imports.py`, and `pyproject.toml`.

## ux_reference

N/A — command-line visibility classifier; no screen or visual UI changes.

## Verification

Result: Passed
Evidence: Red first (before the fix): all positive cases in `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem` failed with `assert not True` (7 failed, 20 passed on `d99b930fc`). Review round 1 (codex): 15 findings fixed red-first. Review round 2 (codex): 2 findings fixed red-first; closing `challenge --local` passed clean on `d99b930fc`. Rebased cleanly onto `origin/develop` `cf7572b92`, updated `tests/test_dart_import_visible.py` to call `flutter_screens.guideline_problem` and cover `lib/core/theme/widgets.dart`. Post-rebase review round 3 (codex at `604c8261b`): all 9 findings fixed red-first (`3483b3aa8` failed 4 new test groups before the fix): preserved `@@` hunk headers in `plan_order._commit` (guarding `_test_line` against `@`), tightened `native_ui.dart_import_visible` prefilter so `SelectableText('settings.dart')` and `if (showHelp) Text('settings.dart')` never import `dart_imports`, returned `None` from `dart_patch_check` when reconstruction fails to preserve comment-line fallback, resolved same-package relative-to-`package:` moves via lazy `pubspec.yaml` lookup while rejecting escaping-`lib/` and cross-package swaps, narrowed clause-swap overlap check to remaining `removed`/`added` directives, returned final visibility from `dart_patch_check` so widget-extraction edits reconstruct once, classified `motion_changes` once in `_build_changes` excluding only accepted Dart URI rewrites (keeping Swift comment motion intact), and removed `STATIC_VISIBLE`. Every changed file is `<= 1,000` lines (`.hooks/native_ui.py` 1,000, `.hooks/ui_proof.py` 999, `.hooks/dart_imports.py` 572, `.hooks/plan_order.py` 805, `.hooks/pr_text.py` 871, `.hooks/local_ui_proof.py` 478, `tests/test_dart_import_visible.py` 613). Verified with focused pytest, `check --base origin/develop --plan-stage Complete`, `pr-text`, `hook_work.py --base origin/develop`, and closing `challenge --local`.
E2E: N/A — CLI diff classifier with no product user journey; tests run `ui_proof.is_visible`, `ui_proof.visible_changes`, and `flutter_screens.guideline_problem` directly on Flutter fixtures.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added or changed.
Retro: Escaped bug on develop (#1282): `ui_proof.is_visible` had tests for Dart comments and UI symbols, but never tested pure Dart `import`/`export` URI rewrites in `lib/` widget or theme files, so `is_dart_visible` and `is_theme_path` marked untouched caller files visible and triggered `guideline_problem`. Added dedicated owner `.hooks/dart_imports.py` reusing `native_ui`'s diff reconstruction and Dart comment/string scanner, guarded by `tests/test_dart_import_visible.py`.

Delivery target: Merge
Delivery: Pending — required remote proof.
