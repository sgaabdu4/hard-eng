# Measure: keyframe properties, overlay enter motion, pressed-control shifts and content-visibility size

Status: Complete

## Outcome + scope

`browser measure` reports: a keyframe animation of a layout property (`motion-limits`); an open overlay that appears with no opacity or transform motion (`enter-motion`); a pressed control that moves more than 4 px in the layout shift after the press (`pressed-shift`); and an element with `content-visibility: auto` and no `contain-intrinsic-size` (`hidden-size`). Non-goals: a reduced-motion pass and interaction timing and long animation frames (see Decisions), exit motion, flashes and skeletons (the loading-state work, #1201), and every rule that `browser measure` has today.
Journeys: N/A — no user journey; `browser measure` gains findings, proved on real pages in the pinned Chrome.

## Sources + coverage

Sources: issue #1024 (body: Problem 1 to 3, Reproduction, Suggestion 1 to 4), read in full; issue #1023 (body: Problem 1 to 4, Reproduction, Suggestion 1 to 5, and the owner's limit note of 8 Dec 2026), read in full; the coordinator's message of 12 Dec 2026 that hands this batch over, read in full.
Reviewer: one second reader read only the three sources and this plan and gave 26 points. Repaired: the rows now name each passing case (disclosed height, progress bar, alert, reduced motion, a pressed accordion, a kept dark scheme); the open timing part quotes the whole owner note and a standing rule, not the coordinator; the overlay, script-motion, busy-element and focus limits are stated as this plan's own choices with reasons; the base commit, the once-per-measure pass and #1023 staying open are written down. Kept with a reason: the brief's Delivery lines (the brief asks for them); exit motion (gone at measure time); the measure-time read in place of a hold-script watcher (the loading-state branch rewrites that script).
Deliverables: None

- #1024 problem 1, a keyframe animation of width, height, top or margin passes: In scope — A keyframe animation of a layout property is found, and a disclosed height and a progress bar pass
- #1024 problem 2 and suggestion 4, a page whose reduced-motion rule changes nothing passes, and the time of that pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1024 problem 3, a dialog, popover, menu or toast that appears with no motion passes: In scope — An overlay that appears with no motion is found, and a fading overlay, an alert and reduced motion pass
- #1023 problem 3, a pressed header that jumps passes CLS: In scope — A pressed control that moves more than 4 px in the shift after the press is found, and a pressed accordion that pushes content below it passes
- #1023 problem 4, `content-visibility: auto` with no size: In scope — An element with content-visibility auto and no intrinsic size is found, and a sized one passes
- #1023 suggestion 5, time the measure before and after: In scope — The measure time with and without the new rules is written in Evidence
- #1023 problem 1 and 2, interaction to next frame and long animation frames, measured under the owner's fixed CPU slowdown with one repeat and the page's own top script: Later — coordinator — Authority: "reuse files/code/stdlib/native commands + installed deps first" (AGENTS.md)
- Coordinator rule, the loading-state builder owns flashes and skeletons: In scope — No change to the loading-state files
- Coordinator rule, a failing test first: In scope — Each new test fails on develop before its rule

## Repository context

Owners: `.hooks/ui_motion.py` (`MOTION_JS`, `MOTION_RULES`), joined into the measure script by `.hooks/ui_shape.py::geometry_script`; `.hooks/browser.py::measure_page` runs the measure script. `.hooks/ui_measure.py` has 998 of its 1,000 lines, so it does not change. The loading-state branch changes `ui_requests.py` (the hold script), `ui_flash.py`, `ui_measure.py` and `browser.py` from `shoot_page` on, so none of those parts change here.
Same cause: N/A — these are missing checks, not a fault of an existing one; no earlier fix of these checks exists. On develop `c6239c58c`, lines 18 to 48 of `ui_motion.py` still read only an animation's name, duration and count, and only whether some reduced-motion rule exists; no hook names `content-visibility`, a reduced-motion emulation, a layout shift after input or interaction timing.
Single source: every new rule lives in `ui_motion.py`, which already joins the measure script. A new module would add one import to every hook that loads `look.py`, which loads `ui_measure`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder: build only what is still missing on develop for #1024 and #1023, failing test first, one PR into develop; do not merge or watch.

Decision: keyframe properties come from the page's stylesheets (each `@keyframes` rule that applies, by the element's computed `animation-name`), with a fallback to `el.getAnimations()` keyframes when a cross-origin stylesheet cannot be read (`SecurityError`), catching active and fill-retained (`forwards`/`both`/`infinite`) cross-origin animations. A finished `fill-mode: none` animation from a cross-origin stylesheet without CORS is unreadable from page JS due to browser Same-Origin Policy (`cssRules` throws, `fetch` is blocked, and Web Animations drops finished `fill: none` effects). The transition rule keeps `[role=progressbar]` only; keyframes also allow native `<progress>`.
Decision: the reduced-motion pass is not built, and #1024 stays open for problem 2 (the PR says `Refs #1024`). The pass must turn on reduced motion in the live page, which changes the page under test. Four review rounds found the results: a layout that the setting moves gives a false layout shift (a test measured a CLS of 0.503 on a sound page); hiding the page during the change reads as a blank main area, fails under a `style-src` policy, misses the top layer, and cancels the page's running transitions. The only correct guard sits in the layout-shift reader of `ui_measure.py`, which the loading-state branch rewrites. The work is kept on the local branch `keep/motion-measure-reduced-pass`. The old rule stays: a moving page with no reduced-motion rule at all is a `motion-guard` finding.
Decision: `enter-motion` (Design system) reads each overlay that is open and unclipped when the measure runs: a modal dialog or an open popover, or a fixed or absolute dialog, alert dialog, menu, tooltip or status (a toast), the `ENTERS` list of the motion rules. It passes when the overlay, an unclipped drawn descendant, or an unclipped fixed/absolute/top-layer overlay wrapper ancestor (for non-top-layer overlays, excluding page shells such as `main`/`header`/`nav`/`footer` or wrappers holding `main`) has an opacity or transform animation or transition, or an inline opacity that a script set (motion libraries leave one after a script animation ends). An inline transform does not count: floating-menu libraries place menus with one. Ancestor overflow/clipping is tracked along the containing-block chain, so a submenu scrolled outside a menu's scrollport gives no credit and a menu root hidden inside a collapsed `overflow:hidden` wrapper is skipped. Nested overlays walk past in-flow `ENTERS` ancestors to find an outer open overlay. An alert passes, and every overlay passes under reduced motion. The source asks for a read in the overlay's first drawn frame; that needs a watcher in the hold script, which the loading-state branch rewrites, so this plan reads the overlay's declared motion when the measure runs. An overlay that a step opens and closes again before the measure is not read. Exit motion is not checked: the element is gone when the measure runs.
Decision: `pressed-shift` (States) reads the page's layout shifts that follow input (`hadRecentInput`) synchronously via `PerformanceObserver` `buffered: true` + `takeRecords()` (no `setTimeout`). It reports a shift that moves the focused control (Chrome focuses a pressed button or link) or a box that holds it more than 4 px up or down, unless the control is `position: fixed` with no fixed containing block (`contain: layout`/`paint`, `transform`, `filter`, `perspective`, `backdrop-filter`, `will-change`) between it and the shifted node (inclusive). A scroll is not a layout shift, so a sticky header or a fold that scrolls passes. The source records the box before and after the press; the measure cannot see the press, so the focused control stands for it, and a pressed element that takes no focus is not read.
Decision: `hidden-size` (States) reports an element whose computed `content-visibility` is `auto` and whose computed `contain-intrinsic-size` holds no length (Chrome reports `auto none` for one with no size, as a probe showed).
Decision: interaction timing and long frames are not built, and #1023 stays open for them (the PR says `Refs #1023`). The owner's limit note asks for a fixed CPU slowdown (CDP `Emulation.setCPUThrottlingRate`) on an idle page, one repeat of a failing interaction, and the top script named; a finding stands only when both runs fail and the top script is the page's own. No installed tool gives the slowdown: the pinned `agent-browser` 0.45.0 has no slowdown command (searched in `set --help`, its docs and its binary). A CDP emulation lasts only while its own connection is open, so the slowdown needs a new CDP client held open through every step. The coordinator's brief asks for a partial issue to be reported with its open part.

## Acceptance + steps

- [x] Logic: A keyframe animation of a layout property is found, and a disclosed height and a progress bar pass → `tests/test_ui_motion_browser.py::test_a_keyframe_animation_of_a_layout_property_is_found`
- [x] Logic: An overlay that appears with no motion is found, and a fading overlay, an alert and reduced motion pass → `tests/test_ui_motion_browser.py::test_an_overlay_that_appears_with_no_motion_is_found`
- [x] Logic: A pressed control that moves more than 4 px in the shift after the press is found, and a pressed accordion that pushes content below it passes → `tests/test_ui_shifts_browser.py::test_a_pressed_control_that_moves_in_the_shift_after_the_press_is_found`
- [x] Logic: An element with content-visibility auto and no intrinsic size is found, and a sized one passes → `tests/test_ui_shifts_browser.py::test_content_visibility_auto_with_no_intrinsic_size_is_found`
- [x] Logic: Each new test fails on develop before its rule → N/A — a red log on the test commit, before the rule commit
- [x] Logic: The measure time with and without the new rules is written in Evidence → N/A — measured, not tested: `browser measure` on one page, five runs each side
- [x] Logic: No change to the loading-state files → N/A — `git diff origin/develop --stat` names none of `ui_requests.py`, `ui_flash.py`, `ui_measure.py`, and `browser.py` has no change

## Baseline + execution

Result: Passed
Evidence: at the test commit `160134fd4` (develop code, a clean copy), the 5 new tests fail on their new findings (each finds nothing), and the 17 existing motion browser tests pass (log `red2.log` in the scratch log folder).
Execution: one builder (this session) on fix/motion-measure, a separate checkout from origin/develop `c6239c58c`.

## Risks + recovery

A new rule reports a sound page → each rule has a passing case beside its failing one (a disclosed height, a progress bar, an overlay that fades in, an alert, a pressed accordion that pushes content below it, a sized `content-visibility` element).

Review declined: .hooks/ui_motion.py:18 two `@keyframes` rules of one name in different cascade layers :: the last definition read wins; one name redefined across layers is rare, and the rule reads declared keyframes. Stated limit.
Review declined: .hooks/ui_motion.py:63 .hooks/ui_motion.py:37 a scroll-driven animation whose duration is `auto` :: the rules read time-based animations, as the issue's do; scroll timelines are outside #1024. Stated limit.
Review declined: .hooks/ui_motion.py:97 .tests/test_ui_frames_browser.py:432 a transition with no starting state counts as entry motion :: component libraries start such a transition with a class or attribute change after mount, which the measure cannot see, so requiring `@starting-style` would report each of them; the frames fixture now fades from a real starting state. Stated limit.
Review declined: .hooks/ui_motion.py:102 an overlay opened inside another open overlay is read with its parent :: a nested overlay usually opens with its parent and shares its motion. Stated limit.
Review declined: .hooks/ui_motion.py:123 the pressed control is not among the largest shift sources :: the browser names only the largest sources of a shift, and the box before the press needs a hold-script watcher (see Decisions). Stated limit.
Review declined: .hooks/ui_motion.py:101 an unread cross-origin sheet lets an overlay whose keyframes were renamed pass :: removing the fallback reports every overlay whose fade keyframes sit in a CDN sheet the page cannot read; a renamed local name beside an unread sheet is rare. Stated limit.
Review declined: .hooks/ui_motion.py:104 a static inline `opacity:1` credits an instant menu, and a script scale-in that leaves only an inline transform gets no credit :: an inline opacity is what motion libraries leave after a fade; an inline transform is how floating menus are placed, so it cannot stand for motion. Stated limit.
Review declined: .hooks/ui_motion.py:128 a shift that ends after a second click, or a key press that moves the control before its key-up, is tied to the wrong step :: the browser gives no link from a shift to the input that caused it; the last-step cutoff, written before each step on the page clock, covers one press. Stated limit.
Review declined: .hooks/ui_motion.py:133 `px` rounds 4.03 down to 4 :: the comparison uses the exact value; the written value is for reading. Stated limit.
Review declined: .hooks/ui_motion.py:74 .hooks/ui_measure.py:124 a panel with a cut-corner `clip-path: polygon(0 0, ...)` counts as clipped, so its fade gives no credit :: the shared clip test of `ui_measure.py` reads a polygon that starts at 0 as a full clip for every measure rule; that file belongs to the loading-state branch and is at its line limit, and this change reuses the test as it is. Stated limit.
Review declined: .hooks/ui_motion.py:21 a finished `fill-mode: none` animation from a cross-origin stylesheet without CORS cannot be inspected :: `animProps` now falls back to `el.getAnimations()` keyframes for active and fill-retained (`forwards`/`both`/`infinite`) cross-origin animations; a finished `fill: none` animation without CORS is blocked from `cssRules` and `fetch` by browser Same-Origin Policy and removed from `getAnimations()` by Web Animations. Stated limit.
Review declined: .hooks/ui_motion.py:82 a fixed ARIA modal with a zero-size wrapper and an absolutely positioned inner panel is skipped by `els` :: `els` in `ui_measure.py` drops zero-size elements for every measure rule; that file belongs to the loading-state branch and is at its line limit, and `craft.md` rule 20 narrows code ownership to the overlays `enter-motion` reads. Stated limit.
Review declined: .hooks/ui_motion.py:96 a fixed tooltip placed inside a card's bounding box yet outside a diagonal cut-corner `clip-path: polygon(...)` gets an `enter-motion` finding :: Full-zero masks (`inset(50%/100%)`, `circle(0)`, all-zero `polygon`) and descendants outside the ancestor's border box are already treated as clipped; parsing and hit-testing arbitrary non-rectangular CSS polygon shapes against descendant boxes is outside this bounding-box clip heuristic. Stated limit.

## ux_reference

N/A — no screen changes; measure findings only.

## Verification

Result: Passed
Evidence: On develop code the 5 new tests fail on their new findings (`red2.log` in the scratch log folder); each review case failed before its fix (`red3.log`, `red5.log`, `red6.log`, `red7.log`, `red8.log`, round-9 red commit `fba6be28e`, the `pressed-shift` duplicate red commit, and the round-10 overlay red commit where cut-corner tooltip, content-visibility sidebar flyout, and fading main overlay all failed before the fix), and the false layout shift of the dropped pass measured a CLS of 0.503 (`red4.log`). At `9d1f5705c`: the motion, shift, frame, variant, craft, skill-link and browser tests, 148 passed (`green14.log`), after round-8 fixes (`286b5ac73`) 38 passed, and after round-10 fixes (`44 passed in 85.96s` across `tests/test_ui_motion_browser.py`, `tests/test_ui_shifts_browser.py`, and `tests/test_ui_flash_guards.py`, including real cross-origin CDN stylesheet, scrolled/collapsed/wrapped/nested/cut-corner/content-visibility/main overlays, native `<progress>` transition, `contain: layout` fixed button, `pressed-shift` deduplication, and synchronous `takeRecords()` without `setTimeout`); ruff, ruff format and pyrefly on the changed files and Semgrep `performance.yaml` on `.hooks/ui_motion.py` give 0 findings. Rebased onto develop `fff81f7e6`. Hook work at `4ba4da858`: pre-push, session and guard each read "counts head <= base: yes"; stop gave no verdict (nothing to check in that case). Session and guard CPU sit inside the control band; pre-push CPU does not in one of two runs (+118.3 ms, then +0.4 ms) while every pre-push count is equal (568,318 calls on both sides, noise 0). `browser measure` on one page, five runs each side, twice: median 1.15 s on develop and 1.30 s here, then 1.03 s and 1.09 s.
E2E: N/A — no user journey; each rule runs on a real page in the pinned Chrome.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) Procedure, the reduced-motion pass changed the live page's media setting, and four review rounds each found a new side effect (a false layout shift, a blank main area, a blocked style, cancelled transitions) → step: a measure check reads the page and never changes it; a check that needs another page state opens its own page. (2) No escaped bug: these are new checks, not a fault of an existing one.

Delivery target: Merge
Delivery: Pending — required remote proof.
