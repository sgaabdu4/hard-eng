# The landing guards refuse each script with landing words again (#1716)

Status: Complete

## Outcome + scope

The guards for `gh` and `glab` refuse a script text that holds landing words, also one that only writes a text, as they did before pull request 1842. The script reader of that pull request goes out, because it is not ready. #1716 stays open. Non-goals: a new reader, another rule of the guards, other refusal texts.
Journeys: N/A — agents run a command; no person uses a screen or a message here.

## Sources + coverage

Sources: issue #1716, read in full; the plan `features/landing-words-as-data/PLAN.md` of pull request 1842, read in full; the coordinator's message of 24 Dec 2026, 04:16 UTC, read in full
Reviewer: A new reader tested the script reader by running it, after the merge. The result was that it is not ready to decide in a guard.
Deliverables: None

- Coordinator, "land a revert of pull request 1842 instead and leave #1716 open": In scope — every script text with landing words is refused
- #1716, case 1, the `grep` of a log file: In scope — a search, a view and a GET read with landing words pass
- #1716, case 2, "A script that only wrote issue texts to files was refused": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: "leave #1716 open"

## Repository context

Owners: `.hooks/merge_guard.py` (`merge_problem`) and `.hooks/gitlab_merge.py` (`glab_merge_problem`) give the refusal.
Same cause: both guards asked the one reader, so both lose the call.
Single source: the two guards go back to their text of commit `2e0aa2c73`. Paths searched: `.hooks`, `tests`, `features`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). The coordinator ruled the revert.
Decision: the tests of the reader stay as tests of the refusal. Each script that passed is now a row that must be refused, so a later reader starts from the full table.
Decision: a false stop is the smaller harm. The person writes the text with a file tool.

## Acceptance + steps

- [x] Regression: every script text with landing words is refused → `tests/test_program_text.py::test_every_script_text_with_landing_words_is_refused`. The fix changes `.hooks/merge_guard.py`, `.hooks/gitlab_merge.py`, `.hooks/program_text.py`.
- [x] Regression: the hook that runs before a command refuses such a script → `tests/test_program_text.py::test_the_command_hook_refuses_a_script_that_only_writes_a_text`. The fix changes `.hooks/merge_guard.py`.
- [x] Regression: the guards refuse a long script without reading it as Python → `tests/test_program_text.py::test_the_guards_refuse_a_long_script_without_reading_it`. The fix changes `.hooks/merge_guard.py`.
- [x] Logic: a search, a view and a GET read with landing words pass → `tests/test_merge_refusal.py::test_near_misses_and_a_recorded_merge_stay_allowed`

Removed test: tests/test_program_text.py :: test_a_script_that_only_holds_landing_words_is_no_landing :: the rule is gone; `test_every_script_text_with_landing_words_is_refused` holds each of its rows and proves the opposite
Removed test: tests/test_program_text.py :: test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused :: `test_every_script_text_with_landing_words_is_refused` holds each of its rows with the same assertions
Removed test: tests/test_program_text.py :: test_the_reader_loads_only_for_a_script_with_landing_words :: the reader is gone; `test_the_guards_refuse_a_long_script_without_reading_it` proves that no script is parsed
Removed test: tests/test_program_text.py :: test_a_passed_script_starts_no_program_and_writes_only_data_in_a_real_python :: no script passes any more

## Baseline + execution

Result: Passed
Evidence: On `60ac003be` 16 of the 210 tests of the changed test file fail, each because the script passes.
Execution: One builder: this plan, the failing tests, the fix.

## Risks + recovery

- Existing tests that call the changed functions: `tests/test_merge_refusal.py`, `tests/test_merge_guard_files.py`, `tests/test_merge_landing.py`, `tests/test_gitlab_merge_guard.py`.
- False stop that comes back: a script that only writes a text with landing words is refused.
- Boundary: the refusal texts do not change.
- Recovery: revert the fix commit; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The changed test file: 210 passed. `git diff 2e0aa2c73 -- .hooks` is empty, so the guards are byte for byte the code from before pull request 1842.
E2E: N/A — no user journey; the tests run the guards and the whole hook.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bug on the base branch: the guards let a script text pass on the word of a reader that is not ready → `tests/test_program_text.py::test_every_script_text_with_landing_words_is_refused`. Two reads did not find it; a reader that attacked the code by running it did → a step: a change that makes a guard refuse less gets such an attack before its merge.

Delivery target: Merge
Delivery: Pending — required remote proof.
