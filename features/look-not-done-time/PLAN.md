# The time of a not done look run

Status: Ready

## Outcome + scope

The open part of issue #1027 is fixed: a `look` run that sent pictures and ended `not done` records its time as its own step, and `ship --status` names that time on the look line. Suggestions 1 and 2 of the issue are on develop already (`look_repair.py`, features/look-L). Non-goals: any change to how `look` judges an answer.
Journeys: N/A — Hard Eng has no app screens; the change is a status line.

## Sources + coverage

Sources: issue #1027 body, read in full
Reviewer: N/A — one short issue with four suggestions.
Deliverables: None

- #1027 problem: a form fault in one item refuses the whole answer: In scope — a form refusal gets one corrected answer, on develop
- #1027 suggestion 1: send the reviewer its own answer once with the refusal text: In scope — a form refusal gets one corrected answer, on develop
- #1027 suggestion 2: keep the images whose items all passed the form: In scope — a not done run keeps the pictures that no problem names, on develop
- #1027 suggestion 3: record the time of `not done` runs too, as their own step, so `ship --status` shows the cost: In scope — a look run that ends not done records its time as its own step
- #1027 suggestion 4: runs only inside `look`, so no hook gets slower: In scope — No hook does more work

## Repository context

Owners: `.hooks/look.py` `look_command` records the step time; `.hooks/ship_status.py` owns the step times file and the `ship --status` text.
Same cause: the look-L plan moved suggestion 3 out of its branch because it needs `ship_status.py`. `record_step` has three callers (`look`, `challenge`, `challenge_host`); only `look` can end `not done` after a paid run, so only it changes.
Single source: the step name has one owner, `ship_status.NOT_DONE`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 12 Dec 2026: land #1027 on the same branch as #924.

## Acceptance + steps

- [ ] Regression: a look run that ends not done records its time as its own step, and `ship --status` names it on the look line (`.hooks/look.py`, `.hooks/ship_status.py`) → `tests/test_ship_status.py::test_a_look_run_that_ends_not_done_records_its_time_as_its_own_step`
- [ ] Logic: a look run whose reviewer never starts keeps the last not done time (review round 1) → `tests/test_ship_status.py::test_a_look_run_whose_reviewer_never_starts_keeps_the_last_not_done_time`
- [ ] Logic: a not done run still never replaces the time of a finished look run → `tests/test_look_fail_fast.py::test_only_a_finished_reviewer_read_replaces_the_timed_look_run`
- [ ] Logic: a form refusal gets one corrected answer, on develop → `tests/test_look_not_done.py::test_a_form_refusal_gets_one_corrected_answer_with_no_pictures`
- [ ] Logic: a not done run keeps the pictures that no problem names, on develop → `tests/test_look_not_done.py::test_a_not_done_run_keeps_the_pictures_that_no_problem_names`
- [ ] No hook does more work → N/A — not checked by a test; the change runs only inside `look` and `ship --status`; `hook_work.py` against develop

## Baseline + execution

Result: Passed
Evidence: Base develop `9932c10d2`. On the base code the new test failed: a not done run with a reviewer recorded no step time (`assert []`); the other 7 tests of the file passed.
Execution: one builder; failing test first, then the fix.

## Risks + recovery

- A time record and one status clause; a wrong value changes only the status text.
- Review declined: .hooks/ship_status.py:147 the total line says other steps have no timed run :: the total adds finished runs only, as its words say; the look line names the not done time

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a command line status; proved by a focused test.
Real service: N/A — no outside service.
AI calls: N/A — the look reviewer call is unchanged; this records its time only.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
