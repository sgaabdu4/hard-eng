# Backlog batch 53: CI speed, the test shards and the join job (#1711), a measure for #1710

Status: Ready

## Outcome + scope

The slowest test shard of a pull request run ends sooner, and the join job does no work that the `checks` job already did, with the same tests and the same verdict. Non-goals: a change for #1710 (measure only), a cache change, a new action, a change of job names or triggers, a change to which tests exist or what they assert.
Journeys: N/A — no person uses a screen or a message here; CI jobs run tests and join reports.

## Sources + coverage

Sources: issue #1711 (`issue-1711.md`), read in full; issue #1710 (`issue-1710.md`), read in full; the coordinator's builder brief of 22 Dec 2026 for this batch (`builder-brief.md`), read in full; the coordinator's ruling of 22 Dec 2026 on this plan (`coordinator-ruling.md`), read in full; the coordinator's second ruling of 22 Dec 2026 (`coordinator-ruling-2.md`), read in full; the coordinator's third ruling of 22 Dec 2026 (`coordinator-ruling-3.md`), read in full; the coordinator's ruling after review round 1 of 22 Dec 2026 (`coordinator-rulings-r1.md`), read in full; the record of review round 1 (`review-536e.txt`), read in full; the coordinator's fourth ruling of 22 Dec 2026, a change of scope (`coordinator-ruling-4.md`), read in full; the two notes of 22 Dec 2026 on #1711, read in full
Reviewer: One second reader read only the four sources and a copy of this plan. Lacking: the percent over the mean with its reason, equal results of the two sides, the stored times and the coverage join among the readers of the count, the number for 14, the same commit range, the installed workflow text, the last question of #1710, the checkout that stays, the module for new lines and the Retro line. Wrong: the 15 percent row, two baselines for 12, the commit order, the second skipped step, a fixed 16 against the keep rule, and a claim that no expected value changes. No source: the 10 percent bound and the choice of three runs. Each one is repaired below or stated as a departure under Decisions.
Deliverables: None

- #1711 suggestion 1, "Balance the shards by the measured times of the last runs, so that the slowest is within 15% of the mean.": In scope — the percent of the slowest shard over the mean, with the reason
- #1711 suggestion 2, "Check what the join job reads. If it needs neither the full history nor the submodules, give it a shallow checkout." It needs the history (Answer 4): In scope — The checkout text of the join does not change
- #1711 suggestion 3, "Prove with one run before and one after that the verdict and the test count are equal.": In scope — The test count and the verdict are equal on both sides
- E1, equal verdict: In scope — each test runs in exactly one shard
- E2, a new test file with no stored time: In scope — lands in a shard by a stated rule and never fails the split
- E3, "or the rule works without them": In scope — lands in a shard by a stated rule and never fails the split
- Ruling, "stored times refreshed by the last commit": In scope — The stored times are the mean of the three newest pull request runs that ran all tests
- Ruling 1, "prove that an installed project's shard count, job list and local `check` do not change": In scope — the shard count, the job list and the local check of an installed project do not change
- Ruling 1, "give it one owner and derive the others, or fail a test when they differ": In scope — the count has one owner, `hard-eng.gates.json`
- Ruling 2, "read for each job the time from created to started, and the end of the slowest shard counted from the start of the run": In scope — the wait of each job, the end of the slowest shard counted from the run start
- Ruling 3, replaced by the third ruling, "16 stays when, on this branch's pull request, the first run AND one rerun of all jobs both end at 467 s or sooner": In scope — 16 stays when the first run and one rerun of all jobs both end at 467 s or sooner
- Second ruling, the overlap of two runs; third ruling, "The overlap case is a stated limit, not a gate": In scope — Risks states the wait of overlapping runs
- Ruling 4, "use the last three finished `develop` runs before your branch"; a departure, because those runs ran no tests (Decisions): In scope — The three pull request runs that proved the last three `develop` commits are the 12-shard side
- Ruling 5, 12, 14 and 16 work at every reader, and "A test proves the join for 16": In scope — the split, the stored times, `impact`, the generated job list, the join of the tests and the join of the coverage work for 12, 14 and 16
- Ruling 5, the branch protection: In scope — No required check name holds a shard number
- Ruling 6, "No other new job.": In scope — The job names, the triggers and every other job stay
- E4, an installed project is never slower and never needs a new file: In scope — the shard count, the job list and the local check of an installed project do not change
- E5, the join job stays the one required check: In scope — the same name and the same result for each shard outcome
- E6, proof at the end: In scope — the percent of the slowest shard over the mean, with the reason
- Round 1, J0 to J3, "The join leaves `checked_rules` and `changed_file_rules` out only when it finds that proof, for the same commit, in the downloaded files.": In scope — leaves the rules out only with a proof of the same commit and base
- Round 1, J4, "No new check of the workflow shape": In scope — No file that judges the shape of a workflow changes
- Round 1, J5, the proof goes by the artifact, and an older or hand-made workflow gets the base behaviour: In scope — the `checks` job sends the proof where the join reads it, and an older workflow stays as it is
- Round 1, the test gap of the rules: In scope — the guard fails when `--shard rest` skips `changed_file_rules`
- Round 1, the test gap of the coverage join of shards 11 to 16: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, fourth: "Do not change those three commits; build no more on the count tests."
- Notes on #1711, a job at the 10-minute limit: In scope — Risks states what 16 shards change about the 10-minute limit
- Notes on #1711, a new limit, and a check or a measured time for a new test file: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, round 1: "do not change the limit without my ruling."
- E7, `shards.py` stays under 1,000 lines with no squeezed line: In scope — `shards.py` stays under 1,000 lines
- #1710, the share of runs that fail in `checks` and the time to the last shard: In scope — the numbers are in this plan and in the note
- #1710, "one installed project with a long job": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "No write call, and no call on another repository."
- #1710, a change to the job order, and the same question for "the single long job of an installed project": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "No change for #1710 (measure only)."

## Repository context

Owners: `.hooks/shards.py` (split, weights, `shard-times`, join text, the proof of a job; 995 lines); `hard-eng.shard-times.json` (stored weights); `hard-eng.gates.json` (shard count); `.hooks/gate_runner.py` (the `--shard merge` path; 987 lines); `.github/workflows/hard-eng.yml` (generated)
Same cause: #1494 stored the mean of three runs and set the rule for a file with no time. It helped the predicted loads. It could not help the speed of the runner.
Single source: the split has one owner, `shards.split` with `shards.shard_weights`. The search of `.hooks` and `tests` found no second copy. GitLab uses the same split and has its own join job text in `.hooks/gitlab_ci.py`.

### Answer 1: how a file gets its shard today

- The split is by file. Files are sorted by weight, largest first. Each file goes to the shard with the lowest load; a tie goes to the lowest number (`shards.split`).
- The weight is the stored time in milliseconds (`hard-eng.shard-times.json`). With no stored file, it is the file size in bytes. A file with no stored time weighs the 90th percentile of the stored times. A test file that CI runs a second time counts twice.
- So option (a) of the brief exists today. The predicted load is 1,360 worker seconds in each of the 12 shards.
- The split gives equal lists for equal input. It is not stable when a file is added: one new file moves 323 to 510 of 615 files to another shard. This changes no verdict.

### Answer 2: where the time goes

Five pull request runs, 12 shards each, job seconds:

| Run | Mean | Slowest | Over the mean | Fastest | Slowest shard | Join job |
|---|---|---|---|---|---|---|
| 51017100021 | 424 | 558 | 31% | 304 | 4 | 31 |
| 51013260350 | 409 | 553 | 34% | 311 | 1 | 22 |
| 51004097991 | 415 | 520 | 25% | 308 | 10 | 31 |
| 50991590178 | 384 | 477 | 24% | 327 | 11 | 27 |
| 50985730033 (the run of #1711) | 409 | 532 | 30% | 322 | 10 | 28 |

Run 50985730033, the two slowest and the two fastest shards. "Speed" is the time of a file on that runner against its mean over six runs; 1.42 is 42% slower. The run prints no `--durations` lines. The file seconds come from the JUnit reports and are worker seconds; four workers run at the same time.

| Shard | Job | Files | Tests | Before the first test | Speed | Five slowest files (worker s) |
|---|---|---|---|---|---|---|
| 10 | 532 | 51 | 1,576 | 27 | 1.42 | scaffold_replay 418, ui_chosen_row 329, ui_scroll_box 176, project_compare 155, ui_pages 105 |
| 6 | 488 | 50 | 1,989 | 31 | 1.25 | ui_measure_gaps 445, ui_faults_browser 246, hot_paths 243, debt_update 90, ui_regress_app_commit 70 |
| 12 | 339 | 51 | 1,769 | 15 | 0.90 | ui_row_cue 300, updates 171, caller_workflow_permissions 128, browser_capture_states 95, ui_drift 65 |
| 4 | 322 | 50 | 2,376 | 17 | 0.77 | update_hooks_folder 423, browser_indexed_db 180, ui_quality 104, ui_alignment_pairs_browser 50, independent_failures 41 |

Fixed cost: checkout 5 to 8 s, cache restore 0 to 3 s, Bun setup 1 to 3 s, the rest is job start and tool install. The time after the tests is 4 to 9 s.

**The cause is the speed of the hosted runner, not the split.** Three proofs:

1. The same commit and the same shard, run again on another runner: more than 600 s (stopped by the 10-minute limit), then 445 s (run 50884391572, shard 5). Also 443 s, then 331 s (run 50993787778, shard 5; it failed both times).
2. In 64 measured shards the speed goes from 0.76 to 1.42. Shards with the same largest file differ as much (0.173) as all shards do (0.172, standard deviation of the logarithm).
3. In one shard, the small files and the large files are slow together (correlation 0.87).

### Answer 3: the options

The replay uses the file times of six runs, divided by the speed of their runner, and draws runner speeds from the 64 measured ones. All numbers in this table are modelled, not measured. Today the model gives 526 s; the five runs measured 477 to 558 s.

| Option | Slowest shard | Over the mean | Largest load if all runners are equal | Runs with a job over 600 s |
|---|---|---|---|---|
| Today, 12 shards | 526 s | 26% | 7% over the mean | 3% |
| a. Today's weights, with real times for the new files (data only) | 522 s | 26% | not listed | 0% |
| a. Ideal weights, corrected for runner speed | 517 s | 25% | 0% by construction | 0% by construction |
| b. Split of the slowest files by test | 517 s or more | 25% | 0% at best | not modelled apart |
| c. Weights from the file size | 657 s | 60% | 60% | not modelled |
| c. Weights from the count of test functions | 770 s | 87% | 86% | not modelled |
| d. 14 shards, today's weights | 468 s | 29% | 10% | 0% |
| d. 14 shards, corrected weights | 449 s | 25% | 0% | 0% |
| d. 16 shards, today's weights | 412 s | 28% | 6% | 0% |
| d. 16 shards, corrected weights | 399 s | 26% | 0% | 0% |
| d. 10 shards, today's weights | 615 s | 25% | 5% | not modelled |

- "Ideal" and "corrected" weights are the same times that the replay uses as the truth. They show the best possible result, not an expected one. The data-only refresh gets about half of the 9 s with today's command.
- **No split reaches 15 percent.** A perfect split still gives about 25 percent, because the slowest of 12 runners is that much slower. It stays within 15 percent in about 4 of 100 runs.
- To keep up to date: (a) the stored file, by one command after a run; (b) a list of files to split, and fixtures that start once for each shard; (c) nothing; (d) one number.
- A new file with no weight: (a, b, d) the 90th percentile rule; (c) its own size or count.
- An installed project: (a) gains only if it stores times; (b) nothing with no list; (c) it has the size rule today when it stores no times; (d) nothing, because each project sets its own count.
- **Advice: (d) with 16 shards, and (a) as a data-only refresh.** Only the shard count makes the run much shorter: about 114 s with today's weights.
- Cost of 16 shards: about 3 more runner minutes for each run (modelled) and four more jobs. A pull request run holds 20 jobs at the same time today: 12 shards, `checks` and 7 Canary jobs. The limit of this account is not known. The pull request run measures the wait of each job.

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
Decision: `shard-times` gets no correction for runner speed (accepted by the ruling).
Decision: the join skips `checked_rules` and `changed_file_rules` only with a proof (ruling of round 1). `ci_jobs.merging_in_workflow` stays as the cheap first condition. The proof has its owner beside `mark_shard` in `.hooks/shards.py`: `mark_rules` writes `coverage/shards/rest/judged.txt` with the commit and the base, and `rules_judged` reads it. `mark_shard` alone does not fit, because its marks name no commit. `--shard rest` writes the proof only when it passed, judged the plans, the base is a full commit name and Git sees no change that the commit does not hold. A branch name as the base gets no proof, because it can move between two jobs.
Decision: a split workflow that setup writes new gains one step in `checks`, "Keep the shard reports", which sends the proof. A split workflow that a project has already stays as it is, also when its count changes; its join judges the rules as on the base, with no error. `shards.one_job` takes both forms back to one job.

| Check | Rules judged |
|---|---|
| no `--shard`, or `--shard rest` | yes, as on the base |
| `--shard <number>` | no, as on the base |
| `--shard merge` outside CI | yes, as on the base |
| `--shard merge` in CI, with a proof of this commit and base | no; this is the one change |
| `--shard merge` in CI, with any other proof or none | yes, as on the base |

Decision: the three commits of the shard count (its tests, the stored times, the number) leave this branch and land first with batch 56 (fourth ruling). Their rows stay here until the rebase on that change, and then leave this plan.
Decision: the shard count lives in one place, the `shards` value of the tests gate in `hard-eng.gates.json`. The generator derives the job list of `.github/workflows/hard-eng.yml` from it, and `test_own_workflow_is_the_generated_shard_form` fails when the two differ. Two tests hold copies of the number (`tests/test_ci_speed.py`, `tests/test_shard_workflow.py`); they now read it from the owner. By ruling 1 the old expected value 12 becomes the owner's value. No module, template or starter that setup installs holds a count.
Decision: the shard count is the last code commit, after the stored times. So a change to 14 or 12 is one commit that touches only the count. This departs from the accepted words "by the last commit"; the data is the same.
Decision: the keep rule of the third ruling. 467 s is 60 s under the best 12-shard end (527 s). The end counts from the first created job. No job of a single run may wait more than 30 s for a runner. This pull request needs no run with 12 shards.
Decision: the comparison of ruling 4 cannot use the `develop` runs. The last three reuse the proof of their pull request, and each shard job takes 11 to 20 s. The runs that proved the same three commits had 12 shards. Their slowest shard ended 567 s, 559 s and 527 s after the first created job (runs 51017100021, 51013260350, 51010759925). The wait from created to started was at most 22 s, 18 s and 8 s.
Decision: the measures with 12 shards while runs overlap (20 Dec 2026). "End" is the end of the slowest shard, counted from the first created job.

| Case | Run | Start | Wait of the 12 shards | End |
|---|---|---|---|---|
| one run | 51010759925 | 08:27:50 | 6 to 8 s | 527 s |
| two runs, 11 s apart | 50664153600 | 18:36:42 | 6 to 22 s | 499 s |
| two runs, 11 s apart | 50664173155 | 18:36:53 | 5 to 10 s | 529 s |
| four runs in five minutes, the second | 50661708406 | 18:14:15 | 5 to 7 s | 491 s |
| four runs in five minutes, the third | 50661756617 | 18:14:43 | 5 to 76 s | 526 s |
| four runs in five minutes, the fourth | 50661965187 | 18:16:29 | 56 to 193 s | 675 s |

Two runs with 12 shards held 26 `Hard Eng` jobs at one time with no added wait. The wait came in the case of four runs: the last three held up to 36 jobs at one time. The jobs of the first run and the Canary jobs come on top and are not counted here. The limit of the account is not known.
Decision: the required checks of `develop` are `hard-eng` and `canary`; those of `main` are `hard-eng`, `canary` and `release source`. Read on 22 Dec 2026. No name holds a shard number, so no setting changes.

## Acceptance + steps

- [ ] Logic: each test runs in exactly one shard, and no test file is lost or doubled, for the real test list of the repository (E1) → `tests/test_shard_split_safe.py::test_every_test_file_of_this_repository_is_in_one_shard` (new)
- [ ] Logic: a new test file with no stored time lands in a shard by a stated rule and never fails the split (E2) → `tests/test_shard_split_safe.py::test_a_file_with_no_recorded_time_weighs_the_90th_percentile` (exists, no change)
- [ ] Logic: the count has one owner, `hard-eng.gates.json`, the committed workflow is the generated one → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form` and `tests/test_ci_speed.py::test_hard_eng_ci_uses_the_worksteal_shards_of_its_gates_file`
- [ ] Logic: the split, the stored times, `impact`, the generated job list, the join of the tests and the join of the coverage work for 12, 14 and 16 (each number gets its files, and the join takes all reports and stops when the last one is missing) → `tests/test_shard_counts.py::test_each_count_works_at_every_reader` and `tests/test_shard_counts.py::test_the_join_needs_the_report_of_each_shard` and `tests/test_shard_counts.py::test_the_stored_times_read_the_report_of_each_shard`
- [ ] Logic: the largest predicted load stays under 1.1 of the mean → `tests/test_shard_workflow.py::test_the_shards_that_ci_runs_split_evenly` (exists, no change)
- [ ] Regression: the join in CI with a proof does not run `checked_rules`; `--shard rest`, a check with no shard, and a join outside CI still stop on a rule finding; the join in CI still judges the plan records → `tests/test_shard_join_rules.py::test_only_the_rest_job_judges_the_rules_in_ci` and `tests/test_shard_join_rules.py::test_the_join_in_ci_still_judges_the_records_of_the_plans`; the fix changes `.hooks/gate_runner.py`
- [ ] Regression: the join leaves the rules out only with a proof of the same commit and base; with none, another one, one that cannot be read, no CI or a failed `rest` job it judges them and fails for the planted fault → `tests/test_shard_join_rules.py::test_the_join_leaves_the_rules_out_only_with_a_proof_of_this_commit`, `tests/test_shard_join_rules.py::test_a_failed_rest_job_leaves_no_proof_and_the_join_fails_too`, `tests/test_shard_join_rules.py::test_a_proof_does_not_cover_a_change_that_is_not_committed`, `tests/test_shard_join_rules.py::test_a_base_that_can_move_between_two_jobs_gets_no_proof`, `tests/test_shard_join_rules.py::test_a_passed_rest_job_leaves_the_proof_that_the_join_reads` and `tests/test_shard_join_rules.py::test_no_other_check_leaves_the_proof`; the fix changes `.hooks/shards.py`
- [ ] Logic: the `checks` job sends the proof where the join reads it, and an older workflow stays as it is and still joins to one job (J5) → `tests/test_shard_join.py::test_the_checks_job_sends_its_proof_where_the_join_reads_it`, `tests/test_shard_join.py::test_an_older_split_workflow_stays_as_it_is_and_still_joins`, `tests/test_shard_join.py::test_another_pin_in_the_proof_step_alone_still_joins` and `tests/test_shard_join.py::test_a_changed_proof_step_stops_the_join`
- [ ] Logic: the guard fails when `--shard rest` skips `changed_file_rules` → `tests/test_shard_join_rules.py::test_each_check_but_a_part_judges_both_rule_steps`
- [ ] No file that judges the shape of a workflow changes (J4) → N/A — the diff holds no line of `.hooks/workflow_blocking.py`, `.hooks/gitlab_ci.py` or `.hooks/ci_jobs.py`
- [ ] Risks states what 16 shards change about the 10-minute limit → N/A — a stated limit
- [ ] Logic: the join job has the same name and the same result for each shard outcome: pass, fail, cancelled, missing report (E5) → `tests/test_shard_workflow.py::test_the_gate_job_runs_after_a_failed_job_and_merges_only_after_two_successes` and `tests/test_shards.py::test_the_gate_job_refuses_missing_shard_reports` (both exist, no change)
- [ ] Logic: the shard count, the job list and the local check of an installed project do not change, and it needs no new file (E4) → `tests/test_shard_local.py::test_a_numeric_shard_skips_rule_and_settings_checks_while_rest_runs_them` (the rows with no shard and the join outside CI), `tests/test_shard_workflow.py::test_a_project_without_shards_gets_the_one_job_workflow`, `tests/test_shard_workflow.py::test_a_changed_shard_count_rewrites_the_shard_list` and `tests/test_shard_counts.py::test_no_installed_file_sets_a_shard_count`
- [ ] `shards.py` stays under 1,000 lines with no squeezed line (E7) → N/A — the line count check of the static run proves it
- [ ] The stored times are the mean of the three newest pull request runs that ran all tests, written by `shard-times` → N/A — data; `test_the_shards_that_ci_runs_split_evenly` judges the result
- [ ] The pull request shows, for 16 (and 14 if it is tried): the shard times, the wait of each job, the end of the slowest shard counted from the run start, and the percent of the slowest shard over the mean, with the reason; the 12-shard numbers stand beside them → N/A — only a CI run can prove it
- [ ] The test count and the verdict are equal on both sides: run 51017100021 had 12 shards on the tree of the branch point and passed 23,104 tests; this branch adds 98, so its shards must pass 23,202 in total → N/A — only a CI run can prove it
- [ ] The checkout text of the join does not change, and the workflow text of a project with no shards or with a split workflow does not change → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form`, `tests/test_shard_workflow.py::test_a_project_without_shards_gets_the_one_job_workflow` and `tests/test_shard_join.py::test_an_older_split_workflow_stays_as_it_is_and_still_joins`
- [ ] 16 stays when the first run and one rerun of all jobs both end at 467 s or sooner, and no job of a single run waits more than 30 s for a runner; else 14 by the same measure; else 12 → N/A — only a CI run can prove it
- [ ] Risks states the wait of overlapping runs, with the numbers → N/A — a stated limit
- [ ] The three pull request runs that proved the last three `develop` commits are the 12-shard side → N/A — a read of past runs, stated under Decisions
- [ ] No required check name holds a shard number → N/A — a read of the branch protection, stated under Decisions
- [ ] The job names, the triggers and every other job stay → `tests/test_shard_workflow.py::test_own_workflow_is_the_generated_shard_form`
- [x] #1710: the numbers are in this plan and in the note → N/A — a measure, not a behavior

### Rule for the weights (judged, not built)

For each file, take the plain mean of its times. The speed of a job is the sum of its file times divided by the sum of those means, over the files that at least two runs ran. The weight is the mean of each time divided by the speed of its job.

| Runs that ran the file | Another shared file in the job | Weight |
|---|---|---|
| Two or more | yes or no | mean of the corrected times |
| One | yes | the one time, corrected |
| One | no | the one time, as on the base |
| None, with a stored weight | any | the stored weight, as on the base |
| None, with no stored weight | any | none, and the command names it, as on the base |

All else exactly as on the base. Held-out test on run 50985730033, largest load over the mean, plain mean against this rule, for four sets of earlier runs: 19.3% to 12.6%, 15.9% to 7.8%, 12.6% to 12.3%, 12.0% to 8.5%. More passes of the rule did not help in each set. One held-out run is a small sample. Limit: when all given runs used the same split, the rule cannot tell a slow runner from slow files.

## Baseline + execution

Result: Passed
Evidence: On the branch point `960d8173b`, `tests/test_shard_workflow.py`, `tests/test_shards.py`, `tests/test_shard_local.py`, `tests/test_shard_split_safe.py` and `tests/test_ci_speed.py` gave 236 passed, exit 0 (`base-tests.log`).
Execution: One builder. Order: the plan, the join test, the join fix, the tests of the count, the stored times, the shard count last. Each code fault gets a red test commit first.

## Risks + recovery

- Stale weights (E3): before this change, 17 of 615 test files had no stored time. After it, only the two new test files have none. The old split gave the 17 files 953 s; the 13 that had a measured time took 127 s in total. The even-split test cannot see this, because it judges the predicted loads by the same weights. The split still works without the times. Fresh weights close the gap today; it opens again with new files.
- Jobs can wait for a runner when several test runs go at one time. Seen with 12 shards: two runs, 11 s apart, had no added wait (at most 22 s); four runs in five minutes had waits up to 193 s, and the slowest shard of the last run ended at 675 s. More shards make this start sooner. It is a stated limit, not a gate.
- The gain of 16 shards is smaller than the model says → the keep rule: 14, then 12, by one number in `hard-eng.gates.json` and the generated workflow.
- A job at the 10-minute limit: run 50884391572 lost shard 5 that way, and on 22 Dec 2026 another pull request lost one of its 12 test jobs three times. The job limit equals the limit of one command (600 s), and a test job runs up to two test commands.
  - A change like most: 16 shards make a longer limit needless in the model. The slowest job takes 399 to 412 s, so 188 s stay free, and no modelled run has a job over 600 s.
  - A change like that pull request: 16 shards do not remove the cause. Its new file (271 s, no stored time) and its changed file (144 s, stored 6.7 s) both run two times, so the split misses about 700 worker seconds, or 175 s with four workers. A mean job then ends at about 495 s and passes. The slowest job on a slow runner (speed 1.42) ends at about 660 s and is stopped.
  - The repair for such a pull request is a refresh of the stored times from its own run. The limit stays at 10 minutes; a change of it needs a ruling.
- Existing tests: `shards.shard_times_command` and the weights are called in `tests/test_shard_split_safe.py`, `tests/test_shard_workflow.py` and `tests/test_shard_local.py`. Their code does not change. One expected value changes: 12 becomes the count of the owner, in `tests/test_ci_speed.py` and `tests/test_shard_workflow.py` (ruling 1). For the join, 39 test files call `gate_runner.check`; the join itself runs in `tests/test_shards.py`, `tests/test_shard_local.py`, `tests/test_ci_usage.py` and `tests/test_shard_workflow.py`.
- Shared reach: `shards.split` and `shards.shard_weights` also serve GitLab and the Dart check of a shard; neither function changes. No pull request was open on 22 Dec 2026. `.hooks/gate_runner.py` has 987 lines and `.hooks/shards.py` 995, both under the limit of 1,000.
- Cost: `gate_runner.check` serves the Stop and pre-push hooks. For a check with no shard the fix adds no import, file read or process start; it adds one function call that compares the shard value first. Only `--shard rest` and a join in CI read the Git state one more time. `shard-times` runs in no hook.
- Boundary: no path outside the project folder.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: None yet; the measures above come from past run logs and reports.
E2E: N/A — no user journey; the pull request run is the proof of the jobs.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.

Retro: One fault from the base: the join in CI judged the rules a second time. The regression test `tests/test_shard_join_rules.py::test_only_the_rest_job_judges_the_rules_in_ci` is the prevention. One fault of this branch, found by review round 1: the first form of the fix trusted the CI variable. The prevention is `tests/test_shard_join_rules.py::test_the_join_leaves_the_rules_out_only_with_a_proof_of_this_commit`. No new rule text and no new check.

Delivery target: Merge
Delivery: Pending — the pull request run with the shard times, the test count and the verdict.
