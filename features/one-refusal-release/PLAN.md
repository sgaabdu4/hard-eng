# One refusal for the last capture checks, and a release head without local plan proof (#1513 #1465)

Status: Draft

## Outcome + scope

The local capture check names in one refusal the problems that it now shows one round at a time, and a local full check of a release head skips the local plan proof that `ship` and CI skip, with one line that says why. Non-goals: a new check, option or dependency, a weaker rule, and a change of the text for one problem.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads the result of a check.

## Sources + coverage

Sources: issue #1513 with its comment of 19 Dec 2026, read in full; issue #1465, read in full; the coordinator's builder brief and start message, read in full; the notes for both issues in the batch plan, read in full.
Reviewer: Pending
Deliverables: None

- #1513, comment, "One refusal for every screen inside the base comparison": In scope — the base comparison names the problems of every screen
- #1513, comment, the same words, for two screens of one route group that both lack a base capture: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026, brief: "Existing test expectations never change to fit new code"; `tests/test_look_old_drift.py::test_a_pair_with_a_missing_base_capture_prints_only_the_known_text` holds the text of the first such screen as the whole answer
- #1513, comment, "The first look-record problem": In scope — each look record that counts is named with its problem
- #1513, comment, "stops the remaining groups at one capture error": In scope — a capture error does not stop the other route groups
- #1513, comment, "The unchanged pair names one problem per width and one bad link": In scope — the unchanged pair names every problem of a width and both bad links
- #1513, comment, "`plans_reference_problem` and `guideline_problem` return the first problem": In scope — each plan and each Flutter screen is named with its problem
- #1513, comment, "the measured family and the screens family are still joined with \"or\"": In scope — ship names the measured problems and the drift together
- #1513, comment, "One problem prints as before, byte for byte": In scope — one problem keeps its text
- #1465, "`check` skips plan proof on a release head, as `ship` and CI do, and prints why": In scope — a local check of a release head skips the three kinds of local plan proof and says why
- The coordinator's start message, "make sure an ordinary branch can not pass by it": In scope — an ordinary branch, a dirty checkout and a hotfix still need the proof
- #1465, a mockup on a `Controls:` line, which also needs a local `look` record: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue names three checks and not this one, and its reader gets no base

## Repository context

Owners: `.hooks/ui_regress.py`, `.hooks/local_ui_proof.py`, `.hooks/look_prepare.py`, `.hooks/ui_needs.py`, `.hooks/ui_unchanged.py`, `.hooks/ui_plan_owner.py`, `.hooks/flutter_screens.py`, `.hooks/ui_proof.py`, `.hooks/ship_record.py`, `.hooks/real_service.py`, `.hooks/plan_order.py`, `.hooks/plan_controls.py`.
Same cause: a function that returns at its first problem; the part 1 fix (PR #1528) gave `problem_text`, and these places did not use it yet. #881 took the screen proof from release pull requests in `ship` only.
Single source: the text for several problems comes only from `ui_proof.problem_text`. The release test is `pr_text._release_base`; `ship_record` adds to it what makes a local head a release. No copy.

## Decisions + authorization

Blockers: The second reader of HE-SOURCE-COVERAGE has not run; the builder can start no reader. The coordinator starts one, gives it only the sources and this plan, and writes its result on the Reviewer line.
Handoff: Clarification
Authority: Autonomous — the coordinator's start message and builder brief authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

### Which problems are named together

| Place | Named together | Still alone |
| --- | --- | --- |
| Base comparison | each screen that is worse, each old base capture, and one screen without a base capture for each route group | a width whose text and step are those of an earlier width of the same screen, as one command takes every width |
| Look records, none clean | each record that counts | — |
| Look records, some clean | the missing coverage, the counting records of the routes without a clean record, and each opened image that fails | — |
| `look prepare` | each capture error, then what the other groups still lack | — |
| Unchanged pair, one width, on one line | a wrong page of either side; else a wrong commit, uncommitted changes, an old capture and new findings | a missing record, a needed Before capture and different bytes, as their step settles the rest |
| Plans on the reference rule | each plan that names changed files and does not fit them, each unread brace form, and the Flutter guideline tests | several plans where no plan names the files: one that fits is enough, so the first is shown |

A look record counts when no newer record read all the images that it read. When some counting records cover a clean capture of a route group, only those are named.

### When a local check skips the plan proof

| Fact | Skipped |
| --- | --- |
| `--base` names a branch other than the shipping base, the branch is no hotfix, HEAD is on `origin/<shipping base>`, and nothing is uncommitted | the captures and `look` records, the Autonomous mock pictures, and the Real service records |
| any of these facts is missing | nothing, as before |

`_release_base` alone also accepts a feature branch that is checked with `--base main`. The commits decide: each commit of a release is already on the remote shipping base, and a commit that is not there is new work. The test runs only after a proof was found missing, so a check that passes does no more work. A check with no `--base` measures from the shipping base, where a release changes nothing.

## Acceptance + steps

- [x] Regression: the base comparison names the problems of every screen (#1513, comment, item 1) → `tests/test_one_refusal_rest.py::test_the_base_comparison_names_every_screen`; fix in `.hooks/ui_regress.py`
- [x] Regression: each look record that counts is named with its problem (#1513, comment, item 2) → `tests/test_one_refusal_rest.py::test_each_look_record_that_counts_is_named`; fix in `.hooks/local_ui_proof.py`
- [x] Regression: a capture error does not stop the other route groups (#1513, comment, item 3) → `tests/test_one_refusal_rest.py::test_a_capture_error_does_not_stop_the_other_groups`; fix in `.hooks/look_prepare.py`
- [x] Regression: the unchanged pair names every problem of a width and both bad links (#1513, comment, item 4) → `tests/test_one_refusal_rest.py::test_the_unchanged_pair_names_every_problem_of_a_width`, `tests/test_one_refusal_rest.py::test_the_unchanged_pair_names_both_bad_links`; fix in `.hooks/ui_unchanged.py`
- [x] Regression: each plan and each Flutter screen is named with its problem (#1513, comment, item 5) → `tests/test_one_refusal_rest.py::test_each_plan_that_does_not_fit_its_files_is_named`, `tests/test_one_refusal_rest.py::test_each_flutter_screen_without_its_guideline_test_is_named`; fix in `.hooks/ui_plan_owner.py`, `.hooks/flutter_screens.py`, `.hooks/ui_needs.py`
- [x] Regression: ship names the measured problems and the drift together (#1513, comment, item 6) → `tests/test_one_refusal_rest.py::test_ship_names_the_measured_problems_and_the_drift`; fix in `.hooks/ui_proof.py`
- [x] Logic: one problem keeps its text (#1513, comment, "byte for byte") → `tests/test_one_refusal_rest.py::test_one_problem_keeps_its_text`
- [x] Regression: a local check of a release head skips the three kinds of local plan proof and says why (#1465, Suggestion) → `tests/test_release_local_proof.py::test_a_release_head_needs_no_local_plan_proof`; fix in `.hooks/ship_record.py`, `.hooks/local_ui_proof.py`, `.hooks/real_service.py`, `.hooks/plan_order.py`
- [x] Logic: an ordinary branch, a dirty checkout and a hotfix still need the proof (#1465, start message) → `tests/test_release_local_proof.py::test_other_heads_still_need_the_local_plan_proof`

## Baseline + execution

Result: Passed
Evidence: On the base, before an edit, `tests/test_one_refusal_families.py` and `tests/test_look_untouched.py` gave 27 passed.
Execution: One builder; all failing tests come first, then the fixes. `.hooks/plan_order.py` has 1,000 lines, so its reader of look records moves to `.hooks/plan_controls.py`, which owns the look record folders.

## Risks + recovery

A refusal for several problems is longer. A second round of a failing `look prepare` takes the time of each capture that fails. Recovery: revert the fix commits.
Existing tests: no expected value changes; the one that holds the text of the first screen only is the row above that is put off.
Shared reach: `plans_reference_problem` and `guideline_problem` also serve `pr text` and `ship`, which then name every problem too.
Cost: no new import, process or pattern in a check that passes.
Boundary: no path outside the project folder.

## ux_reference

N/A — no screen changes; only the text and the reach of check results.

## Verification

Result: Passed
Evidence: On 24 Dec 2026: `tests/test_one_refusal_rest.py` gave 11 failed and 2 passed before the fixes, and 13 passed after them. `tests/test_release_local_proof.py` gave 2 failed and 8 passed before, and 10 passed after. The files that name a changed function gave 1,293 passed and 2 failed; both, in `tests/test_push_text_checks.py`, count the commits of a clone and fail on the unchanged base too. After the last edit, ten of these files gave 312 passed. The nine tests of the `Regression:` rows failed on the tree before their fix, and the order check printed `None`.
`hook_work.py` found no more work than the base for the Stop and pre-push entries, with the CPU time inside its band.
Checks: `check --static` passed with 5 gates. The quick check passed except `source-freshness`, which this machine refuses with HTTP 403.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Two faults on the base branch, each with a failing test now: a reader that returns at its first problem (#1513) → `tests/test_one_refusal_rest.py`; a local check with no release case (#1465) → `tests/test_release_local_proof.py`. No new rule or check is needed.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
