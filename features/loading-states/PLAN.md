# Loading states: no Loading text, skeletons only on parts that change, no blank screen before the app's code runs

Status: Ready

## Outcome + scope

Hard Eng enforces the owner's loading-state rule of 12 Dec 2026 as machine checks in every installed web and Flutter project (#1201): a source check (step `source-check`), a build check for a prerendered shell per route, and a throttled browser check of loading, empty and loaded frames; realistic layout data and outside test data stay Later.
Journeys: N/A — Hard Eng is a command-line gate with no screens; each check adds findings to an existing gate.

## Sources + coverage

Sources: issue #1201 read in full; issue #851 read in full; issue #1022 read in full; coordinator task message of 12 Dec 2026 read in full; coordinator message on the #1201 check 3 comment read in full; coordinator message with the owner's words on any skeleton form read in full.
Reviewer: Pending — the coordinator starts the second reader at the plan commit.
Deliverables: None

- #1201 Rule 1, no "Loading" text and a skeleton in each loading state: In scope — "A visible Loading string fails" and "A loading branch that shows no skeleton fails"
- Owner's words via the coordinator: "When loading it needs to be some kind of form of skeleton. Could be any type of skeleton but some kind of skeleton shouldn't have this loading text.": In scope — "Any skeleton form passes"
- #1201 Rule 2, skeletons only on parts that wait for data: In scope — "A loading branch that drops or wraps the static frame fails"
- #1201 Rule 3, no blank screen before the app's code runs: In scope — "A client-rendered route with no prerendered shell fails the build check"
- #1201 Check 1, source: In scope — "A visible Loading string fails", "A loading branch that shows no skeleton fails" and "A loading branch that drops or wraps the static frame fails"
- #1201 Check 2, build output shell for each route: In scope — "A client-rendered route with no prerendered shell fails the build check"
- #1201 Check 3, throttled E2E frames: In scope — "Throttled frames show the static frame first, and no frame is a full-screen blank"; built after capture-land merges, per the coordinator task message: "Do not start it until I tell you capture-land has merged; plan it now."
- #1201 comment, check 3 also captures the held loading state and the empty state, runs the measure rules on each and checks that the static frame does not move from loading to loaded: In scope — "Loading, empty and loaded captures pass the same rules, and the static frame does not move"
- #1201 Check 4, realistic layout data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no small deterministic check fits an existing owner (see Decision), so the issue stays open for it
- #1201 Related lesson, outside test data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no small deterministic check fits an existing owner (see Decision), so the issue stays open for it
- #851 empty route fallbacks and blank frames: In scope — "A loading branch that shows no skeleton fails" (`fallback={null}`) and "Throttled frames show the static frame first, and no frame is a full-screen blank"
- #1022 unmarked placeholders in the frame log: In scope — "Throttled frames show the static frame first, and no frame is a full-screen blank" counts a placeholder by the drop and recovery of its region's text
- Every installed project kind (React, Vue or Svelte single-page apps, Next.js, Flutter): In scope — "A loading branch that shows no skeleton fails" names one fixture per kind; the build check judges client-rendered web apps and passes server-rendered, static and native kinds
- No client names anywhere: In scope — fixtures are written from nothing; real-project comparison reports counts only

## Repository context

Owners: source check = `.hooks/ui_whole.py::ui_findings_whole` (called by `.hooks/whole_project.py::ui_hits`; old findings pass through `.hooks/debt_rules.py::recorded_rules`); build check = the `build` role gate (`.hooks/project_setup.py` adds it from the `build` script; `.hooks/gate_runner.py::run_limited_gate` runs it; its output lines are recordable debt because `.hooks/debt.py::OUTPUT_REPORTS` holds `None`); browser check = `.hooks/ui_flash.py` frame log of `browser measure`.
Same cause: N/A — new rules, not a bug fix; no earlier Loading-text, skeleton or prerender check exists (searched `.hooks` for skeleton, Loading and prerender).
Single source: the loading words, skeleton marks and frame names live only in `.hooks/ui_loading.py`; the route list for checks 2 and 3 will live in one module that both read; searched `.hooks/ui_*.py`, `.hooks/ui_flash.py` and `.agents/skills/he-plan/references/ux.md`.

## Decisions + authorization

Blockers: None
Decision: check 2 design. Kind from `package.json`: `next`, `nuxt`, `astro`, `@sveltejs/kit` and React Router framework mode render on the server or at build time and pass; Flutter and other native apps pass by their launch screen; a Vite app with `react-dom`, `vue` or `svelte` and no such framework is client-rendered and is judged. Routes come from files a tool writes, read without running the app (TanStack `routeTree.gen.ts`, vue-router `typed-router.d.ts`), else from route path literals in the router table (`path:`, `path=` and the first argument of a `route(...)` or `createRoute(...)` call); an app whose routes cannot be read gets a finding, never a pass. A route has a shell when the build output (`dist`, `dist/client`, `build/client` or `build`) holds `<route>/index.html` or `<route>.html` with markup in its mount node, or the fallback `index.html` holds a `<template data-route="<route>">` that an inline script picks before the bundle loads (signed-in routes); a parameter segment matches any one segment. The judge runs after the `build` gate passes and prints one line per route without a shell, so an update records old lines as debt. The Vite scaffold and starter get a prerender step, so the canary's new projects pass.
Decision: check 4 and the outside-data lesson have no small deterministic check in an existing owner (`.hooks/retry_forms.py` judges retry forms and `.hooks/e2e_cleanup.py` cleanup steps; neither sees test data or row widths), so they stay Later per the coordinator task message.
Authority: Autonomous — coordinator task message of 12 Dec 2026: "Order of work: 1. Source check ..."; build, commit and push to a PR into develop; no merge.

## Acceptance + steps

- [x] Logic: A visible Loading string fails (#1201 Rule 1) → `tests/test_ui_loading.py::test_visible_loading_text_fails_and_names_pass`
- [x] Logic: A loading branch that shows no skeleton fails, one red and one fixed fixture per kind (#1201 Check 1) → `tests/test_ui_loading.py::test_loading_branch_needs_a_skeleton`
- [x] Logic: Any skeleton form passes; a branch that shows nothing fails (owner's words via the coordinator) → `tests/test_ui_loading.py::test_any_skeleton_form_passes_and_nothing_fails`
- [x] Logic: A loading branch that drops or wraps the static frame fails (#1201 Rule 2) → `tests/test_ui_loading.py::test_loading_branch_keeps_static_frame`
- [ ] Logic: A client-rendered route with no prerendered shell fails the build check; server-rendered, static and native kinds pass; an app whose routes cannot be read fails (#1201 Check 2, Rule 3) → `tests/test_build_shells.py::test_route_without_shell_fails_per_kind`
- [ ] Logic: Throttled frames show the static frame first, and no frame is a full-screen blank (#1201 Check 3, #851, #1022) → `tests/test_ui_frames_browser.py::test_throttled_route_shows_frame_before_bundle`
- [ ] Logic: Loading, empty and loaded captures pass the same rules, and the static frame does not move (#1201 comment) → `tests/test_ui_frames_browser.py::test_loading_empty_and_loaded_keep_the_frame`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft < /dev/null` on develop 9932c10d2 with the plan: every gate passed except format, duplicates and types, which judged only the new `tests/test_ui_loading.py` that was written into the checkout during the run; the plan's `Blockers:` line needed text, fixed.
Execution: steps, each its own plan below this folder: `source-check` (this PR, Complete); `build-check` next (route source module, build judge, Vite scaffold prerender step); `browser-check` after capture-land merges: extend the `browser measure` frame log (`.hooks/ui_flash.py`) to load each route under a 4x CPU throttle and a slow network; fail a frame before the main bundle ends that is a full-screen blank or lacks the static frame (header, navigation, title); capture each screen with its data request held (loading), answered empty (empty) and answered (loaded), run the same measure rules on each, and fail when a static frame box moves or resizes from loading to loaded; count an unmarked placeholder by the drop and recovery of its region's text (#1022 item 1); the route list comes from the build-check route module.

## Risks + recovery

- Risk: false findings in installed projects from a loose branch match. Recovery: only the listed syntax forms count; a read-only run on local installed checkouts before each PR, counts only, each difference judged.
- Risk: new findings block installed projects at update. Recovery: the source check's findings pass through `recorded_rules`, and the build judge prints recordable gate lines, so an update records old findings; a project with no debt file gets its record at that update.
- Risk: the prerender step changes the Vite scaffold the canary builds. Recovery: the build-check step runs the canary's new-project flow for Vite before its review.

## ux_reference

N/A — no screen change; Hard Eng is a command-line gate.

## Verification

Result: Pending
Evidence: Pending — set per step.
E2E: N/A — no user journey; the checks run as Python functions over fixture projects, and the browser check runs in the existing browser test suite.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending — written when the last step completes.

Delivery target: Merge
Delivery: Pending — required remote proof.
