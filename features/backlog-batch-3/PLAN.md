# Backlog batch 3: printed steps and refusals that send an agent the wrong way

Status: Complete

## Outcome + scope

Five printed texts or refusals of Hard Eng now name a way out that works (issues 1416, 1395, 1398, 1464, 1471). Put off, each with a Proposal row under Sources + coverage: 1398 suggestions 2 and 3, 1471 suggestion 2, 1395 suggestion 1; the plan check path of 1395 stays open.
Journeys: N/A — Hard Eng has no app screens; each change is a printed line of a command.

## Sources + coverage

Sources: issue 1416, read in full; issue 1395, read in full; issue 1398, read in full; issue 1464, read in full; issue 1471, read in full; the coordinator's brief for batch 3 of 20 Dec 2026 with the standing rules of the batch 1 brief, read in full; the coordinator's send-back on 1471 of 20 Dec 2026, read in full; the coordinator's ruling on the second reader of 20 Dec 2026, read in full; the review of round 1 at `60681fe9b` and the coordinator's ruling on it of 20 Dec 2026, read in full
Reviewer: A second reader read only the sources and this plan at `0ac405c15`. It found: no coverage rows (the Sources line said the brief was the only source); no row for the copy step of 1464 or for the reason in its line; no row for any case, for the nine closing words of 1398 or for the closed list of what may follow one; no proof that the 1416 reference had room and that no rule text was cut; 1395 marked done while the plan path of its reproduction stays open; no record whether a call reads the prepared update's rule list; no proof named for the token and prose edits of 1416; two acceptance lines that no source states. Each is repaired in the rows below; the two lines stay, each with its source.
Deliverables: None

- 1416 first way out: In scope — the refusal names dropping the edit first
- 1416 refusal for a token edit and a prose edit: In scope — a token edit and a prose edit are both refused, as before
- 1416 reference line, only with room, no other rule text cut: In scope — grows from 5,753 to 5,857 bytes
- 1395 refusal names describing the rule in words: In scope — names describing the rule in words
- 1395 reproduction through the plan check: Proposal — left open on this branch, because the brief says of the file that holds it "Do not change those files. If a fix needs one of them, stop that issue and report"; yes — user, standing authority of 2026-11-11 (the builder decides and does not wait), applied in the coordinator ruling of 20 Dec 2026
- 1395 suggestion 1, accept IDs from the prepared update: Proposal — not built, because the brief allows it "only if one existing call already reads that list", and no call reads it (see the 1395 line under Acceptance + steps); yes — user, standing authority of 2026-11-11 (the builder decides and does not wait), applied in the coordinator ruling of 20 Dec 2026
- 1398 refusal into a base that is not the default branch, naming the reference form: In scope — refuses a closing word
- 1398 the nine closing words, in any case: In scope — each of the nine closing words of the issue, in lower, upper and mixed case
- 1398 what may follow a closing word, as a closed list: In scope — only an optional colon, then spaces or tabs, then
- 1398 near misses: In scope — near misses pass with no finding
- Round 1 ruling A, the check reads the raw body, code and comments too: In scope — is refused anywhere in the raw body
- Round 1 ruling A, a code span between the word and the reference passes: In scope — a code span between the word and the reference
- Round 1 ruling A, a quoted example with a real issue number is refused: In scope — a quoted example with a real issue number is refused
- Round 1 ruling B, one closing word result on every path for a body not sent yet: In scope — give one closing word result
- Round 1 ruling B, GitHub only: In scope — a GitLab body keeps its closing word
- Round 1 ruling B, the policy is not loaded twice: In scope — loads no policy for it
- Round 1 ruling C, every failure kind of the iOS step: In scope — a nonzero exit, the time limit and a start failure
- 1398 a PR into the default branch keeps its closing lines: In scope — a closing line into the default branch
- 1398 repository that merges by squash: In scope — the rule is the same in every repository
- 1398 suggestions 2 and 3, a release step that collects reference lines and checks each issue is closed: Proposal — put off, because the brief names only the refusal for 1398 ("pr-text must refuse a closing word ... and name `Refs #N` as the form to use"); yes — user, standing authority of 2026-11-11 (the builder decides and does not wait), applied in the coordinator ruling of 20 Dec 2026
- 1464 later steps from the main checkout, with the reason, in one line printed once on success: In scope — one line that gives the reason
- 1464 copy needed ignored files out first: In scope — and the copy step
- 1471 printed step refreshes the iOS lock files: In scope — The printed Flutter update step also refreshes iOS resolution
- 1471 no iOS folder keeps today's text: In scope — a project with no iOS folder keeps today's text
- 1471 a real iOS resolve needs a Mac: In scope — a real iOS resolve on a Mac is not checked
- 1471 suggestion 2, a pre-push gate that compares the iOS lock files: Proposal — put off, because the brief names only the printed step for 1471 ("The printed Flutter update step must also refresh the iOS lock files"); yes — user, standing authority of 2026-11-11 (the builder decides and does not wait), applied in the coordinator ruling of 20 Dec 2026
- Send-back on 1471, the bump still runs the pub upgrade off a Mac: In scope — off a Mac it still runs the pub upgrade
- Send-back on 1471, the steps file names the Mac step: In scope — its steps file holds one line that says the iOS lock files are not refreshed
- Send-back on 1471, a failed iOS refresh on a Mac: In scope — a failed iOS refresh keeps the listed pub upgrade
- Brief end, no check becomes weaker: In scope — an unknown project rule ID gets no such hint
- Brief end, no hook becomes slower: In scope — touch code that a hook runs

## Repository context

Owners: `.hooks/plan_coverage.py` (`EDIT_REFUSAL`) and `.agents/skills/he/references/ui-source.md` for 1416; `.hooks/requirement_registry.py` (`validate_requirements`) for 1395; `.hooks/pr_text.py` (`pull_problem`, `ready_problem`, `local_body_problems`) and a new `.hooks/closing_words.py` for 1398, because `pr_text.py` holds 992 lines and the rule would take it past 1,000; `.hooks/ship_actions.py` (`run`) for 1464; `.hooks/freshness.py` (`repair_text`) for 1471.
Same cause: each fault is a printed text that names no way out that works. The plan acceptance refusal in `.hooks/plans.py` ("acceptance names unknown, retired or untested requirements") has the same gap for 1395; another builder owns that file in this batch, so it stays open and the report names it.
Single source: the closing words list lives only in `closing_words.py`; the merge notice text only in `ship_actions.py`; the iOS refresh command, its printed sentence and its steps-file line live only in `freshness.py`, and `dependency_bump.py` imports them; the command reuses the form that `regression_red.py` already runs.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief names the five issues, their order and their acceptance; no push and no pull request here.

## Acceptance + steps

- [x] Regression: 1416, the refusal names dropping the edit first, then a value that DESIGN.md already holds, then the person's yes → `tests/test_design_edit.py::test_the_design_md_refusal_names_dropping_the_edit_first` fails before the fix in `.hooks/plan_coverage.py` and `.agents/skills/he/references/ui-source.md`
- [x] 1416: a token edit and a prose edit are both refused, as before → `tests/test_design_edit.py::test_a_design_md_edit_with_no_recorded_yes_is_refused` (a text line, a colour, a deleted line) and `tests/test_design_edit.py::test_the_design_md_refusal_names_dropping_the_edit_first` (a text line, a colour)
- [x] 1416: the reference adds one sentence of 20 words; ui-source.md grows from 5,753 to 5,857 bytes, under the 36,000 that Codex reads, and a word diff against develop shows no removed text → `tests/test_skill_links.py::test_an_oversized_reference_fails_unless_a_submodule_owns_it` holds the limit
- [x] Regression: 1395, the refusal of an unknown HE ID names describing the rule in words until the update lands; an unknown project rule ID gets no such hint (source: the brief's "No check becomes weaker", as no other refusal changes) → `tests/test_requirements.py::test_an_unknown_hard_eng_id_names_describing_the_rule_in_words` fails before the fix in `.hooks/requirement_registry.py`
- [x] 1395 is partly fixed: the issue's reproduction (a plan cites the ID, the push is refused) also goes through the plan acceptance check in .hooks/plans.py, whose refusal still names no way out; another branch holds that file, so it stays open here. No existing call reads the prepared update's rule list: `REQUIREMENT_FILES` at .hooks/requirement_registry.py line 24 names only the installed registry files, and `registry_entries` (line 148) reads only those → N/A — the open part waits for the branch that holds the file
- [x] Regression: 1398, pr-text refuses a closing word before an issue reference when the PR base is not the default branch, and names the reference form → `tests/test_closing_words.py::test_a_closing_word_into_a_base_that_is_not_the_default_branch_is_refused` fails before the fix in `.hooks/pr_text.py` and `.hooks/closing_words.py`
- [x] 1398: each of the nine closing words of the issue, in lower, upper and mixed case, is refused → `tests/test_closing_words.py::test_each_closing_word_of_github_is_refused_in_any_case`
- [x] 1398: after a closing word, the rule reads only an optional colon, then spaces or tabs, then an issue number or an owner/repo issue number; each of these is refused → `tests/test_closing_words.py::test_what_may_follow_a_closing_word_is_refused`; a dash, a word, a reference with no digit, two colons and no space each pass → `tests/test_closing_words.py::test_a_thing_just_outside_the_closed_list_passes`
- [x] 1398 near misses pass with no finding: a closing word with no issue number, a reference line, a closing line into the default branch → `tests/test_closing_words.py::test_a_closing_line_that_github_ignores_or_that_reaches_the_default_branch_passes`
- [x] Round 1 ruling A: a closing word before an issue reference is refused anywhere in the raw body, in a code span, a code fence, a comment, a code span over two lines and after a quoted comment opener; it failed before its fix commit → `tests/test_closing_words.py::test_a_closing_word_is_refused_anywhere_in_the_body`; a code span between the word and the reference passes → `tests/test_closing_words.py::test_a_thing_just_outside_the_closed_list_passes`; a quoted example with a real issue number is refused, a stated limit under Risks + recovery
- [x] Round 1 ruling B: the `pr-text` command, the create hook and the host create tool give one closing word result for one body and base, with and without screen paths; the check sits once, in the shared body rules, and loads no policy for it; it failed before its fix commit → `tests/test_closing_words.py::test_every_path_for_an_unsent_body_gives_the_same_closing_word_result`; a GitLab body keeps its closing word → `tests/test_closing_words.py::test_a_gitlab_body_keeps_its_closing_word`
- [x] 1398 limit: in a repository that merges by squash, the rule is the same in every repository (coordinator ruling of 20 Dec 2026) → N/A — a stated limit under Risks + recovery, with no code
- [x] Regression: 1464, after a passed merge stage, one line that gives the reason and the copy step, printed once, and nothing after the ready stage or a failed merge → `tests/test_merge_landing.py::test_a_passed_merge_stage_says_once_to_run_later_steps_from_the_main_checkout` fails before the fix in `.hooks/ship_actions.py`; it asserts the whole line
- [x] Regression: 1471, The printed Flutter update step also refreshes iOS resolution, and a project with no iOS folder keeps today's text → `tests/test_freshness_steps.py::test_the_flutter_update_step_refreshes_the_ios_lock_files_only_with_an_ios_folder` fails before the fix in `.hooks/freshness.py`; a real iOS resolve on a Mac is not checked
- [x] 1471: the local bump command still reads the Flutter steps; off a Mac it still runs the pub upgrade, as before the iOS step (source: the coordinator's send-back on 1471) → `tests/test_dependency_bump.py::test_the_bump_reads_the_flutter_step_with_the_ios_refresh`
- [x] Regression: 1471 repair, off a Mac the bump runs the pub upgrade, passes, and its steps file holds one line that says the iOS lock files are not refreshed and names the Mac command → `tests/test_dependency_bump.py::test_off_a_mac_the_bump_runs_the_update_and_lists_the_ios_step_for_a_mac` fails before the fix in `.hooks/dependency_bump.py`
- [x] Regression: 1471 repair, on a Mac a failed iOS refresh keeps the listed pub upgrade, names the failure for a person and fails the job → `tests/test_dependency_bump.py::test_a_failed_ios_refresh_on_a_mac_keeps_the_update_and_lists_the_failure` fails before the fix in `.hooks/dependency_bump.py`
- [x] Round 1 ruling C: a nonzero exit, the time limit and a start failure of the iOS step each keep the listed upgrade, write the steps file, name the step for a person and fail the job; every other command runs as before; the time limit and start rows failed before their fix commit → `tests/test_dependency_bump.py::test_a_failed_ios_refresh_on_a_mac_keeps_the_update_and_lists_the_failure`
- [x] Hook paths: the fixes of 1416, 1395 and 1471 touch code that a hook runs; they add no process start, and 1471 adds one folder check only when a Flutter package is stale → N/A — the coordinator times hook work

## Baseline + execution

Result: Passed
Evidence: On `8458e1c52`, the focused test files of the five owners pass: 309 passed, exit 0.
Execution: One builder, issues in the brief's order: a red test commit, then a fix commit for each; static and quick checks once at the end. Review runs through `challenge` by the coordinator.

## Risks + recovery

The closing words rule can refuse a pull request body that passed before. Recovery: write the reference form, or revert the fix commit.

Limit: the check reads the raw body, so a quoted example with a real issue number is refused, also inside code or a comment. Way out: write the example without a real issue number, for example `#N`.

Limit: with no named base, a body that is not sent yet goes into the default branch, as the GitHub CLI reads it; a base set in the git config key that the CLI also reads is not read. In the create hook, a head branch that is in no checkout here gets the text rules only.

Limit: in a repository that merges by squash, the PR text can become the commit message, and a closing word there closes the issue when that commit reaches the default branch. The rule still refuses a closing word in a PR into another base, the same in every repository; the release PR's closing lines close the issue instead. No code handles this case.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Each red test failed on the code before its fix and passes after it. Focused runs: 240, 391 and 623 passed, plus 28 after the test moves; the 1471 bump repair 423 passed. `check --base origin/develop --static` and `--quick`: every gate passed; each exits 1 only because the plan is Ready, not Complete. Commit order check: no problem. After the round 1 repairs: 1,084 passed over the 21 test files that read `closing_words`, `pr_text` or `pr_create_check` and the 1471 files. Coordinator runs at the reviewed commit 5d3c10ab2 on develop 6bb333da0: the static, quick and rest checks passed 5, 7 and 22 gates; the commit order check found no problem; the independent review by another model family found 5 points in round 1, was clean in round 2 at f504396c7 and clean again after the rebase; 155 passed in the tests that read the edited reference file. At f504396c7, with the branch's hook files byte-equal to the reviewed commit: `hook_work.py` against develop f5a007a76 showed the counts of Stop, pre-push, session, guard and guard-sibling not above the base and each CPU difference inside the control band; the import of `pr_text` compiled 50 patterns on develop and 51 on the branch, the one new pattern being the closing-word pattern that every body check uses. The first CI run on the pull request failed the red-test proof of the first closing-word fix: `tests/test_closing_words.py` read the rule module at load time, so on the code before that fix the file did not load. The four tests of the rule module now read it at call time (72343b949); with that file on the tree of 35ef4cba0 the first test fails 3 of 3 on its assertion, and at the head the file passes 37. The second CI run failed four browser tests of `tests/test_ui_regress_app_commit.py` in one test shard: they started a real browser with no `browser` fixture, so a hosted runner had no Chrome sandbox profile unless another browser test ran first in that shard, and the new test file moved the split. That fault is on develop; the six tests that start a real browser with no fixture now ask for it (adf5f16b0), and the three files pass 101. Not checked: a real iOS resolve on a Mac; a CI shard that holds those tests and no other browser test.
E2E: N/A — each change is a printed line of a command, proved by the tests above.
Real service: N/A — no service is called; a real iOS resolve needs a Mac and is not checked.
AI calls: N/A — no AI call.
Retro: Escaped bugs: each of the five faults passed the tests gate on its PR, because no test read the printed text or the refusal for that case; the gate is the tests gate, and each Regression row above names the case that fails before its fix. Two new test files would have passed 1,000 lines; HE-FILE-LENGTH caught it, and the tests moved to sibling files → None — the existing check worked.

Delivery target: Merge
Delivery: Pending — required remote proof.
