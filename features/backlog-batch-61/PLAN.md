# Backlog batch 61: a sharded workflow whose join can pass without a successful rest job is refused (#1750)

Status: Ready

## Outcome + scope

The workflow check refuses a sharded workflow when its join can end green without a successful `rest` job of the same run. One rule serves GitHub and GitLab. Non-goals: a change of a generated workflow, a change for a project with no sharded gate, a check of the host's own branch protection.
Journeys: N/A — no screen and no user role; a person who keeps a workflow by hand can read one printed line.

## Sources + coverage

Sources: issue #1750 (`issue-1750.md`), read in full; the coordinator's builder brief of 22 Dec 2026 for this batch (`builder-brief.md`), read in full; the shared rules for builders (`shared-rules.md`), read in full
Reviewer: One second reader read only the three sources and a copy of this plan. Lacking: a second edit in the refusal of a form with two faults, the GitLab `rest` job with a condition, a script test that can be skipped, the condition that leaves the join out, the files that other branches change, the list of tests, the size of the two calling files, and a ruling on the departures. Wrong: the words of the J1 and J3 lines, `R4` open for `ci` too, a guard example that is not safe, reading B of R2, R5 and R7 without the words of the source, and a cost line that hid one file read. Each one is repaired below. Kept: the shared rules are how to work, so they have no coverage rows; the Swift fault below is reported and not put off by this plan.
Deliverables: None

- #1750 wanted 1, "the join depends on the `rest` job and fails when it did not succeed", one rule for GitHub and GitLab: In scope — each cell of table H has its result for both forges and both policies
- #1750 wanted 2, "The refusal names the job and the one line to add.": In scope — each new refusal names the job and every edit, and the edits give a pass
- #1750 wanted 3, "No project with a generated workflow gets a new refusal.": In scope — no workflow that setup writes gets a new refusal
- #1750, "Compare on real projects before this lands", and the brief, "one command that takes a project folder and prints accepted or refused with the first line, for `develop` and for the head, and reads nothing but the workflow files and the Hard Eng config": In scope — one command prints accepted or refused with the first line, for `develop` and for the head, and reads only the workflow files and the config
- Brief J, "accepted only when, in every run where the join ends green, the `rest` job of the same run succeeded", and the two tables: In scope — each cell of table H has its result for both forges and both policies
- Brief J1, "passes on the head as on `develop`", the sweep kept as a test: In scope — no workflow that setup writes gets a new refusal
- Brief J2, "Every workflow that `develop` refuses is refused on the head, with the same first line or a line that says more": In scope — a workflow that was refused before keeps its first line
- Brief J3, "With no sharded gate the result of every workflow equals `develop`": In scope — with no sharded gate the result of each cell equals `develop`
- Brief J4, "A person who adds that line gets a pass": In scope — each new refusal names the job and every edit, and the edits give a pass
- Brief J5, "No added cost on the hook paths": In scope — No hook entry gets an import, a file open, a process start or a pattern compile, except in the refused case
- Brief, "The four forms of the issue, each by a small workflow text": In scope — each form of the issue, by its own small text, is refused with its line word for word
- Brief, the near misses that must still pass, "each generated text of J1; a join with a guard step that fails when the `rest` job did not succeed; a not-sharded workflow": In scope — no workflow that setup writes gets a new refusal
- Brief, "The rule J judgement goes there as one function over forge-neutral facts" and "Do not add `always` to `FORBIDDEN_WHEN`": In scope — one function in `.hooks/workflow_blocking.py` judges the facts of both forges, and `FORBIDDEN_WHEN` does not change
- Brief, "No file may pass 1,000 lines. Do not move code only to make room.": In scope — each changed hook file stays under 1,000 lines, and no code moves only to make room
- Brief, the Reader, one agent run of a judge case and a blind judge folder for the refusal text: In scope — the Reader and one agent run read the refusal text, and the blind judge folder is ready
- Brief, "No passing row there may change its expectation. If one must, stop and tell me which and why.": In scope — the one passing row that rule J contradicts changes only after a ruling

## Repository context

Owners: `.hooks/workflow_blocking.py` (382 lines) owns "nothing turns a failure into a pass". It takes the one judgement. It also takes the GitHub facts, because the file check of GitHub workflows is there already and `.hooks/ci_jobs.py` has 6 free lines (R12). `.hooks/ci_jobs.py` (994) owns the policy check of GitHub workflows. `.hooks/gitlab_ci.py` (963) reads the GitLab facts. `.hooks/whole_project.py` (945) and `.hooks/comments.py` (983) call the file check and pass one more value.
Same cause: The generated join has the wait and the guard since shards exist; `tests/test_shard_workflow.py::test_the_gate_job_runs_after_a_failed_job_and_merges_only_after_two_successes` proves it. Batch 53 made the join safe for the rule checks by a proof file and changed no check of the workflow shape. Searched `.hooks` for `--shard merge`: two writers (`.hooks/shards.py`, `.hooks/gitlab_ci.py`) and the two checks of this plan.
Single source: `workflow_blocking.waited` and `workflow_blocking.skippable_jobs` own what a GitHub job waits for; the rule uses them. `ci_jobs.job_covers` owns "a job runs the rest checks in each run"; the rule asks it. Paths searched: `.hooks`, `.agents`, `tests`.

### How the check runs today

| Entry | When | What it reads | Knows "sharded" |
|---|---|---|---|
| Policy check: `ci_jobs.load_checked_policy` | only with `shipping.pre_push_checks` `ci` | each GitHub workflow, or the GitLab file | yes, from the config |
| File check: `workflow_hits`, in the project scan and in the scan of a change | with each policy | only `hard-eng.yml`, or the GitLab file | no |

So with `local` only the file check runs. That is why a missing `rest` job passes there. The project scan already holds the text of `hard-eng.gates.json`, so it can learn "sharded" with no new file read. The scan of a change does not hold it. It will read the config one time, and only when a join is unsafe.

### J1: the sweep on `develop`

144 texts made by the real setup functions, and the workflow and the template of this repository: 146 in all. The options: 1, 3 or no shards, Swift or not, each value of `pre_push_checks`, the local stack job or not, new or updated from three older forms, GitHub and GitLab. Each GitHub `rest` job has the docs-only step pair. 37 texts are different, and 25 of them have a join.

- The file check refuses none of the 146.
- The policy check would refuse 36, all GitHub workflows of a Swift project with no join. Only 12 of them have `ci`, and that pair is forced by the sweep: `ci_default.write_push_checks` does not write `ci` when the policy check has a gap. So no text on a real setup path is refused.
- Each of the 25 texts with a join passes both checks. The GitHub join waits, runs after any result and has the guard. The GitLab join waits and runs only after success.
- The canary workflow holds none of these jobs. There is no nightly workflow.

### Table D: `develop`

Made by runs of the real check on small workflow texts, one for each combination, with both policies. GitHub: 4 waits, 5 conditions, 8 guards and 6 `rest` jobs give 960 texts. GitLab: 8 waits, 8 conditions, 3 script tests and 5 `rest` jobs give 960 texts. The first row that fits decides.

| Forge | Facts | `ci` | `local` |
|---|---|---|---|
| GitHub | the `rest` job has a condition of its own, or `continue-on-error` | refused | refused |
| GitHub | the join has `always()`, `failure()` or a condition that skips | refused | refused |
| GitHub | no `rest` job, or its one step has `docs_only != 'true'` and no pair | refused | accepted |
| GitHub | all else: each wait, each guard or none, no condition or `!cancelled()` | accepted | accepted |
| GitLab | no `rest` job, `allow_failure` on it, a `rules` filter on it, or a shell condition around its check | refused | refused |
| GitLab | the join has `when: on_failure`, `when: manual`, or a rule with `when: never` | refused | refused |
| GitLab | all else: each wait, `when: always`, `optional: true`, `needs: []`, the same stage | accepted | accepted |

With no sharded gate the file check gives the same results. The policy check then asks only for the `rest` job and not for the join, so it accepts a join with a wrong condition; the file check still refuses that condition.

### Table H: the head

The first row that fits decides. The result is equal for `ci` and `local`, except row 4 of GitHub. "Changed" counts the cells that go from accepted to refused. "Direct" means that `needs` names the job that has the `rest` check, or that lost it.

The two checks are judged one by one. The file check reads only `hard-eng.yml` and gives the numbers for `local`. The policy check reads a GitHub workflow of any name and gives the numbers for `ci`.

GitHub. A guard counts in three forms: the generated block, a step with `if: needs.<rest>.result != 'success'` that ends with a failing exit, and the step `test "${{ needs.<rest>.result }}" = success`. A guard does not count when it reads another job, fails only on `failure`, has another condition, or may fail.

| # | Wait for `rest` | Condition of the join | Guard | `rest` job | Result | Changed |
|---|---|---|---|---|---|---|
| 1 | any | any | any | own condition, or may fail | refused | 0 |
| 2 | any | `always()`, `failure()`, one that skips | any | any | refused | 0 |
| 3 | direct | none, `!cancelled()` | any | absent, or no fallback pair | refused | 32 with `local` |
| 4 | not direct | none, `!cancelled()` | counts | absent, or no fallback pair | `ci`: refused as today; `local`: open (R4), 36 cells | |
| 5 | not direct | none, `!cancelled()` | does not count | absent, or no fallback pair | refused | 60 with `local` |
| 6 | any | none, `!cancelled()` | counts | in each run | accepted | 0 |
| 7 | any | `!cancelled()` | does not count | in each run | refused | 40 |
| 8 | no wait | none | does not count | in each run | refused | 10 |
| 9 | through a job that runs after any result | none | does not count | in each run | open (R3), 10 cells | |
| 10 | direct, or through a plain job | none | does not count | in each run | accepted, see R2, 20 cells | 0 |

GitLab. The generated join has no guard step, and the builder knows no GitLab variable that holds the result of another job (not checked). So the table has no guard that the check can read.

| # | Wait for `rest` | Condition of the join | Script test of its own | `rest` job | Result | Changed |
|---|---|---|---|---|---|---|
| 1 | any | any | any | absent, `allow_failure`, a filter, a shell condition | refused | 0 |
| 2 | any | `on_failure`, `manual`, a rule with `never` | any | any | refused | 0 |
| 3 | any | `when: always`, also in a rule | yes | in each run | open (R6), 16 cells | |
| 4 | no wait | success only | yes | in each run | open (R6), 12 cells | |
| 5 | any | `when: always`, also in a rule | none, or one that can be skipped | in each run | refused | 32 |
| 6 | no wait | success only | none, or one that can be skipped | in each run | refused | 24 |
| 7 | `optional: true` | success only | any | in each run | open (R5), 9 cells | |
| 8 | in `needs`, a later stage with no `needs`, through a plain job | success only | any | in each run | accepted | 0 |

"No wait": `needs` without the `rest` job, `needs: []`, the same stage with no `needs`, or through a job with `when: always`. "Success only": no condition, `when: on_success`, or a rule with `when: on_success`.

Changed cells: GitHub 50 with `ci` and 142 with `local`; GitLab 56 with each policy. Open cells: GitHub 10 with `ci` and 46 with `local`; GitLab 37. R2 is a question on 20 more cells. No cell goes from refused to accepted.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks for the plan stage. It orders a stop before the fix code: "I rule on the tables. Only then do you build." The coordinator owns review, push and delivery.
Decision: the status is `Ready` because the brief asks for it at this hand-in. The rulings below are the stop that the brief itself sets.
Decision: "sharded" comes from the config, as in the policy check. If it came from a join in the workflow text, J3 breaks, and the passing row "shard merge step" of `tests/test_ci_blocking.py` must change too.

No fix commit lands before the coordinator rules on R1 to R12. Each line gives reading A, which this plan proposes, and reading B.

- R1, a passing row contradicts rule J: `tests/test_shipping_policy.py::test_with_a_sharded_gate_the_rest_and_merge_jobs_are_the_whole_check`. Its join has `needs: t` and `!cancelled()`. It does not wait for the `rest` job `c`, and it has no guard. Old value: accepted. New value: refused (row 7). A: its text gets the wait and the guard, and the old text becomes a refused row. B: the row stays, and then the first form of the issue stays open.
- R2, a GitHub join that waits, with no condition and no guard (20 cells): it is skipped when `rest` fails. A: accepted, because a skipped check is not green; `ship` refuses it ("required check was skipped"). B: refused, because the issue says that the join "fails when it did not succeed" and a skipped job does not fail. The host may also count a skipped required check as passed; that is not checked.
- R3, a GitHub join that waits through a job with `!cancelled()` (10 cells): A: refused, because that job can succeed after `rest` failed, and `skippable_jobs` reads the chain in this way. B: accepted, if the host skips the join when any earlier job of the chain failed. Not checked. With B these cells become the skipped join of R2, so the two rulings go together.
- R4, a guard that reads a job which the join does not need, and no complete `rest` job (36 cells, `local`): such a join always fails. A: refused, because the brief names a join with no `rest` job as a form to refuse. B: accepted, because the join can never end green, and the brief lets a cell change only when it can.
- R5, GitLab `optional: true` on the `rest` job (9 cells): A: accepted, because the check already demands that the `rest` job is in each merge request pipeline, and only those block a merge request. B: refused, because rule J says "in every run", and a branch pipeline can lack the `rest` job and still have the join. With B, a join that waits only by its stage has the same gap.
- R6, GitLab, a script line of the project that tests a file of the `rest` job (28 cells): A: refused, because the check cannot know what the file proves. B: accepted when the line stands before the join command. The brief wants a guard step to pass, and A can refuse a real one.
- R7, a job that runs the whole check beside a join that does not wait: accepted by both checks on `develop`. A: the whole check counts as a `rest` job, so the join must wait for it; the issue says "The join is the required check." B: no change, because that job runs each gate and can be the required check.
- R8, `local` and a workflow file with another name than `hard-eng.yml`: no check reads it today. A: no change, a stated limit. B: the policy check also reads workflows with `local`; that adds a YAML import and file reads to the hook paths.
- R9, `local`, with `rest` split by language over two jobs, or in a called workflow: accepted on `develop`. A: split by language, the join must wait for each part; a called workflow counts as no `rest` job. B: both stay accepted as a stated limit.
- R10, other guard forms on GitHub, such as a script that reads `toJSON(needs)` or a published action: A: only the three forms count, and the refusal prints one of them. B: more forms count; each one needs its own row.

- R11, more than one line: J4 asks for one line. 122 of the 198 changed cells have two or more faults, so one line cannot give a pass. A: one refusal lists every edit, joined by ", then". B: one refusal names the first line only, and a second refusal can follow.
- R12, the place of the GitHub facts: the brief puts them in the forge file. A: in `.hooks/workflow_blocking.py`, where the file check of GitHub workflows is. B: in `.hooks/ci_jobs.py`; then other code must move out first.

### The refusal lines, word for word

The file check puts `<file>:1 ` before the line. The policy check puts its usual sentence before it and names the file in the same way. For a workflow that it refuses today, its first sentence stays. `join`, `checks` and `parts` stand for the job names of the project. The line starts with these words, then lists the edits:

`job join can end green without a successful `check --shard rest` of the same run: <edit>, then <edit>`

| Fault | Edit |
|---|---|
| no complete `rest` job, none has the check | add a job `rest` with the step `- run: python3 .hooks/hard-eng.py check --base "$BASE_SHA" --shard rest` |
| the `rest` step has no fallback pair | remove the line `if: steps.impact.outputs.docs_only != 'true'` from job checks |
| the join does not wait | set `needs: [parts, checks]` in job join |
| GitHub, the join runs after any result with no guard | add this first step to job join: `- {if: needs.checks.result != 'success', run: exit 1}` |
| GitLab, the join runs after any result | set `when: on_success` in job join (in a rule: in the rule of job join) |

The guard is not the form with `test` in `run`, because `zizmor` with the persona of the gate reports template injection for it. It reports none for the printed step. `actionlint` did not run on it.

The `needs` line keeps the jobs that the join names now and adds the `rest` job. A new `rest` job also needs the runner, `BASE_SHA` and the tools of the other check jobs. The check passes without them, but the job does not run without them.

## Acceptance + steps

- [ ] Regression: each cell of table H has its result for both forges and both policies; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py`, `.hooks/gitlab_ci.py`, `.hooks/whole_project.py` and `.hooks/comments.py` → `tests/test_join_needs_rest.py::test_each_cell_of_the_table_has_its_result`
- [ ] Regression: each new refusal names the job and every edit, and the edits give a pass; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py`, `.hooks/gitlab_ci.py`, `.hooks/whole_project.py` and `.hooks/comments.py` → `tests/test_join_needs_rest.py::test_each_new_refusal_names_every_edit_and_the_edits_give_a_pass`
- [ ] Regression: each form of the issue, by its own small text, is refused with its line word for word; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py`, `.hooks/gitlab_ci.py`, `.hooks/whole_project.py` and `.hooks/comments.py` → `tests/test_join_needs_rest.py::test_each_form_of_the_issue_is_refused_with_its_line_word_for_word`
- [ ] Regression: the policy check says the same line for a workflow of any name; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py` and `.hooks/gitlab_ci.py` → `tests/test_join_needs_rest.py::test_the_policy_check_says_the_same_line_for_a_workflow_of_any_name`
- [ ] Logic: a guard that passes before the fix too: no workflow that setup writes gets a new refusal → `tests/test_join_needs_rest.py::test_no_workflow_that_setup_writes_is_refused`
- [ ] Logic: a guard that passes before the fix too: with no sharded gate the result of each cell equals `develop` → `tests/test_join_needs_rest.py::test_a_project_with_no_sharded_gate_keeps_each_result`
- [ ] Logic: a guard that passes before the fix too: a workflow that was refused before keeps its first line → `tests/test_join_needs_rest.py::test_a_workflow_that_was_refused_before_keeps_its_first_line`
- [ ] the one passing row that rule J contradicts changes only after a ruling (R1) → N/A — a decision of the coordinator
- [ ] one function in `.hooks/workflow_blocking.py` judges the facts of both forges, and `FORBIDDEN_WHEN` does not change → N/A — a place in the code; the table test proves its result
- [ ] each changed hook file stays under 1,000 lines, and no code moves only to make room → `tests/test_gitlab_ci.py::test_gitlab_paths_protected_and_hooks_stay_under_limits` (exists, no change)
- [ ] No hook entry gets an import, a file open, a process start or a pattern compile, except in the refused case (J5) → N/A — a measure with `hook_work.py`; the result goes in Verification
- [ ] one command prints accepted or refused with the first line, for `develop` and for the head, and reads only the workflow files and the config → N/A — a tool of the batch outside the repository; the coordinator runs it
- [ ] the Reader and one agent run read the refusal text, and the blind judge folder is ready → N/A — a read by a model; the agent run ends "BLOCKED" while the second model family has no usage, and the result goes in Verification

## Baseline + execution

Result: Passed
Evidence: On `4f1898b46`, ten test files gave 669 passed, exit 0: `tests/test_shipping_policy.py`, `tests/test_shard_workflow.py`, `tests/test_local_stack_setup.py`, `tests/test_ci_blocking.py`, `tests/test_gitlab_ci.py`, `tests/test_ci_default.py`, `tests/test_gitlab_ci_run_facts.py`, `tests/test_mise_cache.py`, `tests/test_workflow_step_lines.py` and `tests/test_shard_join.py`.
Execution: One builder. Order: the plan, the red tests, the ruling, the judgement with the GitHub facts, the GitLab facts, the refusal text checks, the comparison command. The coordinator runs the review through `challenge`.

Passing rows read before the tables, each with a join in its text (recorded from a run of the ten files):

- `tests/test_shipping_policy.py`: the row of R1 must change. The row of the two workflow files of this repository stays. The five refused sharded rows stay refused.
- `tests/test_shard_workflow.py`: the join test, the impact step test and the update test stay. Their joins have the wait and the guard.
- `tests/test_local_stack_setup.py`: the setup row has no join and stays.
- `tests/test_ci_blocking.py`: the row "shard merge step" has a guard and no `rest` job. It stays, because its project has no sharded gate.
- `tests/test_gitlab_ci.py` and `tests/test_gitlab_ci_run_facts.py`: the generated joins wait and stay.
- `features/backlog-batch-53/PLAN.md`: its rows on the join concern the proof file and an older workflow that stays as it is. None accepts an unsafe join.

## Risks + recovery

- How a host runs the jobs is not checked against the documents of GitHub or GitLab in this stage. This holds for the cells of a chain, `when: always` with `needs`, `optional: true`, the stage order, and a skipped job.
- A new stop in installed projects: a project with a workflow of its own can get a new refusal → the comparison on real projects before the last review round. The refusal prints the repair.
- Existing tests: the policy check is called in `tests/test_ci_default.py`, `tests/test_gitlab_ci.py`, `tests/test_local_stack_setup.py`, `tests/test_shard_workflow.py` and `tests/test_shipping_policy.py`. The file check is called in `tests/test_e2e_recording.py`, `tests/test_gitlab_ci.py`, `tests/test_gitlab_ci_run_facts.py`, `tests/test_local_stack_setup.py`, `tests/test_mise_cache.py`, `tests/test_shard_workflow.py`, `tests/test_workflow_step_lines.py` and, through the project scan, `tests/test_ci_blocking.py`. One expected value changes (R1). Tests that run the whole check on a project with a sharded gate come on top; the build stage lists and runs them.
- Shared reach: `ci_default.push_checks_gap` also calls `workflow_gap`, so setup does not write `ci` for an unsafe sharded workflow. Other local branches also change `.hooks/ci_jobs.py` and `.hooks/comments.py` (#962), `.hooks/comments.py` and `.hooks/whole_project.py` (#999), `.hooks/whole_project.py` (#1718) and `.hooks/gitlab_ci.py` (#1494). Which of them are still open is not checked.
- Cost: a project with no sharded gate, or a workflow with no join, gets no added work but one text search. A sharded project gets a second walk over the parsed jobs. The scan of a change opens the config one time, only for an unsafe join. No new pattern and no new import. This is the design; no code exists to measure yet.
- Boundary: no path outside the project folder.
- Size: `.hooks/ci_jobs.py` gets about 4 lines (998), `.hooks/gitlab_ci.py` about 30 (993), `.hooks/workflow_blocking.py` about 130 (512), `.hooks/whole_project.py` 1 (946) and `.hooks/comments.py` 2 (985). These are estimates. If the GitLab facts do not fit, the builder stops and reports the counts.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: The red run on `4f1898b46` with the new test file: 18 failed, 27 passed. The table test finds 50 and 142 wrong GitHub cells and 56 wrong GitLab cells for each policy. It asks nothing of the open cells; each gets its value from the ruling. The red rows already take reading A of R1, R2, R10 and R11, so another ruling there changes a test of this branch.
E2E: N/A — no user journey; the check reads a file.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product makes none.

Retro: Pending — the regression test is the prevention for this fault of the base branch. No new rule text.

Delivery target: Merge
Delivery: Pending — the comparison on real projects, the review and the pull request run.
