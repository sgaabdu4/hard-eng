# A state that the base cannot reach gets a recorded exit from the base capture, and the Surface reader keeps routes after "rendered by"

Status: Draft

## Outcome + scope

The push check passes a new UI state whose click control is absent at the base, only on a recorded failed replay of the same steps at the base; every finding in such a state counts as new; a hand-made measured base record with a click on another control no longer matches; and the `Surface:` reader reads or refuses each route after the first "rendered by", never drops it. Non-goals: #1457, #1468 and #1470 (a separate plan), and any change to rule text in skills.
Journeys: N/A — no user-facing journey; Hard Eng's capture records, push check and plan reader change.

## Sources + coverage

Sources: the coordinator's planner brief `coordinator-brief.md`, read in full; the coordinator's priority change in this session (slice 1 only, plan and build), read in full; the coordinator's pause of runs in this session, read in full; the coordinator's answers to the planner's five notes in this session, read in full; issue #1462 with its comment of 17 Dec, read in full; issue #1473, read in full; closed issues #946 and #1045 with their comments, read in full; issues #1457, #1468 and #1470, read in full, then excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), in the priority change of this session, which moves them to a separate plan
Reviewer: Pending — the coordinator starts the second reader on the plan commit.
Deliverables: None

- #1462 push side, the push check refuses a new state whose control the base lacks: In scope — a changed screen whose head state has a matching absent record at the base passes the push check
- #1462 design guard, a missing base record alone never opens the exit: In scope — with no absent record, or one that differs in steps, start route, width, height, start scripts, commit or tree state, the push check refuses as today
- #1462 design guard, a record form for "this step's control is absent at the base": In scope — `browser capture --states` with a click on a selector that the page lacks writes an absent record at each width
- #1462 design guard, every finding in an absent state counts as new (R1): In scope — every finding in a state absent at the base is new
- #1462 design guard, a hand-made base record with a click on another control must not match (R3): In scope — a measured base record with a click on another control does not match a measured head record
- #1462 first side, an old frame finding seen in a head-only state (R4): Proposal — it does not stay old: a finding's label key and its element path do not prove the same element across two states, since a click can draw a new view under the same route, and `_same_position_state` already refuses position proof across different state keys for this reason; so the proof can be gamed and R1 wins; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); brief ruling R4: "If that proof can be gamed, R1 wins."
- #1462 R3, what old records do: Proposal — two measured records compare click digests only when both carry them, so an old record keeps its meaning and an old pair matches by verbs as today; limit: a base record from an older Hard Eng still matches by verbs until the base has this release; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); brief ruling R3: "Decide how (for example a selector digest in the measured record) and say what old records do."
- #1473, routes after the first "rendered by" are dropped with no message: In scope — reads `/a`, `/b` and `/c`
- #1473 and R5, never a silent drop: In scope — a comma item that starts with a route after "rendered by" is refused with the documented form
- #1473 same cause, a route read with a trailing `;`: In scope — a route token that ends in `;` is read without it
- R5, no installed plan form that is read today changes its result: In scope — every Surface line of the local installed plans reads as today, except lines that drop a route today or end a route with `;`
- Limit, hooks no slower: In scope — a head with a matching base capture reads no absent record
- Limit, files at or under 1,000 lines: In scope — each changed file stays at or under 1,000 lines

## Repository context

Owners: `.hooks/ui_plan_owner.py:111` (`surface_routes_or_problem` breaks at the first "rendered by" item, line 125; `_surface_items` splits at commas and "and" only, line 91); `.hooks/ui_regress.py:601` (`_screen_problem` refuses when `_base_record` gives None, line 615); `.hooks/ui_regress.py:369` (`_same_screen` compares route, width, height, step verbs and `_state_key`); `.hooks/ui_regress.py:225` (`_state_key` gives `("measured",)` for a measured record, so only verbs compare); `.hooks/ui_regress.py:488` (`old_finder` asks for a base capture only when the head has findings); `.hooks/browser_states.py:110` (`take_steps` raises through `browser.require`, line 450, and keeps no record); `.hooks/browser_states.py:276` (`capture_stepped_page`); `.hooks/browser_notes.py:267` (`record_action` notes the verb only); `.hooks/browser.py:640` (`shoot_page` keeps the verbs as `steps`); `.hooks/ui_measure.py:941` (`write_record`); `.hooks/ui_proof.py:206` (`_capture_files` keeps only records with `sha256` and `image`, so a record with neither is unseen by every current reader). The caller is `ui_needs._web_evidence` (`.hooks/ui_needs.py:232`), in the push check and `ship ready`; `delivered` reaches `old_finder`, not `regress_problem`.
Same cause: #946 fixed routes after a description and in backticks, and helped; its comment added the refusal for a Surface line with no route. Searched every reader of the Surface line (`ui_needs._plan_routes`, `ui_proof.ship_problem`, `local_ui_proof._unchanged_routes`): all three call `surface_routes_or_problem`, so the one fix reaches all. A second form of the same cause is fixed here: a route token that ends in `;` is read with the `;` today (2 of 859 local Surface lines); the coordinator ruled the changed result a correction, as `/a;` is never a real route. For #1462, the refusal comes from the one base search, `_base_record`; `old_finder` and `_screen_problem` both call it, and both get the absent check.
Single source: the absent record form has one writer (`browser_states`) and one reader (`ui_regress`); the regress tests build records with that writer, not by hand. The click digest has one writer (`browser_notes`) and one reader (`ui_regress._same_screen`).

## Decisions + authorization

Blockers: Reviewer: Pending — the coordinator's second reader reads the plan at be7edf888d, and its list has not come back. Baseline: Pending — the coordinator paused every test run on this machine, so no baseline or focused test has run yet.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief and priority change in this session: plan and build slice 1 on `fix/capture-states-1217` from `origin/develop`, commit, do not push. This is a normal plan, not the `Hotfix:` form: the change needs more than 6 files.

## Acceptance + steps

Design, absent record: after a click step of `browser capture --states` fails, the capture asks the tool `get count <selector>`; only an answer of exactly `0` writes `<name>-<width>.json` with `absent: {"step": <index>}`, the width, height 900, commit, tree state, engine, the replay (through `keep_replay`, with its secret rules) and the start scripts, and no `image` or `sha256`. It never probes before the click. A failed count or any other answer keeps today's error. The page line names the step and the widths, and the command exits 1.
Design, match: an absent record matches a head record when both have a replay with steps; `_replay_opening` is equal and not None; `_state_key` is equal; width, height and start scripts are equal; the record's step is a click inside the steps; and its commit is a clean commit at or before the base (`clean_commits`, then `capture_current`). Route is not compared, as a failed click never reaches the head's landed route. A replay with no URL gives no exit.
Design, #1473: items before the first item that starts with "rendered by" read as today. From that item on, each item splits at `; ` outside backticks. A part after `; ` that starts with a route is read, unless the route is already in the list. The first part of an item that starts with a route is refused.

- [ ] Regression: the line `Surface: Existing — /a, rendered by app/a.tsx; /b, rendered by app/b.tsx; /c, rendered by app/c.tsx` reads `/a`, `/b` and `/c`; a route that a later part repeats is not added again; every case of `test_a_surface_line_gives_every_route_after_a_description_and_inside_backticks` keeps its result, `/products;view=grid` included → `tests/test_ui_capture_match.py::test_a_surface_line_reads_a_route_after_each_rendered_by_part` fixes `.hooks/ui_plan_owner.py`
- [ ] Regression: a comma item that starts with a route after "rendered by" is refused with the documented form, in `look prepare` and in `ship` → `tests/test_look_prepare.py::test_look_prepare_stops_on_a_route_item_after_rendered_by` + `tests/test_ui_capture_match.py::test_a_route_item_after_rendered_by_is_refused_by_ship` fixes `.hooks/ui_plan_owner.py`
- [ ] Regression: a route token that ends in `;` is read without it; `/a;b` and `/products;view=grid` keep their `;` → `tests/test_ui_capture_match.py::test_a_route_token_that_ends_in_a_semicolon_is_read_without_it` fixes `.hooks/ui_plan_owner.py`
- [ ] Logic: every Surface line of the local installed plans reads as today, except lines that drop a route today or end a route with `;` → a read-only run of the old and new reader over each local Surface line; the PR gives only the counts.
- [ ] Regression: `browser capture --states` with a click on a selector that the page lacks writes an absent record at each width, keeps no image and exits 1; a click with a selector that the tool cannot read keeps today's error and writes no record → `tests/test_browser_capture_states.py::test_a_click_on_a_control_the_page_lacks_writes_an_absent_record` fixes `.hooks/browser_states.py`
- [ ] Regression: a changed screen whose head state has a matching absent record at the base passes the push check; with no absent record, or one that differs in steps, start route, width, height, start scripts, commit or tree state, the push check refuses as today → `tests/test_ui_regress_absent.py::test_a_state_absent_at_the_base_passes_the_push_check` + `tests/test_ui_regress_absent.py::test_an_absent_record_that_differs_does_not_open_the_exit` fixes `.hooks/ui_regress.py`
- [ ] Regression: the refusal for a changed screen with no base capture says to run the same states file at the base, which records a missing control, and gives the order: first update Hard Eng on the base branch, then rebase the branch, then take the base capture → `tests/test_ui_regress_absent.py::test_the_refusal_names_the_absent_record_exit` fixes `.hooks/ui_regress.py`
- [ ] Logic: every finding in a state absent at the base is new; `old_finder` names the state and the missing step (today it already blocks with a request for a base capture that cannot run, so this test guards the new message) → `tests/test_ui_regress_absent.py::test_every_finding_in_a_state_absent_at_the_base_is_new`
- [ ] Regression: a measured base record with a click on another control does not match a measured head record; two records that both lack the digest still match, as today → `tests/test_ui_regress_absent.py::test_a_measured_click_on_another_control_does_not_match` + `tests/test_capture_notes.py::test_a_measured_record_keeps_a_digest_of_each_click_target` fixes `.hooks/ui_regress.py`, `.hooks/browser_notes.py`, `.hooks/browser.py` and `.hooks/ui_measure.py`
- [ ] Logic: a head with a matching base capture reads no absent record, and a plain record never compares click digests → `tests/test_ui_regress_absent.py::test_a_matched_base_reads_no_absent_record` + `tests/test_ui_regress_absent.py::test_plain_records_compare_no_click_digest`; `uv run python hook_work.py --base origin/develop` gives head at or under base for each entry.
- [ ] Logic: each changed file stays at or under 1,000 lines → `wc -l` on the changed files.

Commit order: this plan; the two #1473 tests; the trailing `;` test; the #1473 fix; the trailing `;` fix; the other tests; the absent record writer; the click digest writer; the reader in `ui_regress`.

## Baseline + execution

Result: Pending
Evidence: Pending — the coordinator runs `check` and the gates; the builder may run focused tests only after the coordinator's "resume".
Execution: one builder (this session), no subagents. Each code-defect review runs through `challenge`, which the coordinator starts.

## Risks + recovery

- The base checkout runs its own `.hooks`, so a base without this release writes no absent record. Recovery: the refusal says to update Hard Eng on the base branch and rebase first.
- A head selector that names a new attribute on an old control gives an absent record at the base, and that state skips the cut and cover compare. Its findings still all count as new. Recovery: none in code; the review and the plan's `Surface:` route keep it visible.
- An old measured record with no click digest still matches by verbs. A record that this release writes always carries the digest.
- A failed click waits for the tool's own timeout at each width before the count runs. The browser test reports the time.

## ux_reference

N/A — nonvisual work: Hard Eng has no screen; only its capture records and checks change.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the real-browser capture test above is the record-form proof.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call changes.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
