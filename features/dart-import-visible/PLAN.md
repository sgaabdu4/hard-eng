# Treat Dart import/export URI-only rewrites as non-visible (#1282)

Status: Complete

## Outcome + scope

When a Flutter refactor moves shared widgets and updates only `import` or `export` URIs in untouched `.dart` files under `lib/`, `ui_proof.is_visible` now returns `False` so `native_ui.guideline_problem` and visual shipping checks do not block untouched caller files. Non-goals: changes to Swift/JS visibility rules, renaming a file to a different filename or package, or adding/removing imports, clauses, `part`/`part of` directives, or code.
Journeys: N/A — command-line diff visibility classifier; no product UI or user journey.

## Sources + coverage

Sources: issue #1282, read in full (no comments)
Reviewer: N/A — one issue, read in full
Deliverables: None

- Issue #1282, Dart import/export URI-only rewrites in untouched `lib/` widget files return non-visible so `guideline_problem` passes: In scope — Pure Dart `import`/`export` URI path rewrites in `lib/` widget files are non-visible and pass `guideline_problem`
- Issue #1282, keep `part`/`part of`, changed clauses (`as`/`show`/`hide`/`deferred`/`if`), added/removed directives, filename/package swaps, spoofing in strings/comments, and code edits visible: In scope — Non-URI Dart edits (clauses, `part`/`part of`, single-sided imports, filename or package swaps, code edits, or triple-quoted string spoofing) stay visible
- Issue #1282, reproduction regression test before fix: In scope — `ui_proof.is_visible` marked pure Dart import URI rewrites in `lib/` widgets visible and triggered `guideline_problem`

## Repository context

Owners: `.hooks/dart_imports.py` (new focused owner registered in `pyproject.toml` `known_first_party`: `is_dart_import_only_patch` reusing `native_ui._reconstruct_old_lines`, `native_ui._interp_spans`, and `native_ui._canonical_code` while keeping `.hooks/native_ui.py` at its 1,000-line cap); `.hooks/ui_proof.py` (`is_visible`, lazy-importing `is_dart_import_only_patch` for `.dart` files under `lib/` without touching `MERGE_ROUTE` or bottom lines, staying under 1,000 lines); `tests/test_dart_import_visible.py` (dedicated test file because `tests/test_ui_visible.py` is 990 lines).
Same cause: No prior fix for `#1282`. Searched every caller of `is_visible` across `.hooks/` (`ui_proof.py`, `local_ui_proof.py`, `pr_text.py`, `ship_evidence.py`, `plan_order.py`); all route through `ui_proof.is_visible`, and `ui_proof.py` + `ui_needs.py` both pass its `visible` output to `native_ui.guideline_problem`, so fixing `ui_proof.is_visible` fixes every local check, `pr-text`, and `ship` path in one place. `plan_order.py` passes `text=None` and stays fail-closed.
Single source: `.hooks/dart_imports.py::is_dart_import_only_patch` is the single Dart import/export URI-rewrite check; it reuses `native_ui._reconstruct_old_lines`, `_interp_spans`, and `_canonical_code` rather than duplicating unified-diff reconstruction or Dart comment/string lexing.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator assignment of 2026-12-13 ("implement Hard Eng issue `#1282` ... Write and commit a Ready `PLAN.md` (`features/dart-import-visible/PLAN.md`) first, then a failing red-first regression test commit, then the fix commit, then Complete plan.").

## Acceptance + steps

- [x] Logic: Pure Dart `import`/`export` URI path rewrites in `lib/` widget files are non-visible and pass `guideline_problem` (covers `package:` and relative directory moves, relative-to-`package:` moves, theme-path Dart files, wrapped multi-line directives, alphabetically reordered imports across hunks, `export` barrel rewrites, preserved `as`/`show`/`hide`/`deferred`/conditional `if` clauses, and comment/blank-line edits alongside URI rewrites) → `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem`
- [x] Logic: Non-URI Dart edits (clauses, `part`/`part of`, single-sided imports, filename or package swaps, code edits, or triple-quoted string spoofing) stay visible (covers changed `show`/`hide`/`as`/`deferred`/conditional `if`, `import`<->`export` kind swap, `part`/`part of` edits, `library` edits, edited widget line alongside import rewrite, single-sided added or removed import, different filename or different `package:` swap, `dart:` URI change, and fake `import` lines inside triple-quoted strings or malformed/hunkless patches) → `tests/test_dart_import_visible.py::test_dart_non_uri_edits_and_spoofing_stay_visible`
- [x] Regression: `ui_proof.is_visible` marked pure Dart import URI rewrites in `lib/` widgets visible and triggered `guideline_problem` (#1282); `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem` fails on `origin/develop` `d99b930fc` before the fix and passes after it

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` `d99b930fc` (`fix/dart-import-visible-1282`), clean worktree; `.hooks/ui_proof.py` is 969 lines, `.hooks/native_ui.py` is 1,000 lines, and `tests/test_ui_visible.py` is 990 lines.
Execution: Single builder on `fix/dart-import-visible-1282`: commit Ready plan, commit failing red-first tests in `tests/test_dart_import_visible.py`, commit `.hooks/dart_imports.py`, `.hooks/ui_proof.py`, and `pyproject.toml`, update plan to Complete, then run focused pytest, `check --base origin/develop --plan-stage Complete`, `hook_work.py --base origin/develop`, and `challenge --local` until clean.

## Risks + recovery

A too-permissive import parser could treat a real UI change or a swapped widget library as non-visible; we fail closed on any non-unified patch, unparseable directive, non-identical `prefix`/`body`, unmatched directive count, changed clause/metadata, `dart:` change, or filename/package mismatch. Recovery: revert the fix commit in `.hooks/ui_proof.py`, `.hooks/dart_imports.py`, and `pyproject.toml`.

## ux_reference

N/A — command-line visibility classifier; no screen or visual UI changes.

## Verification

Result: Passed
Evidence: Red first (commit `a417a5fa8`, on `origin/develop` `d99b930fc` before the fix): all 7 positive cases in `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem` failed with `assert not True` (7 failed, 20 passed in 1.69s). Green after fix (`5bca34798`): all 28 tests in `tests/test_dart_import_visible.py` (including `lib/core/theme/app_theme.dart`) and all 65 tests in `tests/test_ui_visible.py` pass (93 passed in 22.49s); focused UI/Dart suite across 7 files (`test_dart_import_visible.py`, `test_ui_visible.py`, `test_ui_native_parts.py`, `test_ui_native_set.py`, `test_local_ui_proof.py`, `test_shipping_ui_evidence.py`, `test_ui_quality.py`): 248 passed. Static checks on `.hooks/dart_imports.py` (425 lines), `.hooks/ui_proof.py` (985 lines, leaving `.hooks/native_ui.py` at 1,000 lines and `MERGE_ROUTE` untouched), and `tests/test_dart_import_visible.py` (284 lines): `ruff check`, `ruff format --check`, `C901,PLR0912,PLR0915,ANN` clean; pinned `pyrefly 1.5.3` (`--python-version 3.12 --check-unannotated-defs=true --min-severity info`) 0 diagnostics; Semgrep `performance.yaml` + `python.yaml` 0 findings. `Complete` check, `hook_work.py`, and `challenge --local` run on the head of this plan.
E2E: N/A — CLI diff classifier with no product user journey; tests run `ui_proof.is_visible`, `ui_proof.visible_changes`, and `native_ui.guideline_problem` directly on Flutter fixtures.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added or changed.
Retro: Escaped bug on develop (#1282): `ui_proof.is_visible` had tests for Dart comments and UI symbols, but never tested pure Dart `import`/`export` URI rewrites in `lib/` widget or theme files, so `removed`, `is_dart_visible`, `STRING_LITERAL`, and `is_theme_path` marked untouched caller files visible and triggered `guideline_problem`. Added dedicated owner `.hooks/dart_imports.py` reusing `native_ui`'s diff reconstruction and Dart comment/string scanner, guarded by `tests/test_dart_import_visible.py`.

Delivery target: Merge
Delivery: Pending — required remote proof.
