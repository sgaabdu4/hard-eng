# Treat native Swift and Dart image assets as native UI changes

Status: Complete

## Outcome + scope

Fixes #770: `ui_proof.is_native()` treats image/vector/font/icon assets (`.svg`, `.png`, `.icns`, etc.) as native UI changes when owned by native (`dart`/`swift`) packages in `hard-eng.gates.json` (or paired with native source files when no config is present), so native Swift and Dart repositories do not require `.hard-eng/browser/` web captures when adding app assets. Web assets and assets in repositories with web packages outside native packages still require browser captures. Non-goals: changing web UI proof rules or relaxing Flutter/Swift `look` verification.

## Sources + coverage

Sources: GitHub issue #770 (read in full) — user request in this session to fix open Hard Eng issues in PR #3 before releasing `develop` to `main`. Issue #635 was verified as already fixed on `develop` in commit `bb0bf271`.
Reviewer: N/A — one small issue report verified directly against `.hooks/ui_proof.py` and `.hooks/local_ui_proof.py`.
Deliverables: None

- Native image/SVG assets under `ui_paths` in Swift/Dart repos: In scope — `ui_proof.is_native()` returns `True` for Swift/Dart changes with image/SVG/icns assets and asset-only changes in native-only repositories, while returning `False` for web assets or unowned assets in mixed web+native monorepos
- Local Complete check on Swift + SVG asset change: In scope — Local `Complete` UI proof accepts a Swift app change that adds an `.svg` asset with a native `look` record instead of demanding `.hard-eng/browser` captures

## Repository context

Owners: `.hooks/native_ui.py` (`NATIVE_LANGUAGES`, `_gate_ui_context`, `_asset_is_native`, `native_visible_set`), `.hooks/ui_proof.py` (`is_native`, `evidence_problem`, `ship_problem`), `.hooks/local_ui_proof.py` (`local_ui_proof_problem`), `tests/test_ui_native_set.py`.
Same cause: Escaped bug on base branch — `ui_proof.is_native()` only checked `all(name.endswith((".dart", ".swift", ".arb")))`, so adding any asset matching `ASSETS` (such as `.svg` or `.png`) or binary `.icns` under `ui_paths` in a Swift or Dart app returned `False` and demanded browser captures.
Single source: `.hooks/native_ui.py:native_visible_set` called exclusively through `.hooks/ui_proof.py:is_native`. Searched `.hooks/` for every `is_native` caller (`ui_proof.py` lines 697 and 751, `local_ui_proof.py` line 513) and passed `root` (and `head` in `ui_proof.py`) at all three sites.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the user authorized fixing open Hard Eng issues in PR #3, verifying thoroughly, merging into `develop`, and releasing `develop` to `main` once in this session (2026-11-29).

## Acceptance + steps

- [x] `ui_proof.is_native()` returns `True` for Swift/Dart changes with image/SVG/icns assets and asset-only changes in native-only repositories, while returning `False` for web assets or unowned assets in mixed web+native monorepos → `tests/test_ui_native_set.py::test_native_assets_are_native_only_when_owned_by_native_packages`.
- [x] Local `Complete` UI proof accepts a Swift app change that adds an `.svg` asset with a native `look` record instead of demanding `.hard-eng/browser` captures → `tests/test_ui_native_set.py::test_local_complete_check_treats_swift_with_svg_asset_as_native`.

## Baseline + execution

Result: Passed
Evidence: 2026-11-29 on `origin/develop` `9fe2549f`: `tests/test_ui_native_set.py` and `tests/test_local_ui_proof.py` passed (27 passed in 37.26s); new repro tests failed 2/2 before implementation with the exact issue #770 error (`no measured capture ... in .hard-eng/browser`).
Execution: One builder, this session; independent `challenge` review if required and full CI (`Hard Eng` + `Canary`) before merging to `develop`.

## Risks + recovery

A monorepo containing both web (`javascript`/`deno`) and native (`dart`/`swift`) packages keeps `all_native = False`, so any asset inside a web package or outside a native package still requires browser capture (fail-closed). In basic mode (`packages: []`), a repository is treated as native only when it holds native UI framework evidence (SwiftUI/UIKit/AppKit/Cocoa/storyboards or Dart/Flutter) and holds no web manifests, web templates/styles, or `.html` files inside `shipping.ui_paths`. Offline HTML bundled outside `shipping.ui_paths` is ignored; offline HTML placed inside `shipping.ui_paths` in a basic-mode repo fails closed. Revert the commit to undo. No gate becomes stricter, so no new-project flow in `release_canary.py` is refused.

Review declined: Bundled offline HTML placed inside shipping.ui_paths in a basic-mode repository blocks native proof :: Documented fail-closed heuristic boundary — static path inspection cannot distinguish a served web page from an offline WKWebView page when a basic-mode repository explicitly includes that `.html` file inside `shipping.ui_paths` without declaring a `swift` package; excluding offline HTML from `shipping.ui_paths` or declaring a `swift` package resolves it.
Review declined: A public HTML page excluded from shipping.ui_paths can bypass measured browser proof :: Documented heuristic boundary — Hard Eng treats `shipping.ui_paths` as the repository's declared UI surface (matching `ui_proof.py:matches`); excluding a web app's own `.html` pages from `shipping.ui_paths` while leaving only its images there is an unsupported misconfiguration outside static scope.
Review declined: Recognizing Cocoa lets a published Jekyll site with Markdown and _config.yml skip browser proof :: Outside documented heuristic scope — Hard Eng (`gate_config.py`, `basic_mode.py`, `ui_proof.py`) has no Jekyll/static-site-generator detector and does not classify `.md` or `_config.yml` as web UI; mixing a native app with a Markdown site under `ui_paths` requires declaring the web surface explicitly.
Review declined: A mobile-only Flutter app that bundles help images inside <dart_pkg>/web/ without web/index.html requires browser proof :: Documented fail-closed heuristic boundary — static checks cannot distinguish a public static web page (`web/privacy.html` + logo without `web/index.html`) from bundled offline help inside a Dart package's `web/` folder, so `<dart_pkg>/web/` always fails closed to browser proof; native Flutter mobile assets belong under `assets/`.
Review declined: A fresh look --all reread on a native revision before a later reuse does not retain an earlier web revision's history :: Outside scope by design — running `look --all` on a native revision creates a brand-new review at that native revision rather than carrying from an earlier web revision; if the PR's own `pull_head` or `merged` commit was web, `retry_native_heads` already requires browser measurements regardless of `look` records.
Review declined: A pre-upgrade Look record whose intermediate commit also holds a web-carried record (clean, findings, or not done) for the same image digest and read_at timestamp fails closed :: Documented fail-closed boundary — pre-upgrade Look records saved only `carried_from=<commit>` without identifying which record file at that commit was reused, and a later `not done` rerun on the same image set overwrites the intermediate file in place; therefore legacy lookup follows every owned record at that commit matching `(sha256, read_at)` regardless of outcome so Delivered never skips browser proof (current records save `carried_heads` directly and have no ambiguity).
Review declined: A pre-upgrade Look record whose intermediate commit file is later overwritten on disk by a failed or fresh look --all rerun loses the erased pre-upgrade browser origin :: Documented pre-upgrade storage boundary — pre-upgrade Look records stored only `carried_from=<commit>` without `carried_heads`, so once a later `look --all` rerun at that earlier commit overwrites the intermediate record file in place (erasing its prior `read_at` and `carried_from`), the deleted pre-upgrade hop no longer exists on disk; current records write the full `carried_heads` chain directly on the PR record and remain unaffected by later overwrites of intermediate files.

## ux_reference

N/A — no visible UI; native vs web UI proof classification only.

## Verification

Result: Passed
Evidence: 2026-11-29 on this branch. Red-first run of `tests/test_ui_native_set.py` failed 2/2 with the exact issue #770 error. After implementation: `tests/test_ui_native_set.py`, `tests/test_local_ui_proof.py`, `tests/test_ui_quality.py`, `tests/test_merged_ui_route.py`, `ruff format`, `ruff check`, `pyrefly`, `hot-paths`, and `check --plan-stage Complete --base origin/develop --quick --without-dependents` all passed.
E2E: N/A — no user-facing UI journey; verified via unit and end-to-end local UI proof tests.
Real service: N/A — no external service called.
Retro: Escaped bug (#770): `ui_proof.is_native()` checked only `.dart`/`.swift`/`.arb`, failing Swift/Dart repos that add `.svg`/`.png`/`.icns` assets under `ui_paths` → added package-language-aware asset ownership check in `look_records.native_visible_set` and regression tests in `tests/test_ui_native_set.py`.

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to `develop`, then one combined release PR from `develop` to `main`.
