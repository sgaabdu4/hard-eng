# The screen review keeps its points and reasons

Status: Complete

## Outcome + scope

A renamed picture that no look run followed stops `ship ready` and `look --dispute`; a finding repeated as shown is accepted and keeps its design quote; a full read counts a quoted design line; `look` takes several plans; `ship ready` lists its refusals in one run; `look.md` says what counts. Non-goals: #1531 (which older read decides), a new option or dependency, the capture format.
Journeys: N/A — command results and records only; no screen or channel journey changes.

## Sources + coverage

Sources: issue #1733, read in full; issue #1571 with its comment, read in full; issue #1565, read in full; issue #1059 with its comment, read in full; issue #1582 with its two comments, read in full; batch notes of 23 Dec 2026, read in full; shared builder rules, read in full.
Reviewer: A new reader ran probes on the built branch and found six points: a false stop for a copy with no capture, a renamed picture that still passed, a plan path with a space, a further plan that was not remembered, a quote that moved to another item, and a note on an unrelated refusal. All six are repaired, each with a test. Nobody read the repairs again.
Deliverables: None

- #1733: In scope — `ship ready` and `look --dispute` stop on a stored name that no capture has
- #1571 point 1, the design reason of a continued finding: In scope — a repeated point keeps the quote that it was first counted for
- #1571 point 2, removed design words: In scope — a part repeated as shown passes the item and cite checks
- #1571 point 3, a claim that a later read can measure: In scope — a part repeated as shown passes the item and cite checks
- #1571 point 4, a quote of another picture's line: In scope — the refusal names the picture that the quoted line was offered for
- #1571 comment, a quote without its item: In scope — a joined line drops a quote when its Fail line keeps no item
- #1565: In scope — a full read of a picture read before counts a new item that quotes an added or changed design line
- #1059 comment point 1, one plan in `look`: In scope — `look` takes `--plan` more than once
- #1059 comment point 3, one refusal per run: In scope — `ship ready` lists the refusals of the pull request in one run
- #1059 comment point 2, the status and target of each changed plan: In scope — The required check already refuses a changed plan that is not Complete
- #1059 comment point 2, the deferred real run of a second plan at the delivered stage: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1059 stated fault, the added plan: In scope — the stated fault is done on the base (`4ca175416`)
- #1582 points 4 and 5 and three shorter sentences: In scope — `look.md` states the two exceptions and the three shorter sentences
- #1582 points 1 to 3: In scope — #1582 points 1 to 3 need no change
- #1582 and #1565 reading cases: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1531: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/look_records.py` (stored names, kept quotes), `.hooks/look_ends.py` (what counts), `.hooks/look_pictures.py` (design lines since a read), `.hooks/look_answer.py` (answer checks), `.hooks/look.py` (options and record), `.hooks/ship_scope.py` (ship refusals), `.agents/skills/he-ship/references/look.md` (rule text).
Same cause: #1495 (design-delta read) gave quotes to delta reads only; #1541 repaired a rename that a look run follows. Searched `.hooks` for callers of `without_opening_quotes`, `rename_links` and `ready_threads_and_text`.
Single source: each rule keeps the owner above; no copy found.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026.

Closed table, a stored name (`ship ready` and `look --dispute`), in a record with two or more entries of equal bytes; any other record is as on base:

| The name had a capture of those bytes at the read | It has one now | A capture of those bytes has a name the record lacks | Result     |
| ------------------------------------------------- | -------------- | ---------------------------------------------------- | ---------- |
| no                                                | any            | any                                                  | as on base |
| yes                                               | yes            | any                                                  | as on base |
| yes                                               | no             | no                                                   | as on base |
| yes                                               | no             | yes                                                  | stop, step |

The step says that no capture has the name now, or that the capture with that name shows another picture. A record written before this change holds no note of the first column, so it reads as yes.
A stored quote is kept only by a line that holds every point of the line that was counted with it.

Closed table, a part of a Fail line of the reviewer:

| Equal to a part that the prompt showed under this rule | Result                                          |
| ------------------------------------------------------ | ----------------------------------------------- |
| yes (spaces and a closing period aside)                | no item check, claim check or cite check for it |
| no                                                     | checked as on base                              |

The line checks (a `Fix:`, a frame of this run, one item per part, the No clutter count) stay for both.

Closed table, a new `[judgement]` item (not under a measured rule that the reviewer judges):

| Picture touched | Read before | Lines added since that read | Quotes one | Result                   |
| --------------- | ----------- | --------------------------- | ---------- | ------------------------ |
| no              | any         | any                         | any        | not counted, as on base  |
| yes             | no          | any                         | any        | counts, as on base       |
| yes             | yes         | no                          | any        | not counted, as on base  |
| yes             | yes         | yes                         | no         | not counted, as on base  |
| yes             | yes         | yes                         | yes        | counts                   |

Several plans: the first `--plan` gives the scope, the Rules lines and the plan of the record. Each further plan adds its Decision lines only, and the record keeps its path, also with no Decision line yet.

## Acceptance + steps

- [x] Regression: a renamed picture with no later look run passed `ship ready` (#1733) → `tests/test_look_renamed_stored.py::test_ready_stops_on_a_stored_name_that_no_capture_has`; `ship ready` and `look --dispute` stop on a stored name that no capture has; fixes `.hooks/look_records.py`, `.hooks/look_passes.py`, `.hooks/look_dispute.py`
- [x] Logic: the named step ends the refusal, and a changed picture under its own name gets none → `tests/test_look_renamed_stored.py::test_the_named_step_ends_the_refusal`
- [x] Regression: a repeat of a shown finding was refused (#1571 points 2 and 3) → `tests/test_look_repeat.py::test_a_part_repeated_as_shown_is_accepted`; a part repeated as shown passes the item and cite checks; fixes `.hooks/look_answer.py`, `.hooks/look_repair.py`
- [x] Logic: a copy with no capture stops nothing → `tests/test_look_uncaptured_copy.py::test_a_copy_with_no_capture_stops_nothing`
- [x] Logic: two renamed pictures stop, and a reused old name stops → `tests/test_look_renamed_equal.py::test_both_renamed_stops`
- [x] Logic: a plan path with a space keeps its record, and a first Decision line in a further plan ends the carry → `tests/test_look_plans.py::test_a_first_decision_in_the_second_plan_ends_the_carry`
- [x] Logic: a quote does not move to one item of two, and the offered-for note joins only the refused line → `tests/test_look_repeat.py::test_a_quote_does_not_move_to_one_item_of_two`
- [x] Logic: at least 10 near-miss repeats are still refused → `tests/test_look_repeat.py::test_a_near_repeat_is_still_refused`
- [x] Regression: a continued finding lost its design quote one read later (#1571 point 1) → `tests/test_look_repeat.py::test_a_repeated_point_keeps_its_quote`; a repeated point keeps the quote that it was first counted for; fixes `.hooks/look_answer.py`, `.hooks/look_repair.py`
- [x] Regression: a quote stayed without its item (#1571 comment) → `tests/test_look_repeat.py::test_a_quote_leaves_with_the_last_item_of_its_line`; a joined line drops a quote when its Fail line keeps no item; fixes `.hooks/look_answer.py`, `.hooks/look_repair.py`
- [x] Logic: the refusal names the picture that the quoted line was offered for → `tests/test_look_repeat.py::test_a_refused_quote_of_another_picture_names_that_picture`
- [x] Regression: a design rule added on the branch did not count in a full read (#1565) → `tests/test_look_full_delta.py::test_a_full_read_counts_a_quoted_new_item`; a full read of a picture read before counts a new item that quotes an added or changed design line; fixes `.hooks/look_ends.py`, `.hooks/look_pictures.py`, `.hooks/look.py`
- [x] Logic: a full read never counts less than a delta read, over generated design changes → `tests/test_look_full_delta.py::test_a_full_read_never_counts_less_than_a_delta_read`
- [x] Logic: `look` takes `--plan` more than once, and a dispute cites a Decision line of the second plan → `tests/test_look_plans.py::test_a_dispute_cites_a_decision_of_the_second_plan`
- [x] Logic: `ship ready` lists the refusals of the pull request in one run → `tests/test_ship_ready_problems.py::test_ready_lists_each_refusal_in_one_run`
- [x] Logic: The required check already refuses a changed plan that is not Complete → `tests/test_plan_parent.py::test_a_ready_plan_with_no_step_still_blocks_a_complete_check`
- [x] Logic: the stated fault is done on the base (`4ca175416`) → N/A — no change; the tests of `tests/test_ship_scope.py` cover the added plan
- [x] Logic: `look.md` states the two exceptions and the three shorter sentences, and the full-read rule → N/A — rule text; the judged Claude case passed
- [x] Logic: #1582 points 1 to 3 need no change → N/A — done on the base

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on `e983fbaba`.
Execution: One builder: for each issue the red tests, then the fix; rule text last.

## Risks + recovery

A repeat accepted in error can only keep or add a Fail; it never removes one. A rename stop in error asks for one more `look` run. Each issue is its own commit set and reverts alone.
New refusal: the stored-name stop. This repository and its two skill submodules hold 0 look records, so it reports 0 there; a count on installed private projects is owed.
Changed expectations: two rows of `tests/fixtures/look_ties/develop.json` (`folders-phone`, `folders-tablet`) held an item that quotes the added design line as `new in a closing read`; #1565 asks that it counts, so they now hold it as a finding. The other 122 rows are unchanged.
Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only". Judged Claude case, 24 Dec 2026, one run each: a new agent answered from the new text, another from the old text, and a third graded both without knowing which was which: 5 of 5 points with the new text, 0 of 5 with the old. The tasks were answered on paper, not in a project, and this is not the run of `tests/agent_checks.py --judge`.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: 24 Dec 2026, against `e983fbaba`: static and quick pass. The test files `tests/test_look*.py` and `tests/test_ship_ready*.py` gave 1,646 results; the only failures were 70 rows of `tests/test_look_ties.py`. 68 came from the place of one sentence in the reviewer's text, which is back in its old place; 2 are the changed expectations above. After that repair four look test files pass. The rest shard last passed 21 of 22 before the last repairs: `source-freshness` gets HTTP 403 on this machine. Hook cost is not measured.
E2E: N/A — no user journey changes.
Real service: N/A — no outside service call changes.
AI calls: N/A — no model call is added.
Retro: Escaped bug on the base branch: a renamed picture kept its old name in the record → `tests/test_look_renamed_stored.py::test_ready_stops_on_a_stored_name_that_no_capture_has`.

Delivery target: Merge
