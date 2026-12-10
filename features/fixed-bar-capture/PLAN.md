# A full-page capture draws a fixed bottom bar every time

Status: Draft

## Outcome + scope

`browser capture` and `browser measure` draw a `position: fixed` bottom bar, its border, its contents and its ring at the page bottom in every full-page picture, also on a page with a sticky element, and give each moved fixed element its own style back after the capture. Non-goals: a pixel check after the capture, a screen resize, a wait, a new agent-browser pin, and any change to measuring.
Journeys: N/A — no user screen or message changes; the change is inside the capture script of a developer command.

## Sources + coverage

Sources: issue #1136 body and its correction comment, read in full; the task owner's brief for #1136, read in full; task owner messages 2 to 6, read in full (their project names, paths and sizes stay out of this plan).
Reviewer: Pending
Deliverables: None

- Fixed bottom bar drawn in every full-page capture of a page taller than the screen: In scope — "a fixed bottom bar beside a sticky header is drawn in 10 of 10 measures"
- Red proof as a rate, k of N with N at least 10, on a static HTML test page: In scope — "on develop the same test drew 0 of 10"
- Green proof, N of N with the same N: In scope — "a fixed bottom bar beside a sticky header is drawn in 10 of 10 measures"
- Root cause named with code lines: In scope — "Logic: root cause recorded with code lines"
- Loud failure only if the fix is not deterministic: In scope — "a fixed bottom bar beside a sticky header is drawn in 10 of 10 measures" (the fix is deterministic, so no extra check runs)
- Issue suggestion, screen height set to the page height plus two frames: In scope — "Logic: root cause recorded with code lines" (rejected there with its rate)
- Hooks no slower, added work counted: In scope — "Logic: shoot_page adds no process, call or wait"
- A fixed bar that was right before stays right: In scope — "fixed bars at both edges stay placed once"; "a measure after a scroll keeps the page height"
- Usual gates and one challenge round: In scope — Verification

## Repository context

Owners: `.hooks/browser.py` `PAGE_SCRIPT` (lines 168-184) moves each fixed element in view to its page edge; `shoot_page` (line 770) then runs agent-browser `screenshot --full`. agent-browser 0.45.0 `cli/src/native/screenshot.rs` lines 235-267 send one `Page.captureScreenshot` with the `Page.getLayoutMetrics` content size as the clip and `captureBeyondViewport: true`, with no screen resize.
Root cause: the script changes the bar to `position: absolute` just before the capture. In the missed pictures the bar's box is one flat fill of the bar's background color, with no border, no contents and no ring. In the project the bar's background is the page color, so the picture shows a blank strip. Proved by rates: a sticky element is needed for the miss, but not enough (a sticky page with plain blocks drew 10 of 10 on develop, and card text changed the rate); waits do not fix it. Inferred, not proved: Chrome puts the moved bar on a new compositor layer below the screen and has not rastered it at capture time. Kept `position: fixed`, the bar is drawn in every capture and only its offsets move. The fix then gives each moved element its old `style` attribute back inside the eval that `shoot_page` already runs after the capture, so a later step sees the real page.
Evidence (scratch fixtures, 390 x 900): an unconverted fixed bar draws at 836 to 900 and `100dvh` stays 900, so the browser does not resize; the same page without its sticky header drew 6 of 6 on develop; with it, develop drew 3 of 10; a two-frame wait 2 of 6; a ten-frame wait 1 of 10; scroll into view and back 10 of 10; `position: fixed` 15 of 15, also on a page scrolled 700 px, with rings near the bottom, and on an 8,945 px page. Without the restore, a second measure after a 300 px scroll put the bar below the page and a click on the bar failed; develop and the fix with the restore pass both.
Same cause: `shoot_page` is the only full-page capture (`grep '"--full"' .hooks`). The rings (`PAGE_SCRIPT` line 207) went missing with the bar on develop; the new test rings the bar. No earlier fix of this cause.
Single source: N/A — the change edits the one owner, `PAGE_SCRIPT` and its post-capture eval in `shoot_page`; no rule, value or type is copied.

## Decisions + authorization

Blockers: The second reader has not run. This builder may start no subagent, so the task owner runs the reader or allows one.
Handoff: Clarification
Authority: Autonomous — the task owner's brief for #1136 and owner message 5: "speed is now the priority (user)"; this builder does not push, open a PR or merge.

## Acceptance + steps

- [ ] A fixed bottom bar beside a sticky header is drawn in 10 of 10 measures: border, child and ring at the page bottom → `tests/test_browser.py::test_measure_draws_the_whole_bottom_bar_beside_a_sticky_header_every_time` passes; on develop the same test drew 0 of 10.
- [ ] Fixed bars at both edges stay placed once at each width → `tests/test_browser.py::test_capture_places_fixed_bars_once_at_their_edge` passes.
- [ ] A measure after a scroll keeps the page height, draws the bar, and the bar stays on screen for a click → `tests/test_browser.py::test_measure_after_a_scroll_keeps_the_page_height_and_the_bar_on_screen` passes on develop and with the fix; it fails without the restore.
- [ ] Logic: root cause recorded with code lines → N/A — no test can prove a diagnosis; Repository context names the lines and the rates, and the resize suggestion is not taken: waits did not help (2 of 6, 1 of 10), and a resize changes parts sized by the screen height.
- [ ] Logic: shoot_page adds no process, call or wait → N/A — no test can count work that is absent; the diff removes one style property, saves each moved element's `style` attribute in the page script, and puts it back inside the existing post-capture eval: 0 added processes, 0 added agent-browser calls, 0 waits.

## Baseline + execution

Result: Passed
Evidence: develop 491e4afc33094404d6bd64ca60081999210e37a5 passed CI: Hard Eng https://github.com/sgaabdu4/hard-eng/actions/runs/48485398270 and Canary https://github.com/sgaabdu4/hard-eng/actions/runs/48485398248. The new test failed on that code, 0 of 10 (test commit 271a96b66, before the rebase).
Execution: one builder in this worktree: failing test, plan, fix, rebase onto origin/develop, then `check --static`, `check --quick`, one `challenge` round on the final head, a closing round only on its fixes, and the Complete check with `--base origin/develop`.

## Risks + recovery

A fixed element stays fixed with an offset past the screen during the capture; Chrome could stop drawing such layers in a later shell. Recovery: the new test fails at the pinned shell bump, and the scroll-into-view variant (10 of 10) is the known fallback. If a capture step fails after the move, the moved elements keep their capture offsets until the page reloads, as the absolute offsets did on develop.
Not checked: a rerun of the project pages that missed the bar; the task owner can rerun one with this branch.

## ux_reference

N/A — no screen of a project changes; the change affects only the pictures that `browser capture` takes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the browser test above drives the real pinned headless shell.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending
