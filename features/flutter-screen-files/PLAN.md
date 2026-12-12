# Flutter screen files are widget files

Status: Complete
Hotfix: "You build a Hard Eng fix that goes to main as a hotfix. A client's PR is blocked on it, so speed matters, but keep every gate." — the coordinator's brief for #1218, 12 Dec
Follow-up: None — the same-cause search found no other place; see `Same cause:`

## Outcome + scope

A changed Dart file under a Flutter package's `lib/` counts as a visible screen change only when its text at the head, or a line that the change removes, declares or builds a widget; such a file still needs a widget test that imports it by its `package:` path and calls the four `meetsGuideline` checks. Non-goals: the HE-NO-TEXT-WALLS scope (`flutter_screens.screen_files`), `ui_paths` patterns, other languages, and a test that reaches the screen only through a file that exports it.
Journeys: N/A — Hard Eng has no app screens; the change is in the UI evidence checks.

## Sources + coverage

Sources: issue #1218, read in full; the coordinator's brief for #1218 of 12 Dec, read in full; the coordinator's common builder rules of 12 Dec, read in full
Reviewer: second reader (Claude), 12 Dec — 13 points; fixed: the `screen_files` and removed-line choices are stated as decisions, rows now cite the head-read and widget-form tests, the Swift row and the caller search cover tests, every new case is shown failing on main, the base branch and the one-hotfix-PR rule are in Execution; the gate list and hook-work reasons go in Verification
Deliverables: None

- Issue #1218 problem, a service or data file with a log string counts as a Flutter screen: In scope — Regression: a Dart service file under `lib/` whose change edits a log string, or removes a log line, is not a visible change
- Issue #1218 suggestion 1, read the file at the head, a screen declares or builds a widget: In scope — A Dart file under `lib/` whose head text declares or builds a widget is a visible change, even when the changed line holds only a plain value
- Coordinator's brief, the widget forms: a class that extends a Widget or `State<`, or a `Widget build(` method: In scope — A Dart file under `lib/` whose head text declares or builds a widget is a visible change, even when the changed line holds only a plain value
- Removed widget code: Proposal — a change that removes a file's widget code still changes a screen, so the removed lines count too, as for Swift; yes — user, audit round 8 thread, 2026-11-11 ("This codebase is yours: what it's for and how it's built are your call")
- Issue #1218 suggestion 2, keep the guideline check for real widget files: In scope — A changed widget file still needs a widget test that imports it and checks all four guidelines
- Issue #1218 suggestion 3, the guideline test must import the file: In scope — A widget test counts for a widget file only when it imports the file by its full `package:<pubspec name>/` path; a test that names the path in a comment, or imports another package's file at the same path, does not count; a changed theme file with no widget code needs no widget test
- Issue #1218 reproduction, `check --plan-stage Complete` asks for a widget test for `lib/core/services/x_service.dart`: In scope — The ship check accepts a plan with no design reference for a Dart service file under `lib/` whose change adds a log string, so no screen evidence or widget test is due
- Coordinator's brief, every caller of `screen_files` and `is_visible` agrees: In scope — Logic: the mock-first rule reads each changed Dart and Swift file's text, so a service file commit needs no mock
- Coordinator's brief, do not change `ui_paths` semantics for other languages: In scope — Logic: Swift, web and asset files keep their visible-change results; the existing tests of `tests/test_ui_visible.py` pass
- Coordinator's common rules, hooks no slower: In scope — Logic: hook work reads "yes" on counts for every measured entry

## Repository context

Owners: `.hooks/native_ui.py` (`is_dart_visible`, the one test of Dart widget code; `change_is_visible`, which also reads the removed lines); `.hooks/flutter_screens.py` (`guideline_problem` and `GUIDELINES`, moved from `native_ui.py` as they judge Flutter screens, which this module owns; `ui_proof` imports it from here); `.hooks/ui_proof.py` (`is_visible`); `.hooks/plan_order.py` (`_screen_change`, the mock-first rule).
Same cause: the string-literal and removed-line clauses of the Dart branch of `is_visible` are the cause; searched `.hooks` and `tests` for `is_visible`, `screen_files`, `is_dart_visible`, `guideline_problem`, `meetsGuideline` and `STRING_LITERAL`. `guideline_problem` takes its names from `is_visible`; `plan_order._screen_change` passed no text, so every `lib/` Dart file counted, and now passes the head text. `text_walls` and `comments.flutter_changed` use `screen_files` for screen text, where a Dart file of plain strings holds screen text, so they stay as they are. No earlier fix of this cause.
Single source: Dart widget code → `native_ui.is_dart_visible`, now also used by the removed-line test; Dart import lines → `ui_atomic.DART_IMPORT`; the pubspec name → `generated_marks.package_name`; the removed-line test → one `native_ui.change_is_visible` for Swift and Dart, the former Swift-only copy merged; searched `.hooks` for `DART_UI` and `deleted =`.

## Decisions + authorization

Blockers: None
Decision: keep `screen_files` by path; it sets the HE-NO-TEXT-WALLS scope, which also covers Dart files of plain screen strings, and its text-walls caller lists every Dart file of the repository, so a read there would add hook work. The screen-evidence callers (`is_visible`, which feeds `guideline_problem`, and the mock-first rule) use `is_dart_visible`, and they read only changed UI files.
Decision: the mock-first rule now passes each changed Dart or Swift file's head text to `is_visible`, as the ship and local checks do; a Swift file there gets the same answer that the ship check gives it, and other files are judged as before.
Decision: a widget test counts for a widget file when an `import` line names the file by its full `package:<pubspec name>/` path; a relative import into `lib/` does not count, as Flutter's recommended lints flag it (`avoid_relative_lib_imports`); a test that imports only a file that exports the screen does not count, as the issue asks for an import of the file.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the checks run in every host and in CI.

## Acceptance + steps

- [x] Regression: a Dart service file under `lib/` whose change edits a log string, or removes a log line, is not a visible change → `tests/test_flutter_screen_files.py::test_a_lib_dart_change_is_visible_only_with_widget_code_at_the_head_or_removed`, fixed in `.hooks/ui_proof.py` and `.hooks/native_ui.py`
- [x] A service that uses `WidgetsBindingObserver` is not widget code; only a name that ends in `Widget` counts → `tests/test_flutter_screen_files.py::test_a_lib_dart_change_is_visible_only_with_widget_code_at_the_head_or_removed`, fixed in `.hooks/native_ui.py`
- [x] A Dart file whose change removes its widget code stays a visible change → `tests/test_flutter_screen_files.py::test_a_lib_dart_change_is_visible_only_with_widget_code_at_the_head_or_removed`
- [x] A Dart file under `lib/` whose head text declares or builds a widget is a visible change, even when the changed line holds only a plain value → `tests/test_ui_visible.py::test_flutter_painters_render_objects_state_and_widgets_are_visible`, with `State<`, widget subclasses and painters
- [x] The ship check accepts a plan with no design reference for a Dart service file under `lib/` whose change adds a log string, so no screen evidence or widget test is due → `tests/test_ui_quality.py::test_nonvisual_ui_paths_change_keeps_ux_reference_na`
- [x] A widget test counts for a widget file only when it imports the file by its full `package:<pubspec name>/` path; a test that names the path in a comment, or imports another package's file at the same path, does not count; a changed theme file with no widget code needs no widget test → `tests/test_flutter_screen_files.py::test_a_guideline_test_counts_only_when_it_imports_the_widget_file`, fixed in `.hooks/flutter_screens.py`
- [x] A changed widget file still needs a widget test that imports it and checks all four guidelines → `tests/test_ui_quality.py::test_flutter_screen_needs_guideline_test`
- [x] Logic: the mock-first rule reads each changed Dart and Swift file's text, so a service file commit needs no mock → `tests/test_flutter_screen_files.py::test_a_flutter_service_change_needs_no_mock`, fixed in `.hooks/plan_order.py`
- [x] Logic: Swift, web and asset files keep their visible-change results; the existing tests of `tests/test_ui_visible.py` pass → `tests/test_ui_visible.py::test_swift_nonvisual_models_and_helpers_stay_nonvisual`, `tests/test_ui_visible.py::test_swift_appkit_uikit_and_swiftui_files_are_visible`
- [x] Logic: hook work reads "yes" on counts for every measured entry → N/A — measured with `hook_work.py --base origin/main`, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: main 11a138b79 passed CI (Hard Eng run 48981002961, Canary run 48981002945)
Execution: one builder in this worktree, branch `hotfix/flutter-screen-files` from `origin/main`; plan rows, then the failing tests, then the fix; review through `challenge`, one first round and one closing round on the delta; Complete with `--base origin/main`; the PR goes into `main` only when no other hotfix PR into `main` is open, else the head goes to the coordinator. Escaped bug: the test gate should have caught it; the Dart non-visual samples in `tests/test_ui_visible.py` used a patch with no string and no removed line, so they never reached the faulty clauses. The new cases live in `tests/test_flutter_screen_files.py`, since `tests/test_ui_visible.py` and `tests/test_ui_quality.py` are near the 1000-line limit, and the mock-first case joins them to keep the hotfix at 6 files. The new cases fail on main before the fix.

## Risks + recovery

- A Dart file of plain screen strings under `lib/` with no widget code no longer needs screen evidence; the text-walls check still reads it, and the widgets that show its strings change with it. Recovery: revert the hotfix.

Review declined: .hooks/plan_order.py:288 mock-first reads the head text, so a helper commit before the mock counts as a screen change when a later commit adds a widget to that file :: main counts every `lib/` Dart commit as a screen change, so this branch blocks a subset of what main blocks; reading each file at each commit adds a git process per file to a hook path.
Review declined: .hooks/ui_proof.py:114 .hooks/native_ui.py:113 tests/test_ui_quality.py:447 a file whose only widget is a constructor call such as `const retryIcon = Icon(Icons.refresh);` is not a screen :: the brief defines a screen as a widget class, a `State<` class or a `Widget build(` method; a constructor call alone is outside that definition, and naming every widget constructor would need a list of Flutter class names.
Review declined: .hooks/flutter_screens.py:87 an import inside a block comment counts :: a test that keeps an old screen import in a block comment is rare; main accepted any path text, so this branch only narrows what counts.
Review declined: .hooks/flutter_screens.py:85 a widget in a `part` file needs a test that imports its owning library :: main also failed this case, as a test names the library and not the part; parts that hold widgets are rare beside generated parts, which hold no widgets.
Review declined: .hooks/flutter_screens.py:74 .hooks/ui_proof.py:749 .hooks/ui_needs.py:183 a file whose last widget moves out stays visible but needs no guideline test :: the file that receives the widget is changed and visible and needs its own test; the old file holds no widget for a widget test to pump.
Review declined: .hooks/flutter_screens.py:81 .hooks/generated_marks.py:109 a quoted or commented pubspec `name:` builds the wrong package path :: `flutter create` writes a bare `name: x` line, and `generated_marks.package_name` reads it the same way for the whole repository; a fix there is a seventh file, past the hotfix limit.
Review declined: .hooks/flutter_screens.py:74 .hooks/native_ui.py:112 a `ThemeExtension` colors file still needs a widget test :: main asks the same of it; this issue covers service and data files, and a widget-only matcher would be a second copy of the Dart widget test.
Review declined: .hooks/flutter_screens.py:79 the pubspec is read again for each changed widget file :: one small read per changed widget file in the ship check, not on a hook path.
Review declined: .hooks/native_ui.py:107 a class that extends `WidgetsApp` and names no other widget type is no longer widget code :: an app shell uses `MaterialApp` or `CupertinoApp` inside a `Widget build(` method; a direct `WidgetsApp` subclass is very rare, while `WidgetsBinding` and `WidgetsBindingObserver` sit in the service files this issue names.
Review declined: .hooks/env_config.py:315 .hooks/env_config.py:328 .hooks/env_config.py:332 .hooks/env_config.py:511 .hooks/local_stack_setup.py:585 workflow glob, GitLab templates, environment action, a second workflow parse and the local-stack notice :: this branch does not change these files; they are main's sentry hotfix code, owned by features/sentry-hosted-sources/PLAN.md.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: on main e3409d927, 8 new cases fail before the fix; on the first version of the fix, the 36 test files that read the changed code ran 935 passed and 2 failed (two old Dart fixtures with no widget code, which now hold widget code); on the final code, `tests/test_flutter_screen_files.py`, `tests/test_ui_visible.py`, `tests/test_plan_order.py` and the guideline and visible-change cases of `tests/test_ui_quality.py` and `tests/test_local_ui_proof.py` ran 136 passed, and CI runs the full suite; ruff, ruff format, pyrefly and Semgrep `performance.yaml` clean on the changed files; `hook_work.py --base origin/main` at 720140c9b, the last hook change: pre-push, session and guard "counts head <= base: yes" and CPU inside the control band, stop no verdict as the case has no change; `challenge --local` closing round at b2c7142ef: clean
E2E: N/A — check logic; the tests run the real check functions.
Real service: N/A — the checks read local files and call no service.
AI calls: N/A — no AI or paid-media call.
Retro: the Dart non-visual samples never held a string or a removed line, so the faulty clauses had no test; the new cases hold both. The 1000-line and 6-file limits forced two history rebuilds; check file lengths before the first review next time.

Delivery target: Merge
Delivery: Pending — required remote proof.
