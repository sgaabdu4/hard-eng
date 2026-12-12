# A change to any hook file that a capture runs or embeds makes old captures stale

Status: Complete

## Outcome + scope

A capture record stays current at the head only while no file that took it changed. `ui_measure.py` embeds the script text of `ui_tells.py` and calls `secret_text.py` to drop secret query pairs from the recorded route, but neither file is in `capture_fresh.TAKING_FILES`, so an edit to either keeps old captures current. Both join the list. The test that keeps the list equal to the hook files a capture runs now also records each hook module that the capture imports, so a module that only gives a constant counts, and it captures an address with a query, so the route scrub runs.
Journeys: N/A — no product user journey; `browser capture` is an agent tool command.

## Sources + coverage

Sources: the coordinator's follow-up task of 12 Dec (the base fault found in PR #1205's closing review), read in full
Reviewer: N/A — one short task message, read in full
Deliverables: None
Review declined: .hooks/capture_fresh.py:12 .hooks/gate_config.py:909 .hooks/project_files.py:271 tests/test_capture_freshness.py:501 a capture with `--state` reads the role configuration through `gate_config.parse_config` and `project_files.parse_project_text`, which are not taking files :: those parsers decide whether a capture is refused for landing on its sign-in page, not what a kept capture holds; both are large shared files, and as taking files every config code edit would retake every capture
Review declined: tests/test_capture_freshness.py:444 tests/test_capture_freshness.py:19 .hooks/ui_measure.py:853 the recorder would miss `ui_tells.py` if a later edit moved the `TELLS_JS` import to the top of `ui_measure.py` :: that edit makes the coverage test fail at once, which names the file to keep; no real run gives a wrong result today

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

- [x] A change to the tells script or the secret scrub voids a capture → `tests/test_capture_freshness.py::test_a_change_to_the_shape_script_voids_a_capture`
- [x] The taking files are the hook files that a capture runs or imports → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`
- [x] Regression: a `ui_tells.py` or `secret_text.py` edit keeps a carried capture current; `tests/test_capture_freshness.py::test_a_change_to_the_shape_script_voids_a_capture` fails before the fix in `.hooks/capture_fresh.py` and passes after it

Estimated commits: 3 (the red tests, the fix, the plan at Complete).

## Baseline + execution

Result: Passed
Evidence: Base develop `6e3f195a8`. The red commit fails 3 tests for the stated reason: the two new cases of `test_a_change_to_the_shape_script_voids_a_capture`, and the coverage test, whose reached set had exactly `.hooks/ui_tells.py` and `.hooks/secret_text.py` beyond the list (scratch log `red-1.log`). After the closing review, the two new cases no longer assert list membership first: on the code before the fix they reach the freshness check and fail because the carried capture still counts (`red-2.log`), and they pass with the fix.
Execution: the task owner builds it alone; a red test commit, then the fix commit; focused tests, static checks, `hook_work.py`, `challenge --local` and the Complete check run at the end.

## Risks + recovery

Each project's captures go stale once more after the first release that edits either file. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: The 7 test files that read the taking files (`tests/test_capture_engine_pins.py`, `tests/test_capture_freshness.py`, `tests/test_capture_report_folder.py`, `tests/test_equal_tree_carry.py`, `tests/test_look_untouched.py`, `tests/test_ui_drift.py`, `tests/test_update_keeps_captures.py`): 188 passed. Semgrep with `p/python`, `performance.yaml` and `python.yaml` on `.hooks/capture_fresh.py`: 0 findings. The closing review, hook work and the Complete check run on the head of this plan; their results are in the PR.
E2E: N/A — Hard Eng commands with no user journey; the tests run the real `browser capture` command on a served page.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: (1) Escaped bug on develop, `ui_tells.py` and `secret_text.py` were left out of the taking files because the coverage test saw only function calls on a page with no query → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`, which now records imports and captures an address with a query.

Delivery target: Merge
Delivery: Pending — required remote proof.
