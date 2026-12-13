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
- Issue #1282, keep `part`/`part of`, changed clauses (`as`/`show`/`hide`/`deferred`/`if`), added/removed directives, filename/package swaps, spoofing in strings/comments, and code edits visible: In scope — Non-URI Dart edits in visible widget/theme files (clauses, `part`/`part of`, single-sided imports, filename or package swaps, code edits, renamed callers, or triple-quoted string spoofing) stay visible
- Issue #1282, reproduction regression test before fix: In scope — `ui_proof.is_visible` marked pure Dart import URI rewrites in `lib/` widgets visible and triggered `guideline_problem`

## Repository context

Owners: `.hooks/dart_imports.py` (new focused owner registered in `pyproject.toml` `known_first_party`: `dart_patch_nonvisual` with strict hunk validation, single-pass lazy header tokenization via `native_ui._interp_spans`, token-level body comparison, and shared `_canonical_stream` fallback so the old file is reconstructed at most once, while keeping `.hooks/native_ui.py` at its 1,000-line cap); `.hooks/ui_proof.py` (`Change.renamed`, `_nonvisual_patch` with zero-import word-boundary Dart pre-check under `lib/`, `is_visible`, `visible_changes`, and `ship_problem` motion filtering without touching `MERGE_ROUTE` or bottom lines, staying under 1,000 lines); `.hooks/pr_text.py` (`_ui_form_problems` carrying `Change.renamed`); `tests/test_dart_import_visible.py` (dedicated test file because `tests/test_ui_visible.py` is 990 lines).
Same cause: No prior fix for `#1282`. Searched every caller of `is_visible` across `.hooks/` (`ui_proof.py`, `local_ui_proof.py`, `pr_text.py`, `ship_evidence.py`, `plan_order.py`); all route through `ui_proof.is_visible`, and `ui_proof.py` + `ui_needs.py` both pass its `visible` output to `native_ui.guideline_problem`, so fixing `ui_proof.is_visible` fixes every local check, `pr-text`, and `ship` path in one place. `plan_order.py` intentionally passes `text=None` and stays fail-closed.
Review declined: .hooks/ui_proof.py:134 Adding a name to a wrapped show list in an export barrel can remain invisible :: Source-verified: on develop before this change, a pure-addition edit in a non-widget Dart barrel file without a string literal already returned False (`removed=False`, `is_dart_visible=False`, `STRING_LITERAL=False`); #1282 only exempts Dart import/export URI-only path rewrites from existing visibility triggers and must not mark pure-logic `lib/` barrels visible.
Review declined: .hooks/pr_text.py:732 .hooks/ui_proof.py:929 A PR whose only configured UI-path changes are import rewrites still gets an attachment error when its body has no visual evidence or comparison note :: Source-verified: by Hard Eng design across all languages (`tests/test_shipping_ui_evidence.py`, `tests/test_ui_visible.py:287`), `attachment_urls` intentionally checks `file_names(files, patterns)` so any PR touching `ui_paths` still supplies Before/After attachments or `UI appearance: unchanged — <reason>`; `is_visible=False` unlocks `UI appearance: unchanged` alongside a not-applicable `ux_reference` and skips `guideline_problem`, which is what #1282 asks.
Review declined: .hooks/plan_order.py:294 The pre-push plan check still demands an approved mock for a commit that only rewrites a screen's import path :: Source-verified: `plan_order.py` intentionally runs one `git log -p -U0` per check without reading per-commit blobs (`text=None` already fails closed for Swift and Dart comment-only and visibility checks at `.hooks/ui_proof.py:134`); adding per-commit `git show` calls would add git subprocesses to pre-push and is outside #1282.
Single source: `.hooks/dart_imports.py::dart_patch_nonvisual` is the single Dart import/export URI-rewrite check; it reuses `native_ui._interp_spans`, `native_ui._canonical_stream`, and `native_ui.HUNK_HEADER` rather than duplicating Dart comment/string lexing.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator assignment of 2026-12-13 ("implement Hard Eng issue `#1282` ... Write and commit a Ready `PLAN.md` (`features/dart-import-visible/PLAN.md`) first, then a failing red-first regression test commit, then the fix commit, then Complete plan.").

## Acceptance + steps

- [x] Logic: Pure Dart `import`/`export` URI path rewrites in `lib/` widget files are non-visible and pass `guideline_problem` (covers same-package `package:` and relative directory moves, theme-path Dart files under `lib/`, wrapped multi-line directives, alphabetically reordered imports across multiple diff hunks, multiline block-comment removal in body alongside URI rewrites, `export` barrel rewrites, preserved `as`/`show`/`hide`/`deferred`/conditional `if` clauses, and excluding accepted URI-only rewrites such as `swiper.dart` from `motion_problem`) → `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem`, `tests/test_dart_import_visible.py::test_renamed_caller_outside_lib_theme_and_motion_exemption`
- [x] Logic: Non-URI Dart edits in visible widget/theme files (clauses, `part`/`part of`, single-sided imports, filename or package swaps, code edits, renamed callers, or triple-quoted string spoofing) stay visible (covers relative-to-`package:` cross-package swaps, swapped `as` prefixes on existing URIs, pure import reorders with no URI change, changed `show`/`hide`/`as`/`deferred`/conditional `if`, `import`<->`export` kind swap, `part`/`part of` edits, `library` edits, edited widget line alongside import rewrite, single-sided added or removed import, different filename or different `package:` swap, `dart:` URI change, renamed callers in `ui_proof` and `pr_text`, Dart theme files outside `lib/`, truncated or hunkless patches, triple-quoted string spoofing, and zero `dart_imports` import on ordinary Dart widget edits) → `tests/test_dart_import_visible.py::test_dart_non_uri_edits_and_spoofing_stay_visible`, `tests/test_dart_import_visible.py::test_renamed_caller_outside_lib_theme_and_motion_exemption`, `tests/test_dart_import_visible.py::test_hunkless_truncated_and_ordinary_dart_edit_behavior`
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
Evidence: Red first (commit `a417a5fa8`, on `origin/develop` `d99b930fc` before the fix): all 7 positive cases in `tests/test_dart_import_visible.py::test_dart_import_only_uri_rewrites_are_non_visible_and_pass_guideline_problem` failed with `assert not True` (7 failed, 20 passed in 1.69s). Green after initial fix (`5bca34798`): 248 passed across 7 focused UI/Dart test files. Review round 1 (codex at `931552e96`): 15 findings fixed red-first (`6cb03196e` failed 6 new tests on `931552e96`; 3 findings declined above with source proofs); 350 passed across 7 focused UI/Dart/`pr_text` test files and 20/20 `Complete` gates passed at `59deeb370`. Review round 2 (codex at `59deeb370`): 2 residual findings fixed red-first (`3d79f09a1` failed when `Text('An important update is ready')` loaded `dart_imports` via `"import"` substring match, and asserted single reconstruction on combined import+widget edits): tightened prefilter to `.dart'`/`.dart"` or directive-start tokens (`import ` / `export `) and unified `dart_patch_nonvisual` to check both URI rewrite and `_canonical_stream` on a single reconstruction and single `_interp_spans` pass. After round-2 fixes: all 97 tests in `tests/test_dart_import_visible.py` and `tests/test_ui_visible.py` pass; `.hooks/dart_imports.py` (503 lines), `.hooks/ui_proof.py` (999 lines, leaving `.hooks/native_ui.py` at 1,000 lines and `MERGE_ROUTE` untouched), `.hooks/pr_text.py` (864 lines), and `tests/test_dart_import_visible.py` pass `ruff check`, `ruff format --check`, `C901,PLR0912,PLR0915,ANN`, pinned `pyrefly 1.5.3` (0 diagnostics), and Semgrep `performance.yaml` + `python.yaml` (0 findings). Final `Complete` check, `hook_work.py`, and closing `challenge --local` run on the head of this plan.
E2E: N/A — CLI diff classifier with no product user journey; tests run `ui_proof.is_visible`, `ui_proof.visible_changes`, and `native_ui.guideline_problem` directly on Flutter fixtures.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added or changed.
Retro: Escaped bug on develop (#1282): `ui_proof.is_visible` had tests for Dart comments and UI symbols, but never tested pure Dart `import`/`export` URI rewrites in `lib/` widget or theme files, so `removed`, `is_dart_visible`, `STRING_LITERAL`, and `is_theme_path` marked untouched caller files visible and triggered `guideline_problem`. Added dedicated owner `.hooks/dart_imports.py` reusing `native_ui`'s diff reconstruction and Dart comment/string scanner, guarded by `tests/test_dart_import_visible.py`.

Delivery target: Merge
Delivery: Pending — required remote proof.
