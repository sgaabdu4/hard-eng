# A change to any hook file that a capture runs or embeds makes old captures stale

Status: Ready

## Outcome + scope

A capture record stays current at the head only while no file that took it changed. `ui_measure.py` embeds the script text of `ui_tells.py` and calls `secret_text.py` to drop secret query pairs from the recorded route, but neither file is in `capture_fresh.TAKING_FILES`, so an edit to either keeps old captures current. Both join the list. The test that keeps the list equal to the hook files a capture runs now also records each hook module that the capture imports, so a module that only gives a constant counts, and it captures an address with a query, so the route scrub runs.
Journeys: N/A — no product user journey; `browser capture` is an agent tool command.

## Sources + coverage

Sources: the coordinator's follow-up task of 12 Dec (the base fault found in PR #1205's closing review), read in full
Reviewer: N/A — one short task message, read in full
Deliverables: None

- The coordinator's task, a change to `ui_tells.py` must make a carried capture stale: In scope — A change to the tells script or the secret scrub voids a capture
- The coordinator's task, a change to `secret_text.py` must make a carried capture stale: In scope — A change to the tells script or the secret scrub voids a capture
- The coordinator's task, derive the taking files from what the capture code imports or embeds if that is cheap, one owner: Proposal — the list stays the one owner and the coverage test derives the set from a real capture, now with imports as well as calls; deriving the list at check time would read the capture code's imports on each freshness check, which adds hook work; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The coordinator's task, the coverage test must see a module that gives only script text or runs only for some pages: In scope — The taking files are the hook files that a capture runs or imports

## Repository context

Owners: `.hooks/capture_fresh.py` (`TAKING_FILES`, `screen_neutral`); `.hooks/ui_measure.py` (embeds `ui_tells.TELLS_JS`; `_secret_pair` imports `secret_text`); `tests/test_capture_freshness.py` (`reached_hook_files`, `test_the_taking_files_are_the_hook_files_that_run_in_a_capture`).
Same cause: the coverage test watched only function calls, so a module read for a constant, or a module that runs only for an address with a query, was never seen.
Single source: `capture_fresh.TAKING_FILES` stays the one list; `.agents/skills/he-ship/references/checks.md` names the rule and points at no file list.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task: "Better than a hand list if cheap: derive the taking files from what the capture code imports or embeds, one owner; if that is not small, add the two names."

## Acceptance + steps

- [ ] A change to the tells script or the secret scrub voids a capture → `tests/test_capture_freshness.py::test_a_change_to_the_shape_script_voids_a_capture`
- [ ] The taking files are the hook files that a capture runs or imports → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`

Estimated commits: 3 (the red tests, the fix, the plan at Complete).

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: the task owner builds it alone; a red test commit, then the fix commit; focused tests, static checks, `hook_work.py`, `challenge --local` and the Complete check run at the end.

## Risks + recovery

Each project's captures go stale once more after the first release that edits either file. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng commands with no user journey; the tests run the real `browser capture` command on a served page.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
