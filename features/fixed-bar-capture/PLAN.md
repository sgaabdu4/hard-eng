# A full-page capture draws a fixed bottom bar every time

Status: Complete

## Outcome + scope

`browser capture` and `browser measure` draw a `position: fixed` bottom bar, its border, its contents and its ring at the page bottom in every full-page picture, also on a page with a sticky element, and give each moved fixed element its own style back after the capture. Non-goals: a pixel check after the capture, a screen resize, a wait, a new agent-browser pin, and any change to measuring.
Journeys: N/A — no user screen or message changes; the change is inside the capture script of a developer command.

## Sources + coverage

Sources: issue #1136 body and its correction comment, read in full; the task owner's brief for #1136, read in full; task owner messages 1 to 10 (their project names, page names, paths, SHAs and sizes stay out of this plan, and message 7 lets this builder start the second reader), read in full
Reviewer: A second reader (Codex, GPT 6.2 Sol, high) read only the three sources and this plan. It found 15 points: owner messages 1 and 7 missing from Sources; no rows for the false look finding, the project page groups, the real-page rerun, the privacy rule, the builder rules, the owner handback and the issue's flat-color check; row quotes that did not match their acceptance lines; no lines for the conditional loud failure, the gates and the resize suggestion; the added-work count not in a Proposal row; two kept-behavior tests with no source. Repaired: each point has a row and a line below. The builder checked the repair diff; no second reader round (owner message 7).
Deliverables: None

- Fixed bottom bar drawn in every full-page capture of a page taller than the screen (issue, brief): In scope — the bar's border, child and ring are drawn in 10 of 10 measures with the fix
- The look reviewer's false blank-strip finding, which a dispute cannot clear (issue, brief): In scope — the bar's border, child and ring are drawn in 10 of 10 measures with the fix
- Red proof as a rate, k of N with N at least 10, on a static HTML fixture in the tests (brief item 2): In scope — on a static HTML test page taller than the screen, with a sticky header and a fixed bottom bar
- Green proof, N of N with the same N (brief item 3): In scope — drawn in 10 of 10 measures with the fix, and in 0 of 10 on develop
- Project pages that missed the bar in every try, and pages that drew it only on a later try (owner messages 2 and 3; names kept out): In scope — on a static HTML test page taller than the screen, with a sticky header and a fixed bottom bar
- A rerun of one such project page with this branch (owner message 7): Later — client, owner message 7: the client team confirms it on the release; the scratch try is in Verification.
- Root cause named with code lines (brief item 1): In scope — brief item 1, root cause named with code lines
- Loud failure with a plain message if the fix is not deterministic (brief item 4): In scope — brief item 4, loud failure only if the fix is not deterministic
- Issue suggestion, a measured visible fixed element whose box is one flat color fails the capture: In scope — brief item 4, loud failure only if the fix is not deterministic
- Issue suggestion, the screen height set to the page height and a wait of two frames: Proposal — not taken: a two-frame wait drew 2 of 6 and a ten-frame wait 1 of 10 in scratch runs, and a resize changes parts sized by the screen height; the fix keeps the bar fixed instead; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Work added in `shoot_page`, counted (brief item 5): Proposal — a capture that succeeds adds 0 processes, 0 agent-browser calls and 0 waits; in the page, one `style.cssText` read per moved fixed element inside the existing page script, and one `style.cssText` write or `removeAttribute` per moved element inside the existing post-capture eval; these two steps also run where develop is right; a capture that stops with an error after the move adds one `eval` call that gives the elements back; nothing else is added; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Develop behavior that is right stays right: bars at both edges, a measure after a scroll, a click on the bar after a measure, also on a page whose policy blocks style attributes and after a measure that stops with an error: Proposal — four tests keep it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Gates (brief item 6, owner messages 5 to 7): In scope — brief item 6 and owner message 7, gates in this order
- No client names, paths, SHAs, PR numbers or screen texts in tracked files (brief): In scope — brief privacy rule, no client names, paths, SHAs, PR numbers or screen texts
- Builder rules and stage rules (brief, owner messages 1 and 4 to 10): In scope — brief limits and owner messages 1 and 4 to 10, builder rules
- Owner handback (brief, owner messages 4 to 7): In scope — owner handback: the root cause in one message as soon as known

## Repository context

Owners: `.hooks/browser.py` `PAGE_SCRIPT` (lines 168-184) moves each fixed element in view to its page edge; `shoot_page` (line 770) then runs agent-browser `screenshot --full`. agent-browser 0.45.0 `cli/src/native/screenshot.rs` lines 235-267 send one `Page.captureScreenshot` with the `Page.getLayoutMetrics` content size as the clip and `captureBeyondViewport: true`, with no screen resize.
Root cause: the script changes the bar to `position: absolute` just before the capture. In the missed pictures the bar's box is one flat fill of the bar's background color, with no border, no contents and no ring. In the project the bar's background is the page color, so the picture shows a blank strip. Proved by rates: a sticky element is needed for the miss, but not enough (a sticky page with plain blocks drew 10 of 10 on develop, and card text changed the rate); waits do not fix it. Inferred, not proved: Chrome puts the moved bar on a new compositor layer below the screen and has not rastered it at capture time. Kept `position: fixed`, the bar is drawn in every capture and only its offsets move. The fix then gives each moved element its old inline style back through `style.cssText` inside the eval that `shoot_page` already runs after the capture, and in one more eval when a capture step stops with an error, so a later step sees the real page. `setAttribute('style')` is not used: a page whose policy blocks style attributes refuses it.
Evidence (scratch fixtures, 390 x 900): an unconverted fixed bar draws at 836 to 900 and `100dvh` stays 900, so the browser does not resize; the same page without its sticky header drew 6 of 6 on develop; with it, develop drew 3 of 10; a two-frame wait 2 of 6; a ten-frame wait 1 of 10; scroll into view and back 10 of 10; `position: fixed` 15 of 15, also on a page scrolled 700 px, with rings near the bottom, and on an 8,945 px page. Without the restore, a second measure after a 300 px scroll put the bar below the page and a click on the bar failed; develop and the fix with the restore pass both.
Same cause: `shoot_page` is the only full-page capture (`grep '"--full"' .hooks`). The rings (`PAGE_SCRIPT` line 207) went missing with the bar on develop; the new test rings the bar. No earlier fix of this cause.
Single source: N/A — the change edits the one owner, `PAGE_SCRIPT` and its post-capture eval in `shoot_page`; no rule, value or type is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the task owner's brief for #1136, owner message 5: "speed is now the priority (user)", and owner message 7: "Decision: option 2. Start one second-reader subagent yourself"; this builder does not push, open a PR or merge.

## Acceptance + steps

- [x] Brief items 2 and 3: on a static HTML test page taller than the screen, with a sticky header and a fixed bottom bar, the bar's border, child and ring are drawn in 10 of 10 measures with the fix, and in 0 of 10 on develop → `tests/test_browser_fixed_bars.py::test_measure_draws_the_whole_bottom_bar_beside_a_sticky_header_every_time` passes; on develop it fails with "0 of 10 captures drew the bar".
- [x] Proposal row "Develop behavior that is right stays right", bars at both edges: fixed bars at both edges stay placed once at each width → `tests/test_browser.py::test_capture_places_fixed_bars_once_at_their_edge` passes.
- [x] Proposal row "Develop behavior that is right stays right", a measure after a scroll and a click: a measure after a scroll keeps the page height and draws the bar, and the bar stays on screen for a click → `tests/test_browser_fixed_bars.py::test_measure_after_a_scroll_keeps_the_page_height_and_the_bar_on_screen` passes on develop and with the fix; it fails without the restore.
- [x] Proposal row "Develop behavior that is right stays right", a page whose policy blocks style attributes: the bar gets its style back and stays on screen for a click → `tests/test_browser_fixed_bars.py::test_measure_gives_the_bar_its_style_back_on_a_page_that_blocks_style_attributes` passes; it failed with a `setAttribute` restore.
- [x] Proposal row "Develop behavior that is right stays right", a measure that stops on a missing ring: the bar goes back and stays on screen for a click → `tests/test_browser_fixed_bars.py::test_a_measure_that_stops_on_a_missing_ring_gives_the_bar_back` passes; it failed when only a successful capture ran the restore.
- [x] Logic: brief item 1, root cause named with code lines → N/A — no test can prove a diagnosis; Repository context names the lines and the rates.
- [x] Logic: brief item 4, loud failure only if the fix is not deterministic → N/A — no check is built: the brief asks for it only "If the fix cannot be made deterministic", and the fix drew the bar in 10 of 10 test measures and 15 of 15 scratch captures.
- [x] Logic: brief item 5, the work added in `shoot_page` → N/A — no test can count absent work; the counts are in the Proposal row "Work added in `shoot_page`, counted".
- [x] Logic: brief item 6 and owner message 7, gates in this order: focused tests, `check --static` once, `check --quick`, one `challenge --local` round at the final head plus one closing round on its fixes only, then the Complete check without `--full` → N/A — gate runs, not tests; each command's log and exit code are in Verification.
- [x] Logic: brief privacy rule, no client names, paths, SHAs, PR numbers or screen texts in tracked files or commit messages → N/A — a search, not a test: the branch diff and its commit messages, searched for the client's names and paths, hold none; the result is in Verification.
- [x] Logic: brief limits and owner messages 1 and 4 to 10, builder rules: reading and planning before stage 2; each fix after its failing test, in its own commit; the plan Ready before the fix commit; rebases onto the newest origin/develop, last 573a1a2b0 (owner messages 8 to 10), with the test fixup squashed; no `--no-verify`, hooksPath change, suppression, skip marker or lowered limit; no load waits or sleep loops; each background command under 100 minutes; free disk checked before each run and never under 15 GiB; one browser at a time; no push → N/A — process rules; the commit list and the logs show them.
- [x] Logic: owner handback: the root cause in one message as soon as known (message 4); one line when the last shipped-file commit lands (messages 5 and 6); then head SHA, commit count, root cause, red and green rates, each check with its log and exit code, and anything not checked (brief, message 7); the handover note kept current (brief) → N/A — messages to the task owner, not repository behavior.

## Baseline + execution

Result: Passed
Evidence: develop 491e4afc33094404d6bd64ca60081999210e37a5 passed CI: Hard Eng https://github.com/sgaabdu4/hard-eng/actions/runs/48485398270 and Canary https://github.com/sgaabdu4/hard-eng/actions/runs/48485398248. The new test failed on that code, 0 of 10 (test commit 271a96b66 before the rebases, now fa570ddb7).
Execution: one builder in this worktree, in the order of owner message 7: second reader and its repairs; plan Ready; the fix and the restore in one commit; rebases onto the newest origin/develop, last 573a1a2b0, with the test fixup squashed; focused tests; `check --static` once; `check --quick`; one `challenge --local` round at the final head plus one closing round on its fixes only; the Complete check with `--base origin/develop --plan-stage Complete`, never `--full`.

## Risks + recovery

A fixed element stays fixed with an offset past the screen during the capture; Chrome could stop drawing such layers in a later shell. Recovery: the new test fails at the pinned shell bump, and the scroll-into-view variant (10 of 10) is the known fallback. A capture check or tool step that stops with an error gives the moved elements back; a timeout or a stopped run after the move leaves their capture offsets until the page reloads, as the absolute offsets stayed on develop.
Not checked: a rerun of a project page that missed the bar. A scratch clone of the project served the page, but its test sign-in never finished within 25 s, so the bar never rendered and no rate exists; the client team confirms it on the release (owner message 7).

## ux_reference

N/A — no screen of a project changes; the change affects only the pictures that `browser capture` takes.

## Verification

Result: Passed
Evidence: code head 04d38fded on origin/develop 573a1a2b0; each log named below is in the builder's scratch folder, outside the repository.
- Brief items 2 and 3: `test_measure_draws_the_whole_bottom_bar_beside_a_sticky_header_every_time` failed with "0 of 10 captures drew the bar" on develop code in three runs (red2.log, red3.log, red4.log), and passed 10 of 10 with the fix (green2.log) and at 04d38fded (focused7.log).
- Scroll guard: the test passed on develop (guard-dev.log), failed with the fix and no restore (guard-barefix.log), and passed with the fix and the restore (green3.log, focused7.log).
- Review round 1 (`challenge --local`, Codex, at 8fd2b6951, now b8439d450 after the last rebase): 5 findings, all repaired, none declined (challenge1.log). The style-src page test failed with the `setAttribute` restore (red-strict.log) and passed with the `cssText` restore (green-strict.log). The missing-ring test failed when only a successful capture ran the restore (red-missing-ring.log) and passed with the restore on error (green-missing-ring.log). The both-edges test now checks 768 px too, and the scroll test checks the live page height: 2 passed (review-tests.log). The `|| []` fallback is gone.
- Closing round at 04d38fded: "Independent review by codex at 04d38fded2d62e305821c9bf14e566220af2df0d: clean", exit 0 (challenge2.log).
- Focused tests at 04d38fded: the three browser test files and 11 capture test files, 386 passed, exit 0 (focused7.log). Before the review fixes, the 11 capture test files gave 350 passed, exit 0 (focused4.log).
- `check --static --base origin/develop --plan-stage Ready` at 8fd2b6951: exit 0, every gate PASS (check-static3.log). The first run failed HE-FILE-LENGTH, `.hooks/browser.py` at 1001 lines and `tests/test_browser.py` at 1036, exit 1 (check-static.log); the eval text became the `AFTER_CAPTURE` constant and the tests moved to `tests/test_browser_fixed_bars.py`. The second run, with no `--plan-stage`, stopped on the plan stage before any gate, exit 1 (check-static2.log).
- `check --quick --base origin/develop --plan-stage Ready`: exit 0 at 8fd2b6951 (check-quick.log) and at 04d38fded (check-quick2.log).
- Complete check: `check --base origin/develop --plan-stage Complete`, never `--full`, runs on the commit that sets this plan Complete; its log and exit code go to the owner handback.
- Develop moves: ba4eca586 changed `.hooks/gate_schedule.py` and `.hooks/reports.py` (static check reports, not the capture), and the fixed-bar tests ran after it (focused6.log, focused7.log); 573a1a2b0 changes no `.hooks` file and no browser test, so no rate rerun was needed (owner messages 9 and 10), and focused7.log ran on it.
- `check --static --base origin/develop --plan-stage Complete` at aa3103539, the code of this head: exit 0, every gate PASS, security 0 findings (check-static4.log).
- Privacy: the branch diff against origin/develop and every commit message, searched for the client's names, page names and paths: no hit.
- Work counts: the Proposal row "Work added in `shoot_page`, counted".
- Real page: Not checked; see Risks.
E2E: N/A — no user journey; the browser test above drives the real pinned headless shell.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: escaped bug from develop → `tests/test_browser_fixed_bars.py::test_measure_draws_the_whole_bottom_bar_beside_a_sticky_header_every_time` at the test gate, 0 of 10 on develop; the bare fix lost the page height and the click after a scroll → `tests/test_browser_fixed_bars.py::test_measure_after_a_scroll_keeps_the_page_height_and_the_bar_on_screen`; review round 1, a restore that a style-src policy refuses → `tests/test_browser_fixed_bars.py::test_measure_gives_the_bar_its_style_back_on_a_page_that_blocks_style_attributes`; review round 1, no restore after a failed step → `tests/test_browser_fixed_bars.py::test_a_measure_that_stops_on_a_missing_ring_gives_the_bar_back`; review round 1, the 768 px picture and the reference height not checked → `tests/test_browser.py::test_capture_places_fixed_bars_once_at_their_edge` and the scroll test above; review round 1, the `|| []` fallback → None — removed in this change; HE-FILE-LENGTH at the first `check --static` → None — the existing check caught it before any push; the ruff format fault in the first test commit → None — the format gate caught it before any push; the plan check refusals before Ready → None — the plan check caught each before Ready; the second reader's 15 points → None — the required second reader is that prevention; `check --static` stopped on the plan stage → None — the run with `--plan-stage Ready` ran every gate.

Delivery target: Merge
