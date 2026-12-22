# Backlog batch 53: CI speed, the join job of the shards (#1711), a measure for #1710

Status: Complete

## Outcome + scope

The join job does no work that the `checks` job already did, with the same tests and the same verdict. Non-goals: a change for #1710 (measure only), a cache change, a new action, a change of job names or triggers, a change to which tests exist or what they assert.
Journeys: N/A — no person uses a screen or a message here; CI jobs run tests and join reports.

## Sources + coverage

Sources: issue #1711 (`issue-1711.md`), read in full; issue #1710 (`issue-1710.md`), read in full; the coordinator's builder brief of 22 Dec 2026 for this batch (`builder-brief.md`), read in full; the coordinator's ruling of 22 Dec 2026 on this plan (`coordinator-ruling.md`), read in full; the coordinator's second ruling of 22 Dec 2026 (`coordinator-ruling-2.md`), read in full; the coordinator's third ruling of 22 Dec 2026 (`coordinator-ruling-3.md`), read in full; the coordinator's ruling after review round 1 of 22 Dec 2026 (`coordinator-rulings-r1.md`), read in full; the record of review round 1 (`review-536e.txt`), read in full; the coordinator's fourth ruling of 22 Dec 2026, a change of scope (`coordinator-ruling-4.md`), read in full; the coordinator's fifth ruling of 22 Dec 2026, the owner of the proof (`coordinator-ruling-5.md`), read in full; the coordinator's ruling after review round 2 of 22 Dec 2026 (`coordinator-rulings-r2.md`), read in full; the record of review round 2 (`record-r2.txt`), read in full; the two notes of 22 Dec 2026 on #1711, read in full
Reviewer: One second reader read only the four sources and a copy of this plan. Lacking: the percent over the mean with its reason, equal results of the two sides, the stored times and the coverage join among the readers of the count, the number for 14, the same commit range, the installed workflow text, the last question of #1710, the checkout that stays, the module for new lines and the Retro line. Wrong: the 15 percent row, two baselines for 12, the commit order, the second skipped step, a fixed 16 against the keep rule, and a claim that no expected value changes. No source: the 10 percent bound and the choice of three runs. Each one is repaired below or stated as a departure under Decisions.
Deliverables: None

- #1711 suggestion 1, "Balance the shards by the measured times of the last runs, so that the slowest is within 15% of the mean.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, fourth: "Batch 53 becomes the join change alone". It landed with batch 56 (`features/backlog-batch-56/PLAN.md`).
- The shard count in the brief (E1 to E3, E6) and in rulings 1 to 5: the split, the stored times, the count of 16, its keep rule, the 12-shard side, overlapping runs and the check names: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, fourth: "Batch 53 becomes the join change alone". It landed with batch 56.
- #1711 suggestion 2, "Check what the join job reads. If it needs neither the full history nor the submodules, give it a shallow checkout." It needs the history (Answer 4): In scope — The checkout text of the join does not change
- #1711 suggestion 3, "Prove with one run before and one after that the verdict and the test count are equal.": In scope — The test count and the verdict are equal on both sides
- Ruling 1, "prove that an installed project's shard count, job list and local `check` do not change": In scope — the shard count, the job list and the local check of an installed project do not change
- Ruling 6, "No other new job.": In scope — The job names, the triggers and every other job stay
- E4, an installed project is never slower and never needs a new file: In scope — the shard count, the job list and the local check of an installed project do not change
- E5, the join job stays the one required check: In scope — the same name and the same result for each shard outcome
- Round 1, J0 to J3, "The join leaves `checked_rules` and `changed_file_rules` out only when it finds that proof, for the same commit, in the downloaded files.": In scope — leaves the rules out only with a proof of the same commit and base
- Round 1, J4, "No new check of the workflow shape": In scope — No file that judges the shape of a workflow changes
- Round 1, J5, the proof goes by the artifact, and an older or hand-made workflow gets the base behaviour: In scope — the `checks` job sends the proof where the join reads it, and an older workflow stays as it is
- Round 1, the test gap of the rules: In scope — the guard fails when `--shard rest` skips `changed_file_rules`
- Round 1, the test gap of the coverage join of shards 11 to 16: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, fourth: "Do not change those three commits; build no more on the count tests."
- Notes on #1711, a job at the 10-minute limit: In scope — Risks states what 16 shards change about the 10-minute limit
- Notes on #1711, a new limit, and a check or a measured time for a new test file: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, round 1: "do not change the limit without my ruling."
- Fifth ruling, "one writer in `shards.py` that takes the part, the file name and the text", with equal behaviour: In scope — One writer leaves each mark
- Fifth ruling, `rules_proof`, `rules_judged` and the check of the commit name move to `.hooks/debt.py`, with no new module and no new regex, and `shards.py` has at least 25 free lines: In scope — The proof has its owner in `.hooks/debt.py`
- Round 2, J5, "the proof is written if and only if the run judged the rules in full": In scope — a local `--shard rest` leaves no proof and does no work for one
- Round 2, J6, "a generated step is removed only as a whole and only when it is the generated text": In scope — a line added to the proof step keeps the split workflow unchanged
- E7, `shards.py` stays under 1,000 lines with no squeezed line: In scope — `shards.py` stays under 1,000 lines
- #1710, the share of runs that fail in `checks` and the time to the last shard: In scope — the numbers are in this plan and in the note
- #1710, "one installed project with a long job": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "No write call, and no call on another repository."
- #1710, a change to the job order, and the same question for "the single long job of an installed project": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "No change for #1710 (measure only)."

## Repository context

Owners: `.hooks/shards.py` (split, join text, the one writer of the marks of a job); `.hooks/debt.py` (which job judges the rules, the rules themselves, the proof that they were judged); `.hooks/gate_runner.py` (the `--shard merge` path; 987 lines); `.github/workflows/hard-eng.yml` (generated)
Same cause: #1494 stored the mean of three runs and set the rule for a file with no time. It helped the predicted loads. It could not help the speed of the runner.
Single source: the split has one owner, `shards.split` with `shards.shard_weights`. The search of `.hooks` and `tests` found no second copy. GitLab uses the same split and has its own join job text in `.hooks/gitlab_ci.py`.

### What the study of the split found (the change landed with batch 56)

- The split was already even: each of 12 shards had a predicted load of 1,360 worker seconds. Five runs had a slowest shard 24% to 34% over the mean.
- The cause of the spread is the speed of the hosted runner: 0.76 to 1.42 of the mean in 64 measured shards. The same commit and shard took more than 600 s on one runner and 445 s on another (run 50884391572, shard 5).
- In the model, a perfect split still leaves the slowest shard about 25% over the mean. So no split reaches 15 percent; more shards make each one shorter.

### Answer 4: the join job

It took 22 to 31 s in five runs. In two runs: checkout 6 to 9 s (Git fetch 4 to 6 s, submodules 1 to 2 s), report download 2 s, join step 15 to 16 s. **13 to 15 s of the join step pass before its first line, and the join of the reports takes 1 s.**

It reads: the shard reports in `coverage/shards`; `hard-eng.gates.json`, the coverage settings and the plans; the diff to the base; the commits from the base to HEAD; the requirement and decision records.

**It cannot run with `fetch-depth: 1`.** This is from the code, not from a run. A pull request checks out the merge commit, so depth 1 holds neither the base commit nor the branch commits.

| Function on the join path | Git read | With no base commit |
|---|---|---|
| `plans.validate_plans`, from `deferred_stage` | `gate_config.changed_files` | stops: "Cannot verify plan scope" (the first stop) |
| `comments.validate_suppressions`, from `checked_rules` | `git diff <base>` | stops: "Cannot verify suppression scope" |
| `plans.validate_decisions` | `gate_config.changed_files` | stops: "Cannot verify decision scope" |
| `commit_attribution.validate_attribution` | `git log <base>..HEAD` | stops: "Cannot verify commit attribution" |
| `gate_config._changed`, from `load_groups` | `git diff --name-only <base>` | goes on and selects every package |
| `gitlab_ci.resolve_push_base` | `git cat-file`, `HEAD^` | goes on with the same missing base |

The fifth row also breaks a change that selects no package: its shards send only a marker, and `shards.merge_reports` then stops with "sent no reports".

Submodules: the walk found one reader, `change_size.drifted_submodules`, and it does not stop when a submodule is absent. The walk is not a proof for every plan rule. The gain is at most 2 s. A new checkout text in the join job also breaks `shards.one_job`, which knows the generated form only by an exact comparison. Advice: leave the checkout as it is.

**The larger part is repeated work, and one step holds most of it.** `gate_runner.check` runs `debt.checked_rules` for `--shard rest` and for `--shard merge`, and skips it for a numbered shard. From the start of the step to the first gate or package line, two runs give: numbered shard 3 to 3.5 s, `checks` 15 to 17 s, join 13 to 15 s. By subtraction, `checked_rules` takes about 10 to 11 s of the join. This compares different runners, so it is a bound, not a measure of the function.

Decision: inside CI, `--shard merge` skips `checked_rules` and `changed_file_rules` when the downloaded files hold the proof that `--shard rest` judged this commit and passed. It keeps the plan and record steps. The first form of this change had no proof; review round 1 showed that the CI variable alone let a join pass with a rule fault.

| Case | Who judges the rules after the change |
|---|---|
| `checks` ran on this commit | `--shard rest`, with the screen rules on; the join has them off today, so `rest` judges more |
| `checks` failed, was cancelled or was skipped | nobody new: the join step stops before the check, as today |
| `checks` was proven by an earlier run | the earlier run judged this tree; this `checks` job writes no proof. The join skips the rules there today too: in `develop` run 51019131037 it printed "Shard 1 proved this tree in its own job" |
| only documents changed | `checks` runs `--shard rest` in its docs step and leaves the proof |
| GitLab | `hard-eng-checks` and the join, as on the base: that job does not send the proof |
| a workflow of an older release, or one made by hand | the join, as on the base: it finds no proof |
| a proof of another commit or base, one that cannot be read, or a change that is not committed | the join, as on the base |
| a person runs `--shard merge` alone on a machine | that run, as today: the skip needs CI and the proof |

The two older commits that touch this condition state no reason for the rules in the join.

### Answer 5: #1710

- Counting rule: the last 60 `Hard Eng` runs, with 59 ended and 1 in progress, and the first attempt of the two runs that ran again.
- One run of the 59 failed in `checks` (2%): run 50885719997. The last shard ended 436 s after `checks` did. All 12 shards failed in that run too.
- Three other runs had a failed or stopped shard while `checks` passed.
- Option 2 (shards after `checks`) adds 60 to 94 s, the time of `checks` in five runs, to each green run.
- Option 1 (cancel) would have helped in that one run, and would have hidden the shard failures that #1634 wants in one run.
- The numbers support option 3, no change. One failure is a small sample. An installed project is not measured.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief and ruling of 22 Dec 2026 authorize local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: the join skips `checked_rules` and `changed_file_rules` only with a proof (ruling of round 1). `ci_jobs.merging_in_workflow` stays as the cheap first condition. The proof has its owner in `.hooks/debt.py`, beside `checked_rules` and `judging_job` (fifth ruling): `mark_rules` writes `coverage/shards/rest/judged.txt` with the commit and the base, and `rules_judged` reads it. The write itself is `shards.leave_mark`, which `mark_shard` uses too. `--shard rest` writes the proof only when it passed, judged the plans, judged the rules in full, the base is a full commit name and Git sees no change that the commit does not hold. `whole_project.whole_scan` decides both: whether the scans read the unchanged files, and whether the proof may be written. So a local `--shard rest` writes none. A branch name as the base gets no proof, because it can move between two jobs.
Decision: a split workflow that setup writes new gains one step in `checks`, "Keep the shard reports", which sends the proof. A split workflow that a project has already stays as it is, also when its count changes; its join judges the rules as on the base, with no error. `shards.one_job` takes both forms back to one job. It removes the proof step only when the whole step, to its end by `shards.step_end`, is the generated text with any full upload pin; any other change leaves the workflow as it is.

| Check | Rules judged |
|---|---|
| no `--shard`, or `--shard rest` | yes, as on the base |
| `--shard <number>` | no, as on the base |
| `--shard merge` outside CI | yes, as on the base |
| `--shard merge` in CI, with a proof of this commit and base | no; this is the one change |
| `--shard merge` in CI, with any other proof or none | yes, as on the base |

Decision: the three commits of the shard count left this branch and landed with batch 56 (fourth ruling).

## Acceptance + steps

- [x] Regression: the join in CI with a proof does not run `checked_rules`; `--shard rest`, a check with no shard, and a join outside CI still stop on a rule finding → `tests/test_shard_join_rules.py::test_only_the_rest_job_judges_the_rules_in_ci`; the fix changes `.hooks/gate_runner.py`
- [x] Logic: a guard that passes before the fix too: the join in CI still judges the plan records → `tests/test_shard_join_rules.py::test_the_join_in_ci_still_judges_the_records_of_the_plans`
- [x] Regression: the join leaves the rules out only with a proof of the same commit and base; with none, another one, one that cannot be read, no CI or a failed `rest` job it judges them and fails for the planted fault → `tests/test_shard_join_rules.py::test_the_join_leaves_the_rules_out_only_with_a_proof_of_this_commit`, `tests/test_shard_join_rules.py::test_a_failed_rest_job_leaves_no_proof_and_the_join_fails_too`, `tests/test_shard_join_rules.py::test_a_proof_does_not_cover_a_change_that_is_not_committed`, `tests/test_shard_join_rules.py::test_a_base_that_can_move_between_two_jobs_gets_no_proof` and `tests/test_shard_join_rules.py::test_a_passed_rest_job_leaves_the_proof_that_the_join_reads`; the fix changes `.hooks/shards.py`
- [x] Logic: a guard that passes before the fix too: no check but a passed `--shard rest` that judged the plans on a clean tree leaves the proof → `tests/test_shard_join_rules.py::test_no_other_check_leaves_the_proof`
- [x] Logic: a local `--shard rest` leaves no proof and does no work for one: no added `git status`, no file; a later join in CI judges the files that it left out → `tests/test_shard_join_rules.py::test_a_local_rest_check_leaves_no_proof_and_does_no_work_for_one` and `tests/test_shard_join_rules.py::test_a_join_after_a_local_rest_check_judges_the_files_that_it_left_out`
- [x] Logic: a line added to the proof step keeps the split workflow unchanged → `tests/test_shard_join.py::test_a_line_added_to_the_proof_step_stops_the_join`
- [x] Logic: the `checks` job sends the proof where the join reads it, and an older workflow stays as it is and still joins to one job (J5) → `tests/test_shard_join.py::test_the_checks_job_sends_its_proof_where_the_join_reads_it`, `tests/test_shard_join.py::test_an_older_split_workflow_stays_as_it_is_and_still_joins`, `tests/test_shard_join.py::test_another_pin_in_the_proof_step_alone_still_joins` and `tests/test_shard_join.py::test_a_changed_proof_step_stops_the_join`
- [x] Logic: the guard fails when `--shard rest` skips `changed_file_rules` → `tests/test_shard_join_rules.py::test_each_check_but_a_part_judges_both_rule_steps`
- [x] No file that judges the shape of a workflow changes (J4) → N/A — the diff holds no line of `.hooks/workflow_blocking.py`, `.hooks/gitlab_ci.py` or `.hooks/ci_jobs.py`
- [x] Risks states what 16 shards change about the 10-minute limit → N/A — a stated limit
- [x] Logic: the join job has the same name and the same result for each shard outcome: pass, fail, cancelled, missing report (E5) → `tests/test_shard_workflow.py::test_the_gate_job_runs_after_a_failed_job_and_merges_only_after_two_successes` and `tests/test_shards.py::test_the_gate_job_refuses_missing_shard_reports` (both exist, no change)
- [x] Logic: the shard count, the job list and the local check of an installed project do not change, and it needs no new file (E4) → `tests/test_shard_local.py::test_a_numeric_shard_skips_rule_and_settings_checks_while_rest_runs_them` (the rows with no shard and the join outside CI), `tests/test_shard_workflow.py::test_a_project_without_shards_gets_the_one_job_workflow`, `tests/test_shard_workflow.py::test_a_changed_shard_count_rewrites_the_shard_list` and `tests/test_shard_counts.py::test_no_installed_file_sets_a_shard_count`
- [x] Logic: One writer leaves each mark of a job, and each mark keeps its name and text → `tests/test_shard_join_rules.py::test_a_passed_rest_job_leaves_the_proof_that_the_join_reads` and `tests/test_shard_local.py::test_a_numeric_shard_skips_rule_and_settings_checks_while_rest_runs_them` (existing tests, no change)
- [x] The proof has its owner in `.hooks/debt.py`, beside `checked_rules` and `judging_job`; `shards.py` has at least 25 free lines → N/A — a move; the tests of the two Regression rows prove equal behavior
- [x] `shards.py` stays under 1,000 lines with no squeezed line (E7) → N/A — the line count check of the static run proves it
- [x] Stated, not yet measured: The test count and the verdict are equal on both sides: `develop` `e4bdb1862` holds 23,199 tests; this branch adds 95, so its shards must pass 23,294 in total on that base → N/A — only a CI run can prove it; the Delivery line holds it
- [x] The checkout text of the join does not change, and the workflow text of a project with no shards or with a split workflow does not change → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form`, `tests/test_shard_workflow.py::test_a_project_without_shards_gets_the_one_job_workflow` and `tests/test_shard_join.py::test_an_older_split_workflow_stays_as_it_is_and_still_joins`
- [x] The job names, the triggers and every other job stay → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form`
- [x] #1710: the numbers are in this plan and in the note → N/A — a measure, not a behavior

## Baseline + execution

Result: Passed
Evidence: On the branch point `960d8173b`, `tests/test_shard_workflow.py`, `tests/test_shards.py`, `tests/test_shard_local.py`, `tests/test_shard_split_safe.py` and `tests/test_ci_speed.py` gave 236 passed, exit 0 (`base-tests.log`).
Execution: One builder. Order: the plan, the join test, the join fix, the tests of the proof, the proof, then the move of the proof to its owner. Each code fault gets a red test commit first.

## Risks + recovery

- A job at the 10-minute limit: run 50884391572 lost shard 5 that way, and on 22 Dec 2026 another pull request lost one of its 12 test jobs three times. The job limit equals the limit of one command (600 s), and a test job runs up to two test commands.
  - Measured in run 51039633621, a pull request with 11 changed test files, 12 shards and fresh stored times: each shard had a weight of 1,414 worker seconds. The jobs took 420 to 586 s, and one was stopped at 614 s. Time outside the tests gate: 18 to 38 s.
  - Estimate for that pull request with 16 shards: 401 s for the largest load on a mean runner, 483 s on the slowest runner of that run, 550 s at the slowest speed of 64 earlier shards. So 16 shards make a longer limit needless when its stored times are fresh.
  - With stored times that lack its new files, the same three numbers are 551 s, 665 s and 758 s. Such a pull request must refresh the stored times from its own run. This batch does not change the limit.
- Existing tests: For the join, 39 test files call `gate_runner.check`; the join itself runs in `tests/test_shards.py`, `tests/test_shard_local.py`, `tests/test_ci_usage.py` and `tests/test_shard_workflow.py`.
- Shared reach: `mark_shard` also serves `.hooks/ci_jobs.py`; its result does not change. The size check holds each module under 1,000 lines.
- Cost: `gate_runner.check` serves the Stop and pre-push hooks. For a check with no shard the fix adds no import, file read or process start; it adds one function call that compares the shard value first. Only `--shard rest` and a join in CI read the Git state one more time; a local `--shard rest` does not.
- Boundary: no path outside the project folder.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `8b7d10f6b`, base `e4bdb1862`, each run with exit 0: static passed 5 gates, quick 7 and the rest shard 22, and the commit order check printed `order: None`. The rest shard ran two times: a local run left no proof; a run with `CI=true` left the proof of this commit and base. 73 shard and rule test files with `CI=true`: 4,006 passed. The performance and Python rules on the four changed hook files: 0 findings.
Red replay on `8b7d10f6b`: the 6 tests of the two Regression rows fail on the code before their fix; 0 pass there. The 8 new test rows of J5 and J6 fail on `4ce415fcb` (8 failed, 170 passed) and pass on `8b7d10f6b`.
Mutations on `8b7d10f6b`: six changes of the code, such as a proof with no full judgement, a failed job that writes one, or a step removed in part; the tests fail for each.
Regex compiles at import, base `e4bdb1862` and `8b7d10f6b`: `shards` 144 and 144, `debt` 29 and 29, `gate_runner` 90 and 90, `action_pins` 4 and 4.
Earlier wide run, on `6954b6a07`: 120 test files gave 6,215 passed and 1 failed. The failed one needs `swiftc`, which that machine lacks; it failed on the older base `960d8173b` too. It did not run again on `8b7d10f6b`.
Hook work, measured on the reviewed head: on `8b7d10f6b` against its merge-base `e4bdb1862` (`hook-timing-b53.log`). For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Imports, file opens, process starts, Git starts and regex compiles are equal on both sides.
Review: three rounds by another model family (`agy`) through `challenge`, each in a host session. Round 1 on `536e8f77a` had 3 `must fix` and 2 `worth fixing`: the CI variable alone let the join leave the rules out, and two tests missed a fault. Round 2 on `4ce415fcb` had 2 `must fix` and 1 `worth fixing`: a local rest check left a proof, the workflow lost a part of a changed step, and a test row was missing. Round 3 on `8b7d10f6b`, the reviewed head, is clean: 0 `must fix`, 0 `worth fixing`.
Not checked: the proof in a real CI run, the time of the join job, the total test count, the whole test suite on one machine, and a real GitLab project.
E2E: N/A — no user journey; the pull request run is the proof of the jobs.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.

Retro: The join in CI judged the rules a second time (a fault of the base) → `tests/test_shard_join_rules.py::test_only_the_rest_job_judges_the_rules_in_ci`. The first fix trusted the CI variable (round 1) → `tests/test_shard_join_rules.py::test_the_join_leaves_the_rules_out_only_with_a_proof_of_this_commit`. A local rest check left a proof (round 2) → `tests/test_shard_join_rules.py::test_a_local_rest_check_leaves_no_proof_and_does_no_work_for_one`. The workflow lost a part of a changed step (round 2) → `tests/test_shard_join.py::test_a_line_added_to_the_proof_step_stops_the_join`. A pattern for the setup path compiled at each import → a step: count the regex compiles of each changed hook module against the base before the review. No new rule text and no new check.

Delivery target: Merge
Delivery: Pending — the pull request run with the proof artifact `hard-eng-shard-rest`, the time of the join job, the test count and the verdict.
