# Fix native Swift AppKit and empty-visible UI proof classification

Status: Complete

## Outcome + scope

Fixes #785: `ui_proof.is_visible()` recognizes SwiftUI, AppKit, and UIKit UI types and controllers (plus sibling Dart/Flutter painters, render objects, `State<...>`, and Xcode `.storyboard`/`.xib` layouts), and `ui_proof.evidence_problem()` classifies native-ness from changed `ui_paths` files when `visible` is empty while failing closed on web, `<dart_pkg>/web/`, mixed repos, empty change sets, and reused web `look` records. Non-goals: weakening web browser capture rules or skipping `look` verification.

## Sources + coverage

Sources: GitHub issue #785 (read in full) — escaped bug on `main` (`71e4236b`) where `ship --stage ready` rejected a native Swift macOS AppKit PR for lacking `.hard-eng/browser` captures.
Reviewer: N/A — single issue report verified directly against `.hooks/ui_proof.py`, `.hooks/native_ui.py`, and `.hooks/local_ui_proof.py`.
Deliverables: None

- Swift AppKit/UIKit/SwiftUI visibility and sibling Dart/Flutter UI visibility: In scope — `ui_proof.is_visible()` recognizes Swift AppKit/UIKit/SwiftUI views, windows, panels, menus, alerts, status items, `.xib`/`.storyboard` layouts, and Flutter painters, render objects, `State<...>`, and widget subclasses while keeping pure non-UI models, string literals, and comments (including unstarred multiline `/* ... */` interiors) non-visible
- Native Swift AppKit PRs pass `ship --stage ready` and local Complete proof: In scope — Native Swift AppKit PRs pass `ship --stage ready` and local Complete UI proof with a native `look` record and no `.hard-eng/browser` captures
- Empty-visible native fallback with fail-closed web and reused-record guards: In scope — `evidence_problem()` and unstubbed `pr_text` accept native PRs whose `visible` list is empty when all changed `ui_paths` files are verified native, while failing closed on mixed AppKit+web `.ts` PRs, root-`swift` Vapor repos, web repos, `<dart_pkg>/web/`, mixed repos, empty `changed_ui`, and carried `look` records from mixed or web origin commits

## Repository context

Owners: `.hooks/native_ui.py` (`is_swift_visible`, `is_dart_visible`, `is_comment_only_patch`, `native_visible_set`, `is_native`, `backing_record_is_web`), `.hooks/ui_proof.py` (`is_visible`, `evidence_problem`, `ship_problem`), `.hooks/local_ui_proof.py` (`_local_visible_context`, `local_ui_proof_problem`), `.hooks/pr_text.py` (`_source_texts`, `_ui_form_problems`), `tests/test_ui_visible.py`, `tests/test_ui_native_set.py`.
Same cause: Escaped bug from PR #771 (`features/native-asset-ui-proof/PLAN.md`, helped native assets only; missed AppKit/UIKit UI types and empty `visible` fallback). Two causes combined: (1) `ui_proof.py:SWIFT_VIEW` matched only `View`, `UIView`, `NSView`, `UIViewController`, and `NSViewController`, missing AppKit/UIKit subclasses (`NSStackView`, `NSBox`, `NSButton`, `NSPanel`, `NSWindow`, `NSWindowController`, `UITableViewCell`, `UIButton`, `UICollectionViewCell`, `UINavigationController`, `UITabBarController`, `UIWindow`), `NSObject` controllers constructing `NSMenu`/`NSMenuItem`/`NSAlert`/`NSStatusItem`/`UIAlertController`, generic Swift views, `.xib`/`.storyboard`, and sibling Dart `CustomPainter`/`RenderObject`/`RenderBox`/`State<...>`; (2) when `visible` was empty with attached `Before:`/`After:` images, `evidence_problem()` called `is_native([])`, which always returned `False` and demanded `.hard-eng/browser` captures. Searched `.hooks/` for all `SWIFT_VIEW`, `SWIFT_UI_MARKER`, `is_visible`, `visible_files`, `is_native`, `evidence_problem`, and `backing_record_is_web` callers (`ui_proof.py`, `native_ui.py`, `local_ui_proof.py`, `pr_text.py`) and fixed both causes plus Flutter `<dart_pkg>/web/*.dart` fail-closed handling, mixed AppKit+web `.ts` PR classification, root `swift` package Vapor web-marker detection, mixed-origin carried `look` guards, `pr_text` source loading for `.swift`/`.dart`, Swift/Dart literal stripping, and multiline `/* ... */` interior comment diffs together.
Single source: `.hooks/native_ui.py` owns `NATIVE`, `SWIFT_UI_IMPORT`, `SWIFT_UI_CONFORMANCE`, `SWIFTUI_BODY`, `APPLE_UI_SYMBOL`, `DART_UI`, `is_swift_visible`, `is_dart_visible`, `is_comment_only_patch`, `_deepest_owners`, `_resolve_heads`, `native_visible_set`, `is_native`, and `backing_record_is_web`. Removed the duplicate `SWIFT_VIEW` regex from `.hooks/ui_proof.py` and unified `_is_native_marker` and `is_visible` onto the same Swift visibility owner.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: User-approved merge to develop.

## Acceptance + steps

- [x] `ui_proof.is_visible()` recognizes Swift AppKit/UIKit/SwiftUI views, windows, panels, menus, alerts, status items, `.xib`/`.storyboard` layouts, and Flutter painters, render objects, `State<...>`, and widget subclasses while keeping pure non-UI models, string literals, and comments (including unstarred multiline `/* ... */` interiors) non-visible → `tests/test_ui_visible.py::test_swift_appkit_uikit_and_swiftui_files_are_visible`, `tests/test_ui_visible.py::test_swift_nonvisual_models_and_helpers_stay_nonvisual`, `tests/test_ui_visible.py::test_interface_builder_files_are_visible`, `tests/test_ui_visible.py::test_flutter_painters_render_objects_state_and_widgets_are_visible`, `tests/test_ui_visible.py::test_dart_nonvisual_logic_and_comments_stay_nonvisual`, `tests/test_ui_visible.py::test_multiline_block_comment_interior_edit_in_appkit_view_is_not_visible`.
- [x] Native Swift AppKit PRs pass `ship --stage ready` and local Complete UI proof with a native `look` record and no `.hard-eng/browser` captures → `tests/test_ui_native_set.py::test_swift_appkit_pr_passes_ship_ready_with_native_look_and_no_browser_capture`, `tests/test_ui_native_set.py::test_local_complete_check_handles_swift_appkit_and_flutter_web_dart`.
- [x] `evidence_problem()` and unstubbed `pr_text` accept native PRs whose `visible` list is empty when all changed `ui_paths` files are verified native, while failing closed on mixed AppKit+web `.ts` PRs, root-`swift` Vapor repos, web repos, `<dart_pkg>/web/`, mixed repos, empty `changed_ui`, and carried `look` records from mixed or web origin commits → `tests/test_ui_native_set.py::test_native_pr_with_empty_visible_set_and_after_images_passes_ship_ready`, `tests/test_ui_native_set.py::test_empty_visible_fallback_fails_closed_for_web_and_mixed_repos`, `tests/test_ui_native_set.py::test_evidence_problem_fails_closed_with_empty_visible_and_no_changed_ui`, `tests/test_ui_native_set.py::test_empty_visible_reused_web_look_record_fails_closed`, `tests/test_ui_native_set.py::test_mixed_appkit_and_web_ts_pr_still_requires_browser_capture`, `tests/test_ui_native_set.py::test_carried_look_from_mixed_origin_commit_fails_closed_for_dart_pr`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-29 on `origin/develop` (`c442f55d6`): baseline UI proof test suite passed (215 passed in 171.48s). Red-first regression tests in `tests/test_ui_visible.py` and `tests/test_ui_native_set.py` failed 31/69 before production edits with the exact #785 error (`UI evidence: an After image (sha256 ...) matches no measured capture in .hard-eng/browser`).
Execution: Single builder in isolated worktree on branch `fix/swift-appkit-native-ui-proof`.

## Risks + recovery

When `visible` is empty and `changed_ui` is used for native classification, `verify_native=True` enforces package ownership or `_repo_is_native_only` on every changed `ui_paths` file at every judged head and carried `look` origin, so web repos, Flutter `<dart_pkg>/web/`, Vapor servers, mixed repos, and reused web `look` records fail closed to `.hard-eng/browser`. A Swift file that references an AppKit/UIKit UI class name outside comments is treated as visible; pure Foundation models and non-UI AppKit helpers such as `NSPasteboard` remain non-visible. Checked `release_canary.py` (`install_new`): no new-project flow hits a new refusal. Revert the commit to undo.

## ux_reference

N/A — no visible UI; native vs web UI proof classification only.

## Verification

Result: Passed
Evidence: 2026-11-29 on branch `fix/swift-appkit-native-ui-proof`. Red-first run failed 31/69 reproducing both #785 causes before production edits. After fix and challenge-review repairs: 497 passed across `tests/test_ui_visible.py`, `tests/test_ui_native_set.py`, `tests/test_ui_quality.py`, `tests/test_local_ui_proof.py`, `tests/test_shipping_ui_evidence.py`, `tests/test_ui_capture_match.py`, `tests/test_merged_ui_route.py`, `tests/test_capture_freshness.py`, `tests/test_look.py`, `tests/test_look_carry.py`, `tests/test_ui_plan_ownership.py`, `tests/test_pr_text.py`, and `tests/test_gitlab_ship.py` (47.31s); `ruff format --check`, `ruff check`, complexity (`C901,PLR0912,PLR0915`), annotations (`ANN,TID251,RUF017,ASYNC210`), `pyrefly check` (0 diagnostics), `vulture` (0), `deptry` (0), `jscpd` (0 clones), `hot-paths` (`HE-HOT-PATH: 0 findings`), line counts (`.hooks/native_ui.py` 743, `.hooks/ui_proof.py` 994, `.hooks/local_ui_proof.py` 537, `.hooks/pr_text.py` 725, all `.hooks/*.py` <= 1,000), and `hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents` all passed.
E2E: N/A — no user-facing UI journey; verified with unit and end-to-end `shipping.verify`, `pr_text`, and `local_ui_proof` tests.
Real service: N/A — no external service called.
Retro: Escaped bug (#785) passed PR #771 because tests only exercised `View`/`NSView` and native asset files, never AppKit `NSStackView`/`NSMenu` controllers or `visible == []` with attached `Before:`/`After:` images; challenge review on PR #787 also caught mixed AppKit+web `.ts` PRs, root-`swift` Vapor repos, mixed-origin carried `look` records, stubbed `pr_text` masking patch-only `.swift` classification, Swift string literals like `"NSMenu reconnected"`, and unstarred interior `/* ... */` comment edits → prevented via `tests/test_ui_visible.py::test_swift_appkit_uikit_and_swiftui_files_are_visible`, `tests/test_ui_visible.py::test_swift_nonvisual_models_and_helpers_stay_nonvisual`, `tests/test_ui_visible.py::test_multiline_block_comment_interior_edit_in_appkit_view_is_not_visible`, `tests/test_ui_visible.py::test_flutter_painters_render_objects_state_and_widgets_are_visible`, `tests/test_ui_native_set.py::test_swift_appkit_pr_passes_ship_ready_with_native_look_and_no_browser_capture`, `tests/test_ui_native_set.py::test_native_pr_with_empty_visible_set_and_after_images_passes_ship_ready`, `tests/test_ui_native_set.py::test_empty_visible_fallback_fails_closed_for_web_and_mixed_repos`, `tests/test_ui_native_set.py::test_mixed_appkit_and_web_ts_pr_still_requires_browser_capture`, and `tests/test_ui_native_set.py::test_carried_look_from_mixed_origin_commit_fails_closed_for_dart_pr`.

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to `develop`.
