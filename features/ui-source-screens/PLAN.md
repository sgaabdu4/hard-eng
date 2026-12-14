# Image cards, canvas apps and the Impeller opt-out

Status: Complete

## Outcome + scope

The whole-project UI check treats a local module that only image code imports as image code. The frame log reads a canvas inside an open shadow root, so a Flutter web page is not a blank main area, and the look record says that its frame checks were not checked. The quick check fails a changed Flutter platform file that turns Impeller off. Non-goals: the Flutter journey proof of #1026 (tab revisit and fold-header tests), Dart lints, a path alias or a second import step for image cards, and the `--no-enable-impeller` run flag.
Journeys: N/A — Hard Eng has no app screens; the changes are in the whole-project check, the browser frame log and the quick check.

## Sources + coverage

Sources: issue #1082, read in full (no comments); issue #1026, read in full (no comments); the coordinator's batch brief of 12 Dec (#1082 and #1026 on one branch from develop), read in full; the coordinator's reply of 12 Dec on the scope note (it accepts the scope note and puts the shadow-root canvas fix in this PR), read in full; the common builder brief of 12 Dec, read in full; the Flutter Impeller page (https://docs.flutter.dev/perf/impeller), read in full; Flutter 3.50.2 web engine source `view_embedder/dom_manager.dart` (the scene sits in an open shadow root of `flt-glass-pane`), read in full; `features/capture-C/PLAN.md` rows for #1082, read in full
Reviewer: second reader (Claude), 12 Dec — 8 points, all taken: importers now include `export ... from`, `import()`, `require` and `@/` or `~/` aliases; the test-importer case is cited on its row; the token-value row is marked as develop's behaviour pinned by a test with an image case; the kinds test of #1036 covers server and image code; the measure verdict names a canvas app; the canvas test has a small-canvas and a canvas-under-text case; the canvas rows follow the issue and the coordinator's reply; the frame-log limit has its own row
Deliverables: None

- Issue #1082 part 3, a card module that only image code imports is judged as a screen: In scope — Regression: a local module that only image code imports, one import away by a relative path or a `@/` or `~/` alias, gets no style prop, box or token-valued typed-value finding
- Issue #1082 part 3, "tests aside", and the limits of the import step: In scope — A module that a screen also imports, by a relative path, an alias, a re-exporting index or a late `import()`, and a module two imports away stay judged; a test that imports the module does not count
- Issue #1082 part 2 and part 3, typed values in route handlers and image code (Later in `features/capture-C/PLAN.md`): Proposal — route handlers and image code keep the email rule, which develop already applies to every exempt kind: a typed value that matches a token of the token file by value passes, and any other typed value fails, so brand values still come from `DESIGN.md`; the issue's own `padding:8px` fails on purpose when no token holds 8px; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Issue #1082, the exemption list of the rule text: In scope — Rule text: ui.md names route handlers, image code and image cards with the rules they skip
- The coordinator's reply, a Flutter web page reads as blank because the frame log reads only the light DOM: In scope — Regression: a page whose only content is a canvas in an open shadow root of `flt-glass-pane` is not blank-main
- Issue #1026 problem 2 and suggestion 2, a drawn canvas hides a blank screen; report "not checked: canvas app", never a pass: In scope — A page whose only content is one canvas over half the viewport or more marks its record, and the look facts and the measure verdict say that the frame checks were not checked for a canvas app
- The coordinator's brief, the loading-state builder owns the frame log's skeleton rules: In scope — Constraint: the `ui_flash.py` change is the shadow-root media read and the canvas flag only; it may overlap that builder's edits of `sample`
- Issue #1026 problem 3 and suggestion 3, a turned-off Impeller renderer: In scope — Regression: the quick check fails a changed `AndroidManifest.xml` with `io.flutter.embedding.android.EnableImpeller` false, an `Info.plist` with `FLTEnableImpeller` false, a Linux runner that calls `fl_dart_project_set_enable_impeller` with `FALSE` and a Windows runner that sets the Impeller switch to `Disabled`
- Issue #1026 suggestion 3, near misses and cost: In scope — The value true, an opt-out inside a comment and an unchanged platform file pass; only the changed platform files are read
- Issue #1026 suggestion 3, the rule text: In scope — Rule text: ui-source.md names the Impeller opt-outs that the quick check fails
- Flutter Impeller page, `flutter run --no-enable-impeller`: Proposal — the scan does not read run flags: the page names this flag for debugging only, and a release build does not carry it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Issue #1026 problem 1 and suggestion 1, the Flutter journey proof: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); develop does not hold #1236, which changes the Flutter screen-file code, and the coordinator's reply says the join will carry it
- Issue #1026 suggestion 4, the Dart lints: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the lints belong in flutter_skill_lints, its own repository
- Common brief, hook cost: In scope — Logic: hook work reads "counts head <= base: yes" for each entry

## Repository context

Owners: `.hooks/ui_exempt.py` (`exemption`, the kinds of non-screen code; the new `image_parts`); `.hooks/ui_whole.py` (`ui_findings_whole` and `file_findings`, the whole-project pass); `.hooks/whole_project.py` (`first_ui_file`); `.hooks/ui_flash.py` (`FRAME_LOG_JS`); `.hooks/ui_measure.py` (`MEASURE_SCRIPT`); `.hooks/look_facts.py` (`measured_text`); `.hooks/comments.py` (`ui_source_check`, the quick check of HE-UI-SOURCE); new `.hooks/flutter_renderer.py` (the Impeller opt-out read); `.agents/skills/codebase-design/references/ui.md`; `.agents/skills/he/references/ui-source.md`.
Same cause: the image exemption reads one file, as the PDF part did before #1082 part 1; `pdf_scripts` and `local_pdf_part` are the model. The frame log's `seesMedia` and the measure scripts read the light DOM only; the page-open check in `ui_requests.py` already counts a custom element as content, so it passes a Flutter page.
Single source: the image import forms → `ui_exempt.IMAGE_MODULE` and `import_forms`; the module path forms → `ui_exempt.module_files`; the test path test → `plans._is_test`.

## Decisions + authorization

Blockers: None
Decision: an image card is found once for each whole-project scan, like `pdf_scripts`; with no `ImageResponse` in any held text it does no work.
Decision: media in an open shadow root one level down count as content, as light-DOM media do; a canvas app is a page whose judged root has no text, whose visible media are all canvases, and whose largest canvas covers half the viewport or more. The shadow roots are read only when the root has no text.
Decision: an alias import names any held script whose path, less its suffix or `/index`, ends with the rest after `@/` or `~/`; no `tsconfig.json` is read. A false match keeps a card judged, never the other way, because one screen importer is enough.
Decision: the Impeller read runs in `ui_source_check`, on the head text of changed files named `AndroidManifest.xml` or `Info.plist`, or ending `runner/my_application.cc` or `runner/main.cpp`, the files where the Flutter page puts each opt-out, and only when the file holds the setting's name.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Hosts: N/A — no host-specific step; the checks run the same under Claude Code and Codex.

## Acceptance + steps

- [x] Regression: a local module that only image code imports, one import away by a relative path or a `@/` or `~/` alias, gets no style prop, box or token-valued typed-value finding → `tests/test_ui_exempt_server_image.py::test_a_card_that_only_image_code_imports_is_image_code`
- [x] A module that a screen also imports, by a relative path, an alias, a re-exporting index or a late `import()`, and a module two imports away stay judged; a test that imports the module does not count → `tests/test_ui_exempt_server_image.py::test_a_card_that_a_screen_imports_is_still_judged` and `tests/test_ui_exempt_server_image.py::test_a_card_that_only_image_code_imports_is_image_code`
- [x] Route handlers and image code keep the email rule for typed values → `tests/test_ui_exempt_server_image.py::test_server_and_image_code_keep_token_values_only`, which pins develop's behaviour with no code change
- [x] Rule text: ui.md names route handlers, image code and image cards with the rules they skip → `tests/test_ui_exempt_kinds.py::test_each_exempt_kind_skips_the_checks_its_rule_sentence_names`, with server and image kinds; Writing Great Skills Reader pass, `tests/test_skill_links.py` and `biome ci .agents/skills`
- [x] Regression: a page whose only content is a canvas in an open shadow root of `flt-glass-pane` is not blank-main → `tests/test_ui_flash_guards.py::test_a_canvas_app_is_not_blank_and_its_frame_checks_are_not_checked`
- [x] A page whose only content is one canvas over half the viewport or more marks its record, and the look facts and the measure verdict say that the frame checks were not checked for a canvas app → `tests/test_ui_flash_guards.py::test_a_canvas_app_is_not_blank_and_its_frame_checks_are_not_checked`, with a small canvas and a canvas under text as near misses
- [x] Constraint: the `ui_flash.py` change is the shadow-root media read and the canvas flag only; it may overlap that builder's edits of `sample` → N/A — a scope limit, not a behavior: `git diff origin/develop -- .hooks/ui_flash.py` shows only those lines
- [x] Regression: the quick check fails a changed `AndroidManifest.xml` with `io.flutter.embedding.android.EnableImpeller` false, an `Info.plist` with `FLTEnableImpeller` false, a Linux runner that calls `fl_dart_project_set_enable_impeller` with `FALSE` and a Windows runner that sets the Impeller switch to `Disabled` → `tests/test_flutter_renderer.py::test_a_changed_platform_file_that_turns_impeller_off_fails`
- [x] The value true, an opt-out inside a comment and an unchanged platform file pass; only the changed platform files are read → `tests/test_flutter_renderer.py::test_impeller_left_on_passes` and `tests/test_flutter_renderer.py::test_an_unchanged_platform_file_is_not_read`
- [x] Rule text: ui-source.md names the Impeller opt-outs that the quick check fails → N/A — rule text; Writing Great Skills Reader pass, `tests/test_skill_links.py` and `biome ci .agents/skills`
- [x] Logic: hook work reads "counts head <= base: yes" for each entry → N/A — measured with `hook_work.py --base origin/develop`, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: develop c6239c58c passed CI (Hard Eng run 49023826525, Canary run 49023826586)
Execution: one builder in this worktree, branch `feature/ui-source-screens` from `origin/develop` c6239c58c; plan rows, then failing tests, then the fixes; review through `challenge`; Complete with `--base origin/develop`; one PR into develop.

## Risks + recovery

- A screen file that only image code imports by mistake loses its screen checks; it still gets typed-value checks against tokens. Recovery: revert the image-card commit.
- A web page that draws one large canvas and no text is no longer judged for blank frames; its record says so, so the look does not read it as a pass. Recovery: revert the canvas commit.

Review declined: .hooks/comments.py:715 an edit that only deletes the comment marks around an opt-out adds no line, so the manifest is not read :: an uncomment almost always edits the line that holds the setting or its marks, which adds a line; a delete-only uncomment of a multi-line block is rare, and the next edit of the file reads it.
Review declined: .hooks/ui_exempt.py:141 .hooks/ui_exempt.py:167 an import example inside a template literal counts as an import :: a page that shows `next/og` import code as text is rare; the scan reads code without comments, as the PDF and email rules do.
Review declined: .hooks/ui_exempt.py:171 .hooks/ui_exempt.py:174 a relative import names both `Card.tsx` and `Card/index.tsx`, and an alias can name a file in another app of a monorepo :: both need two held files with one stem; an extra match adds an importer, which keeps a card judged; the one way back, an image file that imports a routed page of another app, is not a real layout.
Review declined: .hooks/ui_exempt.py:186 an index that both builds an image and re-exports the card for screens :: such an index is image code by the issue's own rule; a module that serves screens and images at once is rare, and the rule follows one import, as the issue asks.
Review declined: .hooks/ui_flash.py:75 the page observer does not see changes inside a shadow root :: the frame log watched only the light DOM before this change; a hide inside a shadow root that leaves main blank is a rare layout, and the next light-DOM change samples it.
Review declined: .hooks/ui_flash.py:16 a large canvas clipped to a small view counts by its whole box :: a page whose only shown media is such a canvas and that shows no text is marked as not checked, which is the safe side, never a false pass.
Review declined: .hooks/ui_flash.py:53 text inside the same shadow root is not read :: the frame log read only light-DOM text before this change; such a page is marked as not checked, never as a pass.
Review declined: .hooks/ui_flash.py:81 .hooks/look_facts.py:443 the frame checks still run on a page marked as a canvas app :: a blank frame that a canvas app shows while its canvas is gone is a real blank screen, so its finding stands.
Review declined: .hooks/look_records.py:757 .hooks/look_records.py:777 tests/test_ui_flash_guards.py:162 the verdict does not give the frame checks their own unmeasured result :: the frame rules belong to the States rule, which is a test-kind rule; the measure verdict covers measured rules, a Fail already asks for a new capture, and the Pass text names the canvas app.
Review declined: tests/test_ui_exempt_server_image.py:150 the card fixture has no box :: box and screen-styling findings read the same exempt set, which the style-prop finding proves; Tailwind box classes add a palette finding that every kind keeps.
Review declined: .hooks/ui_whole.py:490 `file_findings` calls `exemption` again after `kinds` is built :: that call is develop's; the image code check now reuses the stripped text, and passing the kind in would change the five test callers of `file_findings`.
Review declined: .agents/skills/codebase-design/references/ui.md:20 the PDF part text is outside this change :: #1082 part 1 is part of this issue and shipped with no rule text; the Writing Great Skills Reader found the PDF sentence wrong without it.
Review declined: .hooks/ui_measure.py:834 .hooks/ui_flash.py:57 .hooks/ui_flash.py:77 a resize across a breakpoint that hides the canvas keeps the canvas mark :: `browser capture` opens the page again for each width, which starts a new frame log; a resize inside one session with no page change is not a capture flow.
Review declined: .hooks/flutter_renderer.py:20 a conditional expression that picks `ImpellerSwitch::Disabled` inside `set_impeller_switch` passes :: the Flutter page gives the plain call, which fails; a runner that picks the renderer at run time is rare, and matching any expression would fail diagnostic code again.
Review declined: .hooks/comments.py:720 .hooks/flutter_renderer.py:34 a native app's `AndroidManifest.xml` or `Info.plist` edit loads the scanner and opens the file :: issue #1026 asks for a plain text read of changed platform files; the read is the check itself, it runs only when such a file changes, and hook work on the installed case reads "counts head <= base: yes".
Review declined: .hooks/ui_exempt.py:165 an import inside an Astro HTML comment still counts :: commented-out imports in Astro markup are rare, and an extra importer keeps a card judged, never the other way.
Review declined: .hooks/look_facts.py:440 a light-DOM canvas app loses its empty-area line :: a page with no text whose only media is one large canvas gains nothing from an empty-area share; the line stays for every other page.
Review declined: .hooks/ui_exempt.py:171 .hooks/source_scan.py:102 .hooks/ui_whole.py:495 tests/test_ui_exempt_server_image.py:227 a comment right before a regex literal that holds a backtick hides a later lazy import :: it needs a comment inside a call, a backtick regex and a later template literal in one screen file; the regex context comes from the shared `source_scan` reader, which every scan uses, so a change there is its own fix.
Review declined: .hooks/ui_whole.py:766 the type annotation is outside this change :: pyrefly in strict mode reports the empty map in a changed file, and AGENTS.md repairs every code finding in its own commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: on develop c6239c58c the regression cases fail (the image card gets a colour and a style-prop finding, the shadow-root canvas page gets blank-main, the four Impeller opt-outs pass the quick check); rebased onto `origin/develop` fff81f7e6 with all `#1276` `VIEW_JS`/`view` and `pyproject.toml` entries preserved; `hot-paths` on all 9 changed hooks found `.hooks/ui_exempt.py:165` compiling a regex inside a function, fixed with `source_scan` after red-first backtick-regex test (`5b5ad4d0e` -> `e42474e80`), `hot-paths` now 0 findings; focused suites: 1300 passed (UI-source, Flutter, `look_*`, `comments`, skills, docs) + 103 passed (browser `ui_flash`, `ui_view`, `ui_measure`, `ui_pages`), plus 513 passed after the `ui_exempt` `source_scan` fix (`tests/test_ui_exempt_server_image.py` 32 passed with 100% branch coverage on changed lines); ruff, ruff format, complexity, annotations, pyrefly and `shipped-format` clean; a starter app built with Flutter 3.50.2 (`flutter build web`) and measured with `browser measure` gave no findings and `canvas_app: true`; `hook_work.py --base origin/develop` on an installed project at `c9e2cf5` (no import/module-level change in `e42474e80`): pre-push, session and guard "counts head <= base: yes; CPU difference inside the control band: yes" (and stop counts matched base, previously 3-run stop on a copy with one branch commit: yes); `challenge --local` at `e42474e805144801ed35a441889c7a55fa49189c`: clean; Complete against `origin/develop`: every gate passed. Rebased again onto `origin/develop` d43f92f6f: `git range-diff` shows 4 own commits changed, only at the `pyproject.toml` module list and the `measured` line of `ui_measure.py`, which now keeps develop's `skipped` field; the Impeller refusal text moved to `flutter_renderer.impeller_check`, so `comments.py` stays at 999 lines; 204 focused tests passed (image exemptions, exempt kinds, PDF parts, Impeller, rule proofs, rule text, skill links, finding names, frame log); Semgrep `performance.yaml` on the 9 changed hooks clean; `hook_work.py --base origin/develop`: session, pre-push and guard on the installed project, and stop with 3 runs on a copy with one branch commit, all "counts head <= base: yes; CPU difference inside the control band: yes"; `challenge --local` at de0286165: clean; Complete against `origin/develop`: every gate passed
E2E: N/A — check logic; the canvas test runs the real browser measure.
Real service: N/A — no service call.
AI calls: N/A — no AI or paid-media call.
Retro: the frame log and the Flutter web engine each worked as built; no test opened a page whose content sits in a shadow root. The canvas cases and the hand probe on a real Flutter build are that test now.

Delivery target: Merge
Delivery: Pending — required remote proof.
