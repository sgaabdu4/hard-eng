# Capture and measure faults, batch C

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request for the fault push
Follow-up: None — each fault is fixed at its one owner; the rows below say which ones wait for another branch.

## Outcome + scope

A list that shows less than one row now fails the measure step. Rows that open a detail page must show a cue. Captures can show a full data state. The other capture and measure faults of the batch are fixed at their owners. Non-goals: files owned by branches in flight (see Limits); #954 and #959 (wave 3).
Journeys: N/A — no product user journey; these are agent tool commands and page measures.

## Sources + coverage

Sources: owner message 1 (the batch brief, word for word in the scratch `owner-messages.txt`), read in full; hard-eng issue #1088 (with the maintainer comment "Third gap"), read in full; hard-eng issue #945, read in full; hard-eng issue #947, read in full; hard-eng issue #957, read in full; hard-eng issue #958, read in full; hard-eng issue #965, read in full; hard-eng issue #974, read in full; hard-eng issue #989, read in full; hard-eng issue #1036, read in full; hard-eng issue #1041, read in full; hard-eng issue #1044, read in full; hard-eng issue #1082, read in full
Reviewer: Pending
Deliverables: None

- Owner message 1, #1088 spec 1, a short scroll box fails the measure with its visible height and its first row's height: In scope — a new measured finding in the page script (owner `.hooks/ui_rows.py`, which the measure already loads); red test on a generic fixture page, near miss with two whole rows
- Owner message 1, #1088 spec 2, captures show a full data state: In scope — as rule text only (`.agents/skills/he-plan/references/ux.md` Capture field). Hard Eng has no capture-data declaration: a project fills its pages through its own local seed data (env-config reference) and a plan names the route and state. A machine check of the plan field belongs to `plan_*`, a file in flight, so it waits
- Owner message 1, #1088 spec 3, a cue on rows that open a detail page: In scope — search found no rule that reads a cue (`press-style` in `ui_flash.py` reads press feedback of buttons; `chosen-row` in `ui_rows.py` reads a selected fill). The new finding goes beside `chosen-row` in `ui_rows.py`; the first test proves the existing rules miss the case
- Owner message 1, #1088 spec 4 and the rule "an update never changes what blocks a PR": In scope — one red row on a pure-update fixture; its owner files (`update*`, `gate_*`) are in flight, so this row waits for the owner's word (see Limits)
- #945 surrogate pairs in the 30-unit cut: In scope — one shared cut by code point, in `ui_shape.py` and its 5 sites in `ui_measure.py`
- #947 unapproved client reports block look and push: In scope — `capture_fresh.screen_neutral` and the client-report skill text; touches no file of `TAKING_FILES`, so it may ship on the second branch
- #957 near-edge pairs a select's edge with an initials tile: In scope — page script in `.hooks/ui_alignment.py`
- #958 inline style props in Satori and react-pdf files: Later — owner `ui_atomic.py`, a file in flight; reported to the task owner
- #965 no hint that the local server is not running: In scope — `.hooks/browser.py` capture
- #974 browser namespace folders never removed: In scope — `.hooks/browser.py` (`checkout_space`) and the caller that reaches the real tool
- #989 a tool pin change retakes every capture: In scope — `.hooks/capture_fresh.py` and the record writer in `.hooks/ui_measure.py`; its commits are in the release
- #1036 rule text names fewer exemptions than the code applies: Later — owner `ui_whole.py`, a file in flight; reported to the task owner
- #1041 findings do not name both elements or the skipped ones: In scope — `.hooks/ui_alignment.py` and `.hooks/ui_measure.py` page scripts, with no extra work per element
- #1044 one browser no-reply error fails a capture round: In scope — `.hooks/browser.py` capture
- #1082 PDF, route handler and next/og code judged as screens: In scope in part — `.hooks/ui_exempt.py` (a route handler file is server code, a file that uses `ImageResponse` is image code); the kinds that follow imports across files need `ui_whole.py` (in flight), so they wait

## Repository context

Owners: `.hooks/ui_rows.py` (row page scripts), `.hooks/ui_measure.py` (table, page script, record), `.hooks/ui_alignment.py` and `.hooks/ui_shape.py` (edge and shape scripts), `.hooks/browser.py` (capture, sessions), `.hooks/ui_exempt.py` (exempt kinds), `.hooks/capture_fresh.py` (what makes a capture stale).
Release: every file of `capture_fresh.TAKING_FILES` that changes makes every project retake its captures, so those changes ship in one release. Files of the list that change: `ui_measure.py`, `ui_rows.py`, `ui_shape.py`, `ui_alignment.py`, `browser.py`, `ui_exempt.py`. Files outside the list that may ship on a second branch: `capture_fresh.py` (#947), the skill text rows. #989 removes `tool_setup.py` from the list, so later pin bumps stop forcing retakes.
Size: `browser.py` has 999 lines and `ui_measure.py` 975; the limit is 1000. #965, #974 and #1044 move session code to a new module before they add code; the new module joins `TAKING_FILES`.
Same cause: the five cut sites of #945 share one helper. #1041 and #1088 add no work per element.

## Decisions + authorization

Blockers: None for the rows marked In scope
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Limits

- Commit cap: hand back at about 60 commits; the estimate below is 43.
- Files in flight, not changed here: `gate_runner`, `gate_config`, `agent_hooks`, `plans`, `plan_*`, `ship_*`, `update*`, `ui_library`, `ui_atomic`, `ui_whole`, `delivered_wait`, `perf_split`, `turn_rules`, `turn_text`, `command_guard`, `guard_copy`, `hook_chain`, `polling`, `project_files`.
- `tool_setup.py`: not changed here. If the #1033 builder changes it, that change joins this release.

## Acceptance + steps

- [ ] #1088 a short scroll box fails the measure, with its visible height and its first row's height → a measure test on a generic page (three cards, then a box with `overflow-y: auto` holding 12 rows); near miss: a box with two whole rows passes
- [ ] #1088 a repeated row that opens other content shows a cue → a measure test: rows with no cue fail and name the row and its target; near miss: rows with a chevron pass
- [ ] #1088 a plan names a full data state → rule text in `ux.md`, offset in the same file; `tests/test_skill_links.py` and `biome ci` pass
- [ ] #1088 an update never changes what blocks a PR → one red row on a pure-update fixture; waits for the owner's word
- [ ] #945 text with surrogate pairs is cut by code point → a test with math-italic text and an emoji at the cut point; near miss: ASCII keeps the same cut
- [ ] #947 an unapproved report folder does not block look → a test that fails today; near miss: another untracked file still blocks
- [ ] #957 an initials tile is a lead and pairs with no select edge → the existing initials-tile test changes first; near miss: tiles that do not line up with a neighbouring list still give a finding
- [ ] #965 capture against an address with no server gives one line → a test with no server; near miss: a running server captures as now
- [ ] #974 a closed last session removes its namespace folder; a test run leaves the count unchanged → a test with a fake tool and a temporary home
- [ ] #989 a pin move of the shell or agent-browser makes a capture stale; any other pin move keeps it → two tests on a scratch repository
- [ ] #1041 each finding names both elements, both values and the limit; a skipped element is named once per capture → page tests; no extra work per element
- [ ] #1044 one no-reply error retries once with one line; two give exit 1; a plain step is never retried → a fake tool
- [ ] #1082 a route handler file is server code and a file that uses `ImageResponse` is image code → tests in the exempt kinds; near miss: a screen file stays a screen
- [ ] Logic: no more work per hook → counted work (process starts, imports, opens, regex compiles, calls) inside the real `check` scopes, head against base

Estimated commits (red test and fix each unless noted): #1088 spec 1: 3; spec 2: 2; spec 3: 3; spec 4: 2; #945: 3; #947: 3; #957: 3; #965: 3 (plus 1 module split for #965, #974 and #1044); #974: 4; #989: 4; #1041: 4; #1044: 3; #1082: 3; plan records: 2. Total 43.

## Baseline + execution

Result: Passed
Evidence: Base develop `386705e35`; no code has changed yet, so no test result exists. Each failing test comes before its fix.
Execution: one builder; #1088 first, then the order of the brief.

## Risks + recovery

`browser.py` and `ui_measure.py` sit at the 1000 line limit; a split is the first commit that needs room. The debt record row of #1088 needs the debt branch on develop.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool commands with no user journey.
Real service: N/A — no deployed service is involved.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
