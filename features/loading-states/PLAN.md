# Loading states: no Loading text, skeletons only on parts that change, no blank screen before the app's code runs

Status: Ready

## Outcome + scope

Hard Eng enforces the owner's loading-state rule of 12 Dec 2026 as machine checks in every installed web and Flutter project (#1201): a source check (step `source-check`), a build check for a prerendered shell per route, and a throttled browser check of loading, empty and loaded frames; realistic layout data, outside test data and the #851 and #1022 items outside #1201 stay Later on their own issues.
Journeys: N/A — Hard Eng is a command-line gate with no screens; each check adds findings to an existing gate.

## Sources + coverage

Sources: issue #1201 read in full, comments included; issue #851 read in full; issue #1022 read in full; coordinator task message of 12 Dec 2026 read in full; coordinator message on the #1201 check 3 comment read in full; coordinator message with the owner's words on any skeleton form read in full; coordinator's common builder brief of 12 Dec 2026 read in full.
Reviewer: a second reader read only the sources and both plans and found 30 items; 26 repaired here (placeholder shapes now pass in code, text-only and spinner proof, #997 owner, widths, the #851 and #1022 items as rows, role frames, Flutter web, client-only framework settings, authority words, scaffold reason, privacy, failing cases, frame list, start signal); 4 declined: the two Later rows stay Later with the standing authority, because an Open row blocks the plan and the coordinator asked only that the report list them as open, which it does; the rebase and the report contents are process steps of the brief, not outcomes, and both are done.
Deliverables: None

- #1201 Rule 1, no "Loading" text in any UI loading state: In scope — A visible Loading string fails
- #1201 Rule 1, a skeleton in each loading state; owner's words via the coordinator: "When loading it needs to be some kind of form of skeleton. Could be any type of skeleton but some kind of skeleton shouldn't have this loading text.": In scope — Any skeleton form passes; a branch that shows nothing fails; text only and a bare spinner fail
- #1201 Rule 1 limits (locale JSON files other than `.arb`, string tables in `.ts` files, a loading state named another way such as `!data`): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #1201 stays open for them
- #1201 Rule 2, static parts render at once and are never skeletons: In scope — A loading branch that drops or wraps the static frame fails
- #1201 Rule 3, no blank screen before the app's code runs: In scope — A client-rendered route with no prerendered shell fails the build check
- #1201 Check 1, source: In scope — A loading branch that shows no skeleton fails, one red and one fixed fixture per kind
- #1201 Check 2, build output shell for each route, signed-in routes picking their role's frame: In scope — A client-rendered route with no prerendered shell fails the build check
- #1201 Check 3, throttled frames of each route, built after the coordinator says capture-land has merged (task message: "Do not start it until I tell you capture-land has merged; plan it now."): In scope — Throttled frames show the static frame first, and no frame during a load or a navigation is a full-screen blank
- #1201 comment, loading, empty and loaded captures of each Surface route at each width, the same measure rules on each, and a static frame that does not move: In scope — Loading, empty and loaded captures of each Surface route at each width
- #1201 comment, #997 is the capture owner for holding a request: In scope — with the request held through the #997 state command
- #1201 Check 4, realistic layout data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no small deterministic check fits an existing owner (see Decision); #1201 stays open for it and the report lists it as open
- #1201 Related lesson, outside test data: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); no small deterministic check fits an existing owner (see Decision); #1201 stays open for it and the report lists it as open
- #851 empty route fallbacks (`fallback={null}`): In scope — a branch that shows nothing fails
- #851 blank frames during a navigation or a data load: In scope — no frame during a load or a navigation is a full-screen blank
- #851 navigation keeps the current screen until the next one renders, motion rule (transitions, press feedback, reduced motion), `look` on the moments between screens, and structure items (kept layouts, cached revisits, mutations without a page-wide loading state, polling with stable keys, the same frame node, a persistent Flutter shell route): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #851 stays open for them
- #1022 item 1, an unmarked placeholder counted by the drop and recovery of its region's text, a drop with no recovery passing: In scope — An unmarked placeholder fails by the drop and recovery of its region's text; a list that really empties passes
- #1022 items 2 to 6 (small panels, tab panels that remount, side bars, first visit against revisit, per-frame cost): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); #1022 stays open for them; the browser-check step counts the skeletons it holds on purpose in the loading capture as the expected state, not as a fault
- Every installed project kind (React, Vue or Svelte single-page apps, Next.js, Flutter), each check with a failing case first in a small fixture project per kind (the build and browser rows name theirs): In scope — one red and one fixed fixture per kind
- No client names anywhere: In scope — No client or project name, local path or project revision appears in code, tests, plans or PR text

## Repository context

Owners: source check = `.hooks/ui_whole.py::ui_findings_whole` (called by `.hooks/whole_project.py::ui_hits`; old findings pass through `.hooks/debt_rules.py::recorded_rules`); build check = the `build` role gate (`.hooks/project_setup.py` adds it from the `build` script; `.hooks/gate_runner.py::run_limited_gate` runs it; its output lines are recordable debt because `.hooks/debt.py::OUTPUT_REPORTS` holds `None`); browser check = `.hooks/ui_flash.py` frame log of `browser measure`, with the request hold from the #997 state command.
Same cause: N/A — new rules, not a bug fix; no earlier Loading-text, skeleton or prerender check exists (searched `.hooks` for skeleton, Loading and prerender).
Single source: the loading words, skeleton marks and frame names live only in `.hooks/ui_loading.py`; the route list for checks 2 and 3 will live in one module that both read; searched `.hooks/ui_*.py`, `.hooks/ui_flash.py` and `.agents/skills/he-plan/references/ux.md`.

## Decisions + authorization

Blockers: None
Decision: check 2 design. Kind from `package.json` and config: `next`, `nuxt`, `astro`, `@sveltejs/kit` and React Router framework mode render on the server or at build time and pass, unless their config makes them client-only (Nuxt `ssr: false`, SvelteKit `export const ssr = false`, React Router `ssr: false` with no `prerender`), which is judged; native apps pass by their launch screen; a Flutter web build is client-rendered and is judged on `build/web/index.html`; a Vite app with `react-dom`, `vue` or `svelte` and no such framework is client-rendered and is judged. Routes come from files a tool writes, read without running the app (TanStack `routeTree.gen.ts`, vue-router `typed-router.d.ts`), else from route path literals in the router table (`path:`, `path=` and the first argument of a `route(...)` or `createRoute(...)` call); an app whose routes cannot be read gets a finding, never a pass. A route has a shell when the build output (`dist`, `dist/client`, `build/client`, `build` or `build/web`) holds `<route>/index.html` or `<route>.html` with markup in its mount node, or the fallback `index.html` holds a `<template data-route="<route>">` that an inline script picks before the bundle loads; a signed-in route with several role frames holds one such template per role, marked `data-role`, and passes when each role it serves has one; a parameter segment matches any one segment. The judge runs after the `build` gate passes and prints one line per route without a shell, so an update records old lines as debt.
Decision: busy marks on actions (a spinner inside a button, or a spinner that swaps with a button) are an action state, not a content load, so check 1 passes them.
Decision: the Vite scaffold and starter get a prerender step in the build-check step, because the canary's new Vite projects must pass the build check, as a real project does.
Decision: the static frame. Check 1 reads it by syntax: `header`, `nav` and `h1` on the web, `Scaffold`, `AppBar` and `NavigationBar` in Flutter. Check 3 reads the drawn frame in the browser: title, header and its action row, navigation, labels and buttons.
Decision: check 4 and the outside-data lesson have no small deterministic check in an existing owner (`.hooks/retry_forms.py` judges retry forms and `.hooks/e2e_cleanup.py` cleanup steps; neither sees test data or row widths).
Authority: Autonomous — coordinator's common builder brief of 12 Dec 2026: "You build; the coordinator merges." and "Do not merge and do not watch the PR."; coordinator task message: "Order of work: 1. Source check ...".

## Acceptance + steps

- [x] Logic: A visible Loading string fails (#1201 Rule 1) → `tests/test_ui_loading.py::test_visible_loading_text_fails_and_names_pass`
- [x] Logic: A loading branch that shows no skeleton fails, one red and one fixed fixture per kind (#1201 Check 1) → `tests/test_ui_loading.py::test_loading_branch_needs_a_skeleton`
- [x] Logic: Any skeleton form passes; a branch that shows nothing fails; text only and a bare spinner fail (owner's words via the coordinator) → `tests/test_ui_loading.py::test_any_skeleton_form_passes_and_nothing_fails`
- [x] Logic: A loading branch that drops or wraps the static frame fails (#1201 Rule 2) → `tests/test_ui_loading.py::test_loading_branch_keeps_static_frame`
- [x] Logic: No client or project name, local path or project revision appears in code, tests, plans or PR text → N/A — no test proves an absence; a search of the branch diff and the PR text for the name of each local installed project found none, and `pr-text` passes
- [ ] Logic: A client-rendered route with no prerendered shell fails the build check, one red and one fixed fixture per kind (React, Vue and Svelte Vite apps, Next.js, Flutter web); server-rendered, static and native kinds pass; an app whose routes cannot be read fails (#1201 Check 2, Rule 3) → `tests/test_build_shells.py::test_route_without_shell_fails_per_kind`
- [ ] Logic: Throttled frames show the static frame first, and no frame during a load or a navigation is a full-screen blank, one red and one fixed fixture app per web kind (#1201 Check 3, #851) → `tests/test_ui_frames_browser.py::test_throttled_route_shows_frame_before_bundle`
- [ ] Logic: Loading, empty and loaded captures of each Surface route at each width, with the request held through the #997 state command, pass the same rules, and the static frame does not move (#1201 comment) → `tests/test_ui_frames_browser.py::test_loading_empty_and_loaded_keep_the_frame`
- [ ] Logic: An unmarked placeholder fails by the drop and recovery of its region's text; a list that really empties passes (#1022 item 1) → `tests/test_ui_frames_browser.py::test_unmarked_placeholder_counts_by_text_drop_and_recovery`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft < /dev/null` on develop 9932c10d2 with the plan: every gate passed except format, duplicates and types, which judged only the new `tests/test_ui_loading.py` written into the checkout during the run; the plan's `Blockers:` line needed text, fixed.
Execution: steps, each its own plan below this folder: `source-check` (this PR, Complete); `build-check` next (route source module, build judge, Vite scaffold and starter prerender step, the canary's Vite new-project flow before review); `browser-check` after the coordinator says capture-land has merged: extend the `browser measure` frame log (`.hooks/ui_flash.py`) to load and navigate each route under a 4x CPU throttle and a slow network; fail a frame before the main bundle ends that is a full-screen blank or lacks the static frame; capture each Surface route at each width with its data request held through the #997 state command (loading), answered empty (empty) and answered (loaded), run the same measure rules on each, and fail when a static frame box moves or resizes from loading to loaded; count an unmarked placeholder by the drop and recovery of its region's text; the route list comes from the build-check route module.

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
