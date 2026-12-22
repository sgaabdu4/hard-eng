# An old difference between two changed pages fails nothing

Status: Ready

## Outcome + scope

A drift hit between two changed pages fails nothing when both pages hold, in that slot, exactly the values of their base captures. Every other drift hit fails as on the base. One answer serves `look`, `look prepare`, pre-push, the Complete check and `ship ready`. Non-goals: #1733, the drift limit, the capture format, the record format, new printed text (except the changed pair and the one line that Decisions names), rule text, a new check, option or dependency.
Journeys: N/A — only the verdict of one check changes.

## Sources + coverage

Sources: Issue #1730, read in full; builder brief of batch 52 with the coordinator notes for this wave, read in full; coordinator answers to the four choices of batch 52, 22 Dec 2026, read in full; review record of round 1, 22 Dec 2026, read in full; coordinator ruling after round 1 and the answers to its three questions, 22 Dec 2026, read in full; review records of rounds 2 and 3 and the coordinator rulings after them, 22 Dec 2026, read in full.
Reviewer: A second reader read only the sources and this plan. It found 11 real gaps and 11 wording points. Repaired: every command that the fix reaches, the table row for both pages, a dirty base capture, a pair with one old and one new slot, the key, the patch file, the commit limit, a row for each page with a hidden new value, the decider of the rows for later, and the bare claim about printed text. The row for two head captures of one screen left the plan, as no source states it. The counts of Git starts stay with the build, which measures them.
Deliverables: None

- #1730, reproduction; brief, proof, red first: In scope — It must fail on the base with the drift line and pass on the head
- #1730, suggestion; brief Q1; coordinator answer 3: In scope — A hit is old only when, for that part and property and side, each of the two pages holds exactly the values that its base capture holds
- #1730, "A pair with a new value on one side still fails"; brief Q2: In scope — Every other drift hit fails exactly as on the base: a new value on one side or on both
- #1730, "A pair with no base capture for one page still fails"; brief Q2: In scope — no base capture for one page
- Brief Q2, the other cases: In scope — values swapped between the pages; no base capture for one page; a page that is new; another part; a third page that joins the difference
- Coordinator answer 3, hidden value: In scope — A new value on a page makes the pair fail, also when the printed pair is equal to the base
- Brief, proof, table: In scope — One table test over the cases of Q1 and Q2
- Coordinator answer 1, reach: In scope — stopped `look`, and through `screens_problem` also pre-push, `check` at Complete, `look prepare` and `ship ready`
- Brief Q3; coordinator answer 1, owner: In scope — One owner in `look_skipped.py` answers "is this drift hit old" for every caller
- Brief Q4; coordinator answer 1, work: In scope — A run with no drift hit does exactly the base's work on every path (no added import, file read or Git start)
- Coordinator answer 2: In scope — The printed line names the first pair that is NOT old, in the same words as on `develop`
- Coordinator answer 4; brief, question 4: In scope — An old pair prints nothing in every command, and the stored Pass text stays unchanged
- Brief Q0: In scope — Every set of captures that passes the drift check on `develop` passes on the head, with the same printed lines
- Brief Q5: In scope — No rule text changes
- Brief, "No check becomes weaker": In scope — Name the tests that prove the old stops still stop
- Brief, "An existing test expectation never changes to fit new code": In scope — An existing test expectation never changes
- Brief, file size: In scope — No file passes 1,000 lines
- Brief, hook cost: In scope — No hook becomes slower
- Brief, escaped-bug step: In scope — the regression test is the prevention
- Coordinator answers, key: In scope — The key is both screens, width, part key, property and side, never the image name
- Coordinator answers, report: In scope — The batch folder holds the red and green logs and a `hooks-after.patch` with sha256 values
- Coordinator ruling after round 1, V1 and V2; answer 2: In scope — is dropped when that text is not what the present drift lines give
- Coordinator ruling after round 1, V0: In scope — Never stricter than the base `94157bf4a`
- Coordinator ruling after round 1, V3; answer 1: In scope — A saved `clean` record stays when base captures change after it; the UI proof and `ship ready` compare the pages again on each run and refuse a drift that is no longer old
- Coordinator ruling after round 1, V4: In scope — A record without that text adds no Git start and no capture read
- Coordinator ruling after round 1, V5; answer 3: In scope — One separate line after the drift lines, in `look` only, printed one time, and only when a page of a failing pair has no clean base capture
- Review round 2; coordinator ruling after round 2, S1, S2 and S4: In scope — one test does the printed words in their order in a scratch repository, with real checkouts, and ends at a `look` that passes
- Coordinator ruling after round 2, S0 and S3: In scope — In every other state, `look` prints exactly what the base prints for that state
- Coordinator ruling after round 2, judge case: In scope — The judge case has a closed condition `own` and one word for the part
- Coordinator ruling after round 3, S6 and S6.2: In scope — If one page of the pair needs the second form, `look` prints exactly what the base prints for that run
- Coordinator ruling after round 3, S6.4: In scope — One row runs the printed commands themselves, word for word, in a real browser, for two pages, from `findings` to a passing `look`
- Coordinator ruling after round 3, limit: In scope — At most 16 commits
- Review round 1, findings 2 and 3: In scope — A 1 px row and two ancestor rows
- Answer 3, reader step: In scope — The Writing Great Skills Reader read the new line and V3's sentence, and one judge case with a closed rubric waits for the second judge
- Brief, flow 6: In scope — static, quick and the rest shard print 5, 7 and 22 `PASS` lines, and the commit order check prints `order: None`
- Brief, flow 6, "with `CI=true`": In scope — each changed test file passes one time with `CI=true`
- Coordinator ruling, 21 Dec 2026: not in this batch, #1733 (a renamed picture keeps its old name): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: not in this batch, any change of the drift limit: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: not in this batch, any change of the capture format: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: not in this batch, any change of the record format: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Coordinator ruling, 21 Dec 2026: not in this batch, any change of a printed drift line that still fails, except the pair that coordinator answer 2 names: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/look_skipped.py` (156 lines before, 283 now) owns "old" and takes the new code. `.hooks/look_passes.py` (679 before, 690 now) owns the kept record. `.hooks/ui_drift.py` (220) owns the comparison. `.hooks/ui_regress.py` (969 before, 979 now) owns the base capture of a screen (`_base_record`) and the clean-commit filter in `old_finder`. `.hooks/look_records.py` (896), `.hooks/look.py` (945) and `.hooks/ui_needs.py` (453) pass the branch point on. `.hooks/ui_proof.py` (990) gets one argument on an existing line and no added line.
Same cause: Old measure findings (`look_skipped.old_findings`) and old measured items (#1443) already pass; the drift comparison had no such case. Searched `.hooks` for `drift_problem`: two callers, `look_skipped.drift_lines` and `ui_drift.screens_problem`. This change repairs both.
Single source: "Is this drift hit old" → `look_skipped.new_drift`, which both callers use. The base capture of a screen → `ui_regress._base_record`. The clean-commit filter → one function in `ui_regress.py`, which `old_finder` and the new code use. The part key → the key that the capture records; `drift_problem` hands it to the owner. Parts and slot values → `ui_drift.measured_parts` and `slot_values`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's answers of 22 Dec 2026 say "Build now" and authorize local commits and checks on this branch. The coordinator owns the hook work measure, review, push and delivery.

Rule, one closed table. A hit is one slot of one pair of pages: both screens, width, part key, property and side, never the image name. A pair is old only when each of its hits is old.

| Branch point | Base capture of each page | Slot values of page A and of page B     | Result         |
| ------------ | ------------------------- | --------------------------------------- | -------------- |
| known        | both exist                | each exactly the values of its base     | old            |
| known        | both exist                | a new, changed or missing value on one  | as on the base |
| known        | both exist                | a new, changed or missing value on both | as on the base |
| known        | one or both are missing   | any                                     | as on the base |
| unknown      | any                       | any                                     | as on the base |

A base capture exists only when it is clean and counts at the branch point, as for old measure findings. A capture from a dirty tree is no base capture. The limit stays 1 px.

A pair with one old and one new slot is not old. Its line keeps the words of `develop`, which list every slot of that pair.

One accepted change to a line that still fails (coordinator answer 2): when the first differing pair of a part is old and a later pair is not, the line names the first pair that is not old, in the same words. A line whose first pair is not old stays equal to `develop`, byte for byte.

Printed text (coordinator answer 4): an old pair adds no line. The one new line (V5) belongs to a pair that still fails: `look` prints it after the drift lines. An old pair prints nothing in every command, and the stored Pass text stays unchanged.

How: a caller asks the owner only after `drift_problem` returns a line. The owner compares again over the same records and passes over each old pair. The base capture comes from the path of `old_finder`: clean commits and `require_ancestor=True`. The branch point joins the kept key of `drift_lines`.

Saved records (ruling after round 1): `look_skipped.drift_fail` owns the stored drift Fail text and `look_skipped.drift_moved` compares it with the present one; `look_passes.kept_verdict` asks it. A dropped record lets the reviewer read a Fail on another picture again, as on the present `old` route. `look_skipped.base_step` asks `capture_fresh.update_commit` once and builds the new line from `ui_regress._at_base` or `ui_regress._at_update`, the two texts that the local proof prints. The rebase sentence of `_base_steps` is not in the line: it prints only when no capture tool file differs, and a rebase would move the commit that the line names.

## Acceptance + steps

- [x] Regression: an old difference of two redrawn pages stopped `look`, and through `screens_problem` also pre-push, `check` at Complete, `look prepare` and `ship ready` (#1730). It must fail on the base with the drift line and pass on the head. Pre-push, the Complete check and `look prepare` read one function, `ui_needs.ui_evidence`, so one local proof test covers the three → `tests/test_look_old_drift.py::test_look_passes_an_old_difference_of_two_redrawn_pages`, `tests/test_look_old_drift.py::test_the_local_proof_passes_an_old_difference_of_two_redrawn_pages` and `tests/test_look_old_drift.py::test_ship_ready_passes_an_old_difference_of_two_redrawn_pages`; fixes `.hooks/look_skipped.py`, `.hooks/ui_drift.py`, `.hooks/ui_regress.py`, `.hooks/look_records.py`, `.hooks/look.py`, `.hooks/ui_needs.py`, `.hooks/ui_proof.py`
- [x] Logic: One table test over the cases of Q1 and Q2 (brief, proof), with the strict slot rule of the coordinator. A hit is old only when, for that part and property and side, each of the two pages holds exactly the values that its base capture holds. Every other drift hit fails exactly as on the base: a new value on one side or on both; values swapped between the pages; no base capture for one page; a page that is new; another part; a third page that joins the difference. A new value on a page makes the pair fail, also when the printed pair is equal to the base. The hidden new value has a row for each page. More rows follow from the same rule: a value that left a page, one old and one new slot, old at one width and new at another, a base capture with no parts, and a base capture from a dirty tree. A drift with no branch point has its own test, `tests/test_look_old_drift.py::test_a_drift_with_no_branch_point_stays`. The key is both screens, width, part key, property and side, never the image name: a row gives the base captures other file names. The expected value of each row comes from its story → `tests/test_look_old_drift.py::test_only_a_pair_with_its_base_values_is_old`
- [x] Logic: The printed line names the first pair that is NOT old, in the same words as on `develop` (coordinator answer 2) → `tests/test_look_old_drift.py::test_the_line_names_the_first_pair_that_is_not_old`
- [x] Logic: No new printed line for an old pair (coordinator answer 4, before V5). An old pair prints nothing in every command, and the stored Pass text stays unchanged (coordinator answer 4) → `tests/test_look_old_drift.py::test_look_passes_an_old_difference_of_two_redrawn_pages`
- [x] Logic: A run with no drift hit does exactly the base's work on every path (no added import, file read or Git start); a run with a hit has a reported count, and no model call is added (brief Q4) → `tests/test_look_old_drift.py::test_a_run_with_no_drift_never_asks_for_old_pairs` and the probe output in the batch folder
- [x] Logic: Every set of captures that passes the drift check on `develop` passes on the head, with the same printed lines (brief Q0) → `tests/test_ui_drift.py::test_a_screen_whose_paddings_all_appear_on_the_other_screen_passes` and the other passing rows of that file
- [x] Logic: Name the tests that prove the old stops still stop. An existing test expectation never changes → `tests/test_ui_drift.py::test_ship_refuses_drift_between_two_captured_screens`, `tests/test_look_drift_first.py::test_a_cross_page_clash_sends_no_picture`, `tests/test_look_untouched.py::test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew`, `tests/test_ui_regress.py::test_a_changed_screen_with_old_findings_stays_in_the_drift_check`, `tests/test_one_refusal_plans.py::test_a_failing_group_beside_real_drift_and_a_real_base_comparison`
- [x] Logic: One owner in `look_skipped.py` answers "is this drift hit old" for every caller, through the reader that `old_findings` uses → N/A — the owner of a rule is a fact of the code; the review reads it
- [x] Logic: No rule text changes → N/A — the diff holds no file under `.agents/skills/` and no `AGENTS*.md` file
- [ ] Logic: No file passes 1,000 lines. No hook becomes slower → N/A — line counts, and the coordinator's hook work measure
- [x] Logic: The batch folder holds the red and green logs and a `hooks-after.patch` with sha256 values. At most 16 commits → N/A — files and a count, shown in the report
- [x] Logic: For the escaped bug on the base branch, the regression test is the prevention → `tests/test_look_old_drift.py::test_look_passes_an_old_difference_of_two_redrawn_pages`
- [x] Regression: a saved `findings` record that holds the drift Fail text is dropped when that text is not what the present drift lines give (rule V, V1). The states are: no base capture yet; a dirty base capture that is then clean; a base branch that is fetched later; each with `look`, `look --all`, `look prepare` and the pre-push proof. Two more rows: a record with 0 skipped pictures, and a record that names pair a and b while now only b and c differ → `tests/test_look_saved_drift.py::test_a_saved_refusal_ends_once_the_base_captures_show_an_old_difference`, `tests/test_look_saved_drift.py::test_a_refusal_with_no_skipped_picture_ends_too` and `tests/test_look_saved_drift.py::test_a_saved_refusal_that_names_an_old_pair_gives_way_to_the_new_pair`; fixes `.hooks/look_passes.py`
- [x] Logic: Never stricter than the base `94157bf4a` (V0): the base refuses each run of the row above, and a refusal whose drift stays is kept → `tests/test_look_saved_drift.py::test_a_saved_refusal_stays_while_its_drift_stays` and `r1-base.log`
- [x] Logic: A saved `clean` record stays when base captures change after it; the UI proof and `ship ready` compare the pages again on each run and refuse a drift that is no longer old (V3) → `tests/test_look_saved_drift.py::test_a_saved_clean_record_stays_and_the_ui_proof_refuses_the_drift`
- [x] Logic: A record without that text adds no Git start and no capture read (V4) → `tests/test_look_saved_drift.py::test_a_saved_record_with_no_drift_asks_for_no_drift` and the probe output in the batch folder
- [x] Logic: One separate line after the drift lines, in `look` only, printed one time, and only when a page of a failing pair has no clean base capture (V5). The command part comes from the one place that already prints the base capture step in the local proof. The test follows the printed line exactly, for both pages, and `look` then passes → `tests/test_look_base_step.py::test_look_passes_after_the_printed_step`, `tests/test_look_saved_drift.py::test_the_step_names_the_pages_with_no_clean_base_capture` and `tests/test_look_saved_drift.py::test_no_step_is_printed_with_no_branch_point_or_by_the_ui_proof`
- [x] Logic: A 1 px row and two ancestor rows (findings 2 and 3): each fails with the weaker rule that the reviewer named → `tests/test_look_old_drift.py::test_only_a_pair_with_its_base_values_is_old`, `r1-weaker-1px.log` and `r1-weaker-ancestor.log`
- [x] Logic: The Writing Great Skills Reader read the new line and V3's sentence, and one judge case with a closed rubric waits for the second judge → N/A — a reader report and the files of the `judge` folder
- [x] Logic: `look` prints the base step only where the step ends at a passing `look` (rule S). With `stuck` empty the line prints, and one test does the printed words in their order in a scratch repository, with real checkouts, and ends at a `look` that passes: at the base, at the Hard Eng update commit, and with open work → `tests/test_look_base_step.py::test_look_passes_after_the_printed_step` and `tests/test_look_base_step.py::test_look_passes_after_the_printed_step_with_open_work`
- [x] Logic: In every other state, `look` prints exactly what the base prints for that state: `NO_BASE_REVISION` and each other `stuck` reason of `update_commit` → `tests/test_look_base_step.py::test_look_prints_no_step_that_it_cannot_complete`, `tests/test_look_base_step.py::test_look_prints_no_step_for_any_other_problem_of_the_update` and `states-final-base.jsonl` against `states-final-head.jsonl`
- [x] Logic: The judge case has a closed condition `own` and one word for the part, with a new agent run on the final text → N/A — the files of the `judge` folder
- [x] Logic: The new line prints only when every page of a failing pair that lacks a base capture is captured in the plain form (rule S6). If one page of the pair needs the second form, `look` prints exactly what the base prints for that run → `tests/test_look_base_step.py::test_look_prints_no_step_for_a_pair_with_a_page_of_another_form` and `states-r3-base.jsonl` against `states-r3-head.jsonl`
- [x] Logic: One row runs the printed commands themselves, word for word, in a real browser, for two pages, from `findings` to a passing `look`, with three other sessions open; each capture closes its own session → `tests/test_look_base_step_browser.py::test_the_printed_commands_of_two_plain_pages_lead_to_a_passing_look`
- [ ] Logic: Last checks: static, quick and the rest shard print 5, 7 and 22 `PASS` lines, and the commit order check prints `order: None`; each changed test file passes one time with `CI=true` → N/A — command results, kept in the batch folder

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on the code of `94157bf4a` (`baseline.log`).
Execution: One builder: the red tests, then the fix. The second reader runs before the first code commit. The coordinator runs the hook work measure, `challenge` and delivery.

## Risks + recovery

An old result in error hides a new difference; the table test holds each such row. Revert the fix commit to restore the base verdict; no stored record changes its format.
Stated limit (rule S6): a page captured with its own window height or with hand steps gets no guided line from `look`, as on the base. The same holds for a states file, start scripts, any other capture made with `browser measure`, and an address that the record hides. `look_skipped.plain_capture` decides it from the capture record. The shared step text of those forms does not change.
Stated limit (rule S): with a `stuck` reason, `look` gives no guided way out, as on the base. This holds also for `NO_BASE_REVISION`, by choice of the builder: in a scratch repository the step passed there with stand-in captures, but no test runs the capture command at such a base.
Stated limit, accepted by the coordinator: when new words change the line count of a part, the check sees another part and the hit fails as on the base.
Existing tests: 13 test files name a function that changes. `drift_problem`: `test_ui_drift.py`, `test_ui_finding_names.py`, `test_ui_regress.py`, `test_one_refusal_families.py`. `screens_problem`: `test_one_refusal_families.py`, `test_one_refusal_plans.py`. `measured_fails`: `test_ui_regress.py`. No test calls `drift_lines`, `refused_places` or `with_owner_lines` by name; the `look` tests reach them. `measure_verdict`: `test_ui_drift.py`, `test_look_untouched.py`, `test_ui_loading_browser.py`, `test_ui_flash_guards.py`. `old_finder`: also `test_ui_regress_app_commit.py`, `test_base_capture_counts.py`, `test_start_script_proof.py`, `test_ui_regress_absent.py`, `test_browser_capture_states.py`. No expected value changes. Two tests replace `drift_problem` with a function of one argument, so that call form stays.
Shared reach: `drift_problem` has two callers, and both change. `old_finder` gives its clean-commit filter to a function and keeps its result. Of the 60 newest branches, only the `rebuild/*` branches still differ from `develop` in these files; they hold the separate rebuild.
Cost: Stop, session and guard never reach the drift check. Counted on both trees (`probe-base.jsonl`, `probe-head.jsonl`): with no drift hit, `look`, the local proof, the local proof with kept records (as pre-push runs it) and `ship ready` have equal Git starts, capture reads and modules. With a new hit, `look`, the kept proof and `ship ready` also add no Git start and no capture read; the two proof paths load `look_skipped` and `look_pictures`. A bare proof call with no kept records adds one `git merge-base` and one more read of the capture folder. A blocked `look` run whose pages lack a base capture asks `update_commit` for the new line: 1 more Git start when no capture tool file changes. With no recorded revision, 9 more with an update commit and 5 more in one `stuck` state (`cost-base.jsonl`, `cost-head.jsonl`). With a recorded revision, 17 more with an update commit and 26 more in one `stuck` state, and it reads the release source trees, as the local proof does (`cost-release-base.jsonl`, `cost-release-head.jsonl`). A second `look` on a saved record adds nothing in every case. In every case, `old_finder` makes one more function call for each record with findings.
Not decided by a source: two head captures of one screen that differ fail as on the base, as they share one base capture. A page whose only record is the base capture itself has no other base capture, so its hit also fails as on the base.
Boundary: none. The change reads the capture records of the evidence folder that the check reads today, and writes nothing.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Red on the unchanged code: 8 failed, 15 passed (`red.log`). Green on the fix: 23 passed (`green.log`), and 23 passed with `CI=true` (`ci-true.log`). Three weaker rules in a scratch copy: the table fails for each of them. Round 1: 11 rows red, then green (`r1-red.log`, `r1-green.log`); the step 4 rows red, then green (`r1-step-red.log`, `r1-step-green.log`). The focused test files pass (`focused-1.log`, `focused-2.log`, `focused-plain.log`, `focused-browser.log`). The last checks run on the final head; their results are in the report.
Not checked: a base capture at an older commit than the branch point or on a Hard Eng update route in the work count, macOS, and a run with a real reviewer model.
E2E: N/A — no user journey changes.
Real service: N/A — the change reads local capture records only and calls no outside service.
AI calls: N/A — no model call is added.
Retro: Escaped bug on the base branch: the drift check had no case for an old difference. The tests of the drift check should have caught it → `tests/test_look_old_drift.py`, red before the fix. No rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
