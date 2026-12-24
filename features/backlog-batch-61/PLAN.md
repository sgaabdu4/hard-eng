# Backlog batch 61: a sharded workflow whose join can pass without a successful rest job is refused (#1750)

Status: Complete

## Outcome + scope

The workflow check refuses a sharded workflow when its join can end green without a successful `rest` job of the same run. One rule serves GitHub and GitLab. Non-goals: a change of a generated workflow, a change for a project with no sharded gate, a check of the host's own branch protection.
Journeys: N/A — no screen and no user role; a person who keeps a workflow by hand can read one printed line.

## Sources + coverage

Sources: issue #1750 (`issue-1750.md`), read in full; the coordinator's builder brief of 22 Dec 2026 for this batch (`builder-brief.md`), read in full; the shared rules for builders (`shared-rules.md`), read in full; the coordinator's rulings of 22 Dec 2026 on R1 to R12 with their addendum (`coordinator-rulings-1.md`), read in full; the record of review round 1 (`record-r1.txt`) and the coordinator's rulings on it (`coordinator-rulings-r1.md`), read in full
Reviewer: One second reader read only the first three sources and a copy of the first form of this plan; the rulings came later. Lacking: a second edit in the refusal of a form with two faults, the GitLab `rest` job with a condition, a script test that can be skipped, the condition that leaves the join out, the files that other branches change, the list of tests, the size of the two calling files, and a ruling on the departures. Wrong: the words of the J1 and J3 lines, `R4` open for `ci` too, a guard example that is not safe, reading B of R2, R5 and R7 without the words of the source, and a cost line that hid one file read. Each one is repaired below. Kept: the shared rules are how to work, so they have no coverage rows; the Swift fault below is reported and not put off by this plan. A later fresh reader of 24 Dec 2026, who did not build this, ran workflows in many styles on `develop` and on this branch. It found four faults, and each one is repaired: safe guards in usual styles were refused, a GitLab rule that no merge request reaches was judged and a `needs` in a rule was not, a `rest` job that a skipped job can skip got the edit "add a job", and an edit could leave two jobs that wait for each other or name a job of a later stage.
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
- Brief, "No passing row there may change its expectation. If one must, stop and tell me which and why.": In scope — the row of R1 keeps its claim with a safe join, and its old join is a refused row
- Rulings, "no cell goes from refused to accepted. Keep that count in a test": In scope — no cell goes from refused to accepted
- Rulings R7 and R9, a whole check beside the join, and `rest` split by language: In scope — the join must name each job that runs the gates of `rest`, also a whole check and each language part
- Rulings R10, "Name the three in the plan, each with a row, and one near-miss row for each": In scope — each cell of table H has its result for both forges and both policies
- Rulings, addendum, "The printed line for a GitLab join whose `needs` does not name the `rest` job says what Hard Eng can prove, not what GitLab does.": In scope — a GitLab join that does not name the `rest` job gets the sentence on the proof, and `when: always` keeps the sentence on a green end
- Round 1, rule X, "the new check reads the command of a `run` step with the SAME reader as the existing check": In scope — a join that is written with a line break, quotes or a comment is judged as on one plain line
- Round 1, rule Y, "never a job that needs itself": In scope — no printed edit makes a job need itself
- Round 1, rule Z, the same-job form with both directions: In scope — each cell of the same-job table has its result for both forges and both policies
- Rulings, "Run `actionlint` on each printed GitHub edit": In scope — `actionlint` and `zizmor` report nothing on the printed edits
- Rulings R8, a workflow of another name with `local`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026, R8: "no change, as a stated limit in the plan and in the pull request text."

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

### Table H: the head, after the rulings

"Ends green" means: the host lets the pull request merge on this job. These host sentences were read by the coordinator on 22 Dec 2026, not by the builder:

- GitHub Actions, "Using conditions to control job execution": "A job that is skipped will report its status as "Success". It will not prevent a pull request from merging, even if it is a required check."
- GitLab CI/CD YAML reference, `when: on_success`: "Run the job only when no jobs in earlier stages fail." `when: always`: "Run the job regardless of the status of jobs in earlier stages." "Jobs with `allow_failure: true` in earlier stages are considered successful, even if they failed."
- GitLab, `needs:optional`: "If the needed job is not present, the job can start when all other needs requirements are met."

The two checks are judged one by one. The file check reads only `hard-eng.yml` and gives the numbers for `local`. The policy check reads a GitHub workflow of any name and gives the numbers for `ci`. The first row that fits decides. The result is equal for both.

GitHub: 4 waits, 2 conditions, 9 guards and 4 `rest` jobs, and 5 cells with a value that `develop` refuses.

| # | Wait for `rest` | Condition of the join | Guard | `rest` job | Result | Changed `ci` | Changed `local` |
|---|---|---|---|---|---|---|---|
| 1 | any | any | any | own condition, or may fail | refused | 0 | 0 |
| 2 | any | `always()`, `failure()`, one that skips | any | any | refused | 0 | 0 |
| 3 | `needs` names it | `${{ !cancelled() }}` | counts | in each run, also as a docs-only pair | accepted | 0 | 0 |
| 4 | any | none, `!cancelled()` | any | absent, or no fallback pair | refused | 0 | 144 |
| 5 | all else | | | | refused | 138 | 138 |

Row 3 in one sentence: the join runs when the `rest` job failed, was skipped or is missing its result, its guard then fails, and a failed required check stops the merge.

A guard counts in these closed forms. Each has a near miss that does not count:

| Form that counts | Near miss |
|---|---|
| the generated block: the first four lines of the step, `if [ "$CHECKS" != success ] \|\| [ "$TESTS" != success ]; then`, the `echo`, `exit 1` and `fi`, with one of the two variables set to `${{ needs.<rest>.result }}` in the `env` of the step | the same block with no `exit 1` |
| a step with `if: needs.<rest>.result != 'success'` and `run: exit 1`; lines that only `echo` can stand before `exit 1` | the same step with `== 'failure'`, or with a command after `exit 1` |
| the same step, with other conditions joined by `||` and no `(` or `[` in them | the same condition with `&&` or in brackets |
| the same step, with `contains(needs.*.result, …)` for each of `failure`, `cancelled` and `skipped`, joined by `||` | the same condition without `skipped` |
| a step with one `run` line of shell tests joined by `&&`, such as `test "${{ needs.<rest>.result }}" = success`; also with `[ ]`, `[[ ]]`, `==`, or a variable of the `env` of the step | the same line that reads another job, or with `|| true` |
| a step that starts with `if [ "${{ needs.<rest>.result }}" != success ]; then`, lines that only `echo`, `exit 1` and `fi`; more tests can be joined by `||`, in the same spellings | the same block with `&&`, or with a line before it |
| the generated Swift block, the two lines of `Require every check job to pass` and no more, with `IMPACT`, and `LINUX` or `APPLE` for the job, set to the results in the `env` of the step | the same block with one more line, or with a value that is typed |

Such a step can have a `name`, an `id`, an `env` and a `timeout-minutes`, and its condition can stand in `${{ }}`. A guard step with another condition, or one that may fail, does not count.

GitLab: 9 waits, 5 conditions and 3 script tests, and the cells with a value that `develop` refuses.

| # | Wait for `rest` | Condition of the join | Script test of its own | `rest` job | Result | Changed |
|---|---|---|---|---|---|---|
| 1 | any | any | any | absent, `allow_failure` on the job or in a rule, a filter, a shell condition | refused | 0 |
| 2 | any | `on_failure`, `manual`, a rule with `never` | any | any | refused | 0 |
| 3 | `needs` names it, also with `optional: true` | success only | any | in each run | accepted | 0 |
| 4 | all else | | | | refused | 108 |

GitLab takes the first rule that matches. So only the rules up to the first one for each merge request decide, and the `when` and the `needs` of such a rule replace those of the job.

Row 3 in one sentence: the merge gate is the pipeline, the `rest` job is in each merge request pipeline and has no `allow_failure`, so a failed `rest` job fails the pipeline.

R6 closes the list of accepted GitLab forms: "`needs` names the `rest` job". So a join that waits only by its stage, or through another job, is refused too. The first form of this plan accepted both.

"The `rest` job" is a closed set. It is one job that runs `check --shard rest` or the whole check in each run; when a workflow has more than one, one of them is enough. Or it is the set of jobs that split that check by language; then the join must name and guard each of them.

Changed cells: GitHub 138 with `ci` and 282 with `local`; GitLab 108 with each policy. No open cell stays. No cell goes from refused to accepted.

### Rules X, Y and Z, after review round 1

Rule X: one function, `read_run` in `.hooks/workflow_blocking.py`, reads the text of a `run` step. It joins the lines that end with `\` and removes comments and quotes. `ci_jobs.step_runs_check` and the join judgement both call it. A step is a join when that text holds the merge command, also when a pipe or `|| true` follows it, and also as `--shard=merge`. A command that `echo` or `printf` prints is none; only the part of the line after the last `;`, `&` or `|` counts for that. The function is in that file and not in `.hooks/ci_jobs.py`, which has no room for it.

Rule Y: no edit names the join as a job to wait for.

Rule Z, the same-job form: one job runs `check --shard rest`, or the whole check, and `check --shard merge`. Read by the builder on 22 Dec 2026:

- GitLab documentation, page `ci/yaml/script`, "Ignore non-zero exit codes": "When script commands return an exit code other than zero, the job fails and further commands do not execute."
- GitHub documentation, reference page on expressions, status check functions: "A default status check of `success()` is applied unless you include one of these functions." The functions are `success()`, `always()`, `cancelled()` and `failure()`.

So a step condition with none of the four functions does not let the step run after a failed step. A condition with one of them is refused. This is the closed test for "an expression that the code cannot read". Both sentences were read on the pages themselves on 23 Dec 2026. The GitHub page also says that `success()` "is automatically applied to `if` conditions that don't contain a status check function". So this closed test stays.

GitHub, 324 cells: 5 `rest` steps, 3 orders, 4 conditions of the merge step, 4 steps between, 3 heads of the job.

| # | `rest` step | Order | Merge step | Steps between | Job | Result |
|---|---|---|---|---|---|---|
| 1 | plain, whole check, or a docs-only pair | before the merge step | no condition, or one with no status function | the same | `${{ !cancelled() }}`, or no `needs` | accepted, 36 |
| 2 | all else | | | | | refused |

Row 1 in one sentence: no job result can make GitHub skip the job, and a failed `rest` step fails the job, so the required check is red. The policy check refuses 12 of the 36, as `develop` does, because their merge step has a condition with no pair.

GitLab, 360 cells: 3 `rest` lines, 3 orders, 8 conditions, a line between or not, 3 heads of the job.

| # | `rest` line | Order | Condition | Job | Result |
|---|---|---|---|---|---|
| 1 | plain, or the whole check | a line before the merge line | success only | no `allow_failure` | accepted, 24 |
| 2 | all else | | | | refused |

Row 1 in one sentence: a failed `rest` line fails the job, the job has no `allow_failure`, so the pipeline fails, and the pipeline is the merge gate.

Changed cells, from accepted on `develop` to refused: GitHub 84 with `local` and 108 with `ci`; GitLab 76 with each policy. No cell goes from refused to accepted.

### A Swift workflow that a person splits by hand

The printed shard note asks a person to split the `hard-eng` job. In a Swift workflow that gives `impact`, `linux`, `apple`, the numbered tests and the join. The `apple` job has the generated condition `${{ needs.impact.outputs.apple != 'false' }}`, so it can be skipped. The first form of this branch refused this safe workflow, and `develop` accepts it.

- A job with exactly this condition, `needs: impact` and only `--only-language swift` in its checks counts as the Swift part. The join must name and guard it with the other part.
- Its guard may let `skipped` pass only when it also stops on each result of `impact` that is not `success`. So the printed step is `- {if: needs.impact.result != 'success' || needs.apple.result != 'success' && needs.apple.result != 'skipped', run: exit 1}`, and the edit of `needs` names `impact` too.

### Stated limits

- A shard from a variable is not resolved. `--shard "$SHARD"` with a matrix that holds `rest` does not count as the `rest` job, so that workflow is refused. A join with `--shard "$SHARD"` and `SHARD: merge` is not seen as a join, so it is accepted, as on `develop`. The repair of both is the word itself in the command.
- The check does not judge how the `impact` job makes its output `apple`; `develop` does not either.
- A safe guard in a form outside the table is refused: for example `always() && …`, `join(needs.*.result)`, `toJSON(needs)` for an action, or two tests on two lines. The line says that the join does not prove its result, not that it is unsafe. The printed step can stand beside such a guard.
- A guard that is a shell block with `[[ ]]` needs `bash`, the default shell of a GitHub step. For a job in a container with no `bash`, GitHub takes `sh`, which cannot read it. The check does not look at the container.
- With a policy file of another name, the check does not judge `defaults.run.shell`; `develop` does not either.
- A value of a wrong kind that GitHub refuses too, such as a mapping in the `needs` of a job or a list for `continue-on-error`, stops the check with a Python error, as on `develop`.
- A same-job form in another order, or with both checks in one step or line, is refused although a failed `rest` check fails that job too. The closed form is one order, and the repair is to move one step.
- A same-job form is refused when the merge step, or a step between the `rest` step and the merge step, has a condition that names `success()`, `always()`, `cancelled()` or `failure()`. This holds also for an upload with `if: always()` between them, although the failed `rest` step fails that job too. The check does not read such a condition. The repair is to remove the condition, or to move that step to a place after the merge step. A step before the `rest` step, or after the merge step, can have each condition.

- With `local`, only `hard-eng.yml` and `.gitlab-ci.yml` are read. A GitHub workflow of another name with an unsafe join is not refused (R8).
- A `rest` job in a called workflow does not count as a `rest` job (R9). The refusal then asks for a job in the same file.
- When a project has two complete workflows for pull requests, the policy check accepts it when one of them is safe, as `develop` does for a whole check.
- A run that a person or a newer push cancels: the generated join has `!cancelled()`, so it does not run then. What GitHub reports for it is not checked. The rule accepts the generated form.
- A GitLab join that waits only by its stage, or through another job, is refused although GitLab's default order can make it safe. The repair is one line.
- The GitLab rule needs the project setting that a failed pipeline stops the merge. The check cannot read that setting.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks. It ordered a stop before the fix code: "I rule on the tables. Only then do you build." The rulings of 22 Dec 2026 on R1 to R12 then ordered the build. The coordinator owns review, push and delivery.
Decision: "sharded" comes from the config, as in the policy check. If it came from a join in the workflow text, J3 breaks, and the passing row "shard merge step" of `tests/test_ci_blocking.py` must change too.

Decision: the policy check calls a new function `policy_gap` in `.hooks/workflow_blocking.py`, which calls `ci_jobs.workflow_gap` and then judges the joins. `ci_default.push_checks_gap` calls it too. A workflow with an unsafe join still counts as the caller of a safe one.
Decision: a workflow that `develop` refuses keeps its lines, and the join is judged only when nothing else is found (J2).

The rulings of 22 Dec 2026 on the open points:

- R1: `tests/test_shipping_policy.py::test_with_a_sharded_gate_the_rest_and_merge_jobs_are_the_whole_check` keeps its claim. Old join: `needs: t`, `if: ${{ !cancelled() }}`, no guard. New join: `needs: [t, c]`, the same condition, and the guard step for `c`. Why: the row proves that `rest` and `merge` are the whole check, not that a join may leave out the wait. The old join is now a refused row of the same file.
- R2, refuse: a GitHub join with no condition is skipped when `rest` fails, and the host counts it as "Success". So the join must run and fail.
- R3, refuse: a GitHub wait through another job.
- R4, refuse: no complete `rest` job. The refusal names that job first.
- R5, accept `optional: true` only where the present check proves that the `rest` job is in each merge request pipeline.
- R6, refuse: a shell line of the project is an open form.
- R6, addendum: the rule stays, and the line for a join whose `needs` does not name the `rest` job says that Hard Eng cannot prove the wait. A join that also runs after a failed job keeps the sentence on a green end, because it is true there.
- R7: a job with the whole check counts as the `rest` job, so the join must wait for it.
- R8, no change: a stated limit.
- R9: the join waits for each language part; a called workflow does not count.
- R10: three guard forms count. The fresh read of 24 Dec 2026 added the generated Swift block. The brief of the later fresh read of that day asks that safe guards in usual styles pass, so the table has the other spellings of the same forms.
- R11: one refusal lists every edit, in the order in which a person makes them.
- R12: the GitHub facts are in `.hooks/workflow_blocking.py`.

### The refusal lines, word for word

The file check puts `<file>:1 ` before the line. The policy check puts its usual sentence before it and names the file in the same way. For a workflow that it refuses today, its first sentence stays. `join`, `checks` and `parts` stand for the job names of the project. The line starts with these words, then lists the edits, with a number when there is more than one. The Reader changed the first words of this plan; the edits are the same:

`` job `join` does not prove that it ends green only after a successful `check --shard rest` of the same run: (1) <edit>, (2) <edit> ``

A GitLab join that runs only after success, and whose `needs` does not name the `rest` job, gets this start in its place. When that job runs the whole check, the line says `check` and not `check --shard rest`:

`` job `join` does not name job `checks` of the same pipeline in `needs`, so Hard Eng cannot prove that job `join` ends green only after a successful `check --shard rest` in job `checks`: <edit> ``

For a GitLab join that also runs after a failed job, the first sentence ends with `of the same pipeline`, because `run` can also be a run of the job. With more than one edit it goes on with `, so make each of these changes`, because a reader could take the numbers for a choice.

| Fault | Edit |
|---|---|
| no job has the `rest` check | add a job `rest` with the runner, the tools and the `BASE_SHA` of your other check jobs, and with this step: `- run: python3 .hooks/hard-eng.py check --base "$BASE_SHA" --shard rest` |
| the `rest` step has no fallback pair | remove the condition `if: steps.impact.outputs.docs_only != 'true'` from the `check --shard rest` step of job `checks` |
| `needs` does not name the `rest` job | set `needs: [parts, checks]` in job `join` |
| the same on GitLab, when `needs` holds a mapping | add `- checks` to `needs` of job `join` |
| GitHub, the join has no `!cancelled()` | set `if: ${{ !cancelled() }}` on job `join`, because a join that GitHub skips after a failed job `checks` counts as passed |
| GitHub, no guard counts | add this as the first step of job `join`: `- {if: needs.checks.result != 'success', run: exit 1}` |
| GitLab, a rule for merge requests has a `needs` with no `rest` job | remove `needs` from each merge request rule of job `join`, because it replaces the `needs` of the job and does not name job `checks` |
| GitLab, the `rest` job or a numbered job is in a later stage, and `needs` changes | set `stage: lint` in job `join`, because a job cannot name a job of a later stage in `needs` |
| a job that the join must wait for waits for the join, itself or through others, and `needs` changes | remove `join` from `needs` of job `checks`, because jobs that wait for each other in a circle never start |
| GitLab, the join runs after any result | set `when: on_success` in job `join` (in a rule: in each merge request rule of job `join`), so that it does not run when job `checks` fails |

A job name that YAML reads as something else, such as `rest: all` or `yes`, stands in double quotes in the `needs` edit.

The guard is not the form with `test` in `run`, because `zizmor` with the persona of the gate reports template injection for it. It reports none for the printed step. 
The edits come in the order of this table. The `needs` line keeps the jobs that the join names now and adds the numbered test jobs and the `rest` job. The check does not look at the runner and the tools of a new `rest` job, so the edit names them.

A job that runs the `rest` check and the merge itself, in a form that is not accepted, gets this start. With the whole check, `the whole `check`` stands in place of `check --shard rest`:

`` job `join` runs `check --shard rest` itself, but not in the form that Hard Eng can prove: <edit> ``

A missing `!cancelled()` or a condition on the `rest` step gets the sentence of the first form. The edits:

| Fault | Edit |
|---|---|
| GitHub, the `rest` step is not before the merge step | move `check --shard rest` to a step before the `check --shard merge` step of job `join` |
| GitHub, a step has a condition with a status check function | remove the condition `if: always()` from step 2 of job `join`, because Hard Eng cannot prove that this step is skipped after a failed step |
| GitHub, the job can be skipped | set `if: ${{ !cancelled() }}` on job `join`, because a join that GitHub skips after a failed job `parts` counts as passed |
| GitLab, the `rest` line is not before the merge line | move `check --shard rest` to a `script` line before the `check --shard merge` line of job `join` |
| GitLab, the job runs after any result | set `when: on_success` in job `join`, so that it does not run when a job that it waits for failed |

## Acceptance + steps

- [x] Regression: each cell of table H has its result for both forges and both policies; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py`, `.hooks/gitlab_ci.py`, `.hooks/whole_project.py` and `.hooks/comments.py` → `tests/test_join_needs_rest.py::test_each_cell_of_the_table_has_its_result`
- [x] Regression: each new refusal names the job and every edit, and the edits give a pass; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py`, `.hooks/gitlab_ci.py`, `.hooks/whole_project.py` and `.hooks/comments.py` → `tests/test_join_needs_rest.py::test_each_new_refusal_names_every_edit_and_the_edits_give_a_pass`
- [x] Regression: each form of the issue, by its own small text, is refused with its line word for word; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py`, `.hooks/gitlab_ci.py`, `.hooks/whole_project.py` and `.hooks/comments.py` → `tests/test_join_needs_rest.py::test_each_form_of_the_issue_is_refused_with_its_line_word_for_word`
- [x] Regression: the policy check says the same line for a workflow of any name; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py` and `.hooks/gitlab_ci.py` → `tests/test_join_needs_rest.py::test_the_policy_check_says_the_same_line_for_a_workflow_of_any_name`
- [x] Logic: a guard that passes before the fix too: no workflow that setup writes gets a new refusal → `tests/test_join_needs_rest.py::test_no_workflow_that_setup_writes_is_refused`
- [x] Logic: a guard that passes before the fix too: with no sharded gate the result of each cell equals `develop` → `tests/test_join_needs_rest.py::test_a_project_with_no_sharded_gate_keeps_each_result`
- [x] Logic: a guard that passes before the fix too: a workflow that was refused before keeps its first line → `tests/test_join_needs_rest.py::test_a_workflow_that_was_refused_before_keeps_its_first_line`
- [x] Regression: the row of R1 keeps its claim with a safe join, and its old join is a refused row; the fix changes `.hooks/workflow_blocking.py`, `.hooks/ci_jobs.py` and `.hooks/ci_default.py` → `tests/test_shipping_policy.py::test_a_workflow_that_does_not_run_the_whole_check_on_every_pull_request_is_refused`
- [x] Logic: no cell goes from refused to accepted → `tests/test_join_needs_rest.py::test_no_cell_goes_from_refused_to_accepted`
- [x] Regression: the join must name each job that runs the gates of `rest`, also a whole check and each language part; the fix changes `.hooks/workflow_blocking.py` and `.hooks/gitlab_ci.py` → `tests/test_join_needs_rest.py::test_the_join_must_name_each_job_that_runs_the_rest_gates`
- [x] Regression: a GitLab join that does not name the `rest` job gets the sentence on the proof, and `when: always` keeps the sentence on a green end; the fix changes `.hooks/workflow_blocking.py` → `tests/test_join_needs_rest.py::test_each_form_of_the_issue_is_refused_with_its_line_word_for_word`
- [x] Logic: a join that is written with a line break, quotes or a comment is judged as on one plain line (review round 1; a fault of the first form of this branch) → `tests/test_join_own_rest.py::test_a_join_in_another_written_form_is_judged_as_on_one_plain_line`
- [x] Logic: each cell of the same-job table has its result for both forges and both policies (review round 1; a fault of the first form of this branch) → `tests/test_join_own_rest.py::test_each_cell_of_the_same_job_table_has_its_result`
- [x] Logic: no printed edit makes a job need itself (review round 1; a fault of the first form of this branch) → `tests/test_join_own_rest.py::test_no_printed_edit_makes_a_job_need_itself`
- [x] Logic: each refusal of the same-job form is word for word, and its edits give a pass (review round 1; a fault of the first form of this branch) → `tests/test_join_own_rest.py::test_each_same_job_refusal_is_word_for_word_and_its_edits_give_a_pass`
- [x] Logic: the Swift split that the shard note asks for is accepted, and with one-line guards too (fresh read of 24 Dec 2026; a fault of the first form of this branch) → `tests/test_join_swift_split.py::test_the_split_that_the_shard_note_asks_for_is_accepted` + `tests/test_join_swift_split.py::test_a_swift_split_with_one_line_guards_is_accepted`
- [x] Logic: a changed Swift guard block and a Swift job in another form are refused → `tests/test_join_swift_split.py::test_a_changed_guard_block_is_refused` + `tests/test_join_swift_split.py::test_a_swift_job_in_another_form_is_no_language_part`
- [x] Logic: the printed edits of a Swift split give a pass → `tests/test_join_swift_split.py::test_the_printed_edits_of_a_swift_split_give_a_pass`
- [x] Logic: a guard can have an `id`, a `timeout-minutes` and `${{ }}` → `tests/test_join_swift_split.py::test_a_guard_may_have_an_id_a_time_limit_and_expression_marks`
- [x] Logic: a job name that needs quotes has them in the printed edit → `tests/test_join_swift_split.py::test_a_job_name_that_needs_quotes_has_them_in_the_printed_edit`
- [x] Logic: a safe guard in a usual style is accepted, and its near miss is refused (later fresh read of 24 Dec 2026; a fault of the first form of this branch) → `tests/test_join_hand_forms.py::test_a_safe_guard_in_a_usual_style_is_accepted` + `tests/test_join_hand_forms.py::test_a_near_miss_of_a_usual_guard_is_refused`
- [x] Logic: a `rest` job that a skipped job can skip is safe with a guard → `tests/test_join_hand_forms.py::test_a_rest_job_that_a_skipped_job_can_skip_is_safe_with_a_guard`
- [x] Logic: only the GitLab rules that a merge request reaches decide, with their own `when` and `needs` → `tests/test_join_hand_forms.py::test_only_the_rule_of_a_merge_request_decides` + `tests/test_join_hand_forms.py::test_the_rule_of_a_merge_request_can_make_the_join_unsafe`
- [x] Logic: the edits leave no two jobs that wait for each other, and no job that names a job of a later stage → `tests/test_join_hand_forms.py::test_the_edits_never_leave_two_jobs_that_wait_for_each_other` + `tests/test_join_hand_forms.py::test_a_gitlab_join_before_the_stage_of_the_rest_job_moves`
- [x] `actionlint` and `zizmor` report nothing on the printed edits → N/A — a run of two tools on the edited texts; the result goes in Verification
- [x] one function in `.hooks/workflow_blocking.py` judges the facts of both forges, and `FORBIDDEN_WHEN` does not change → N/A — a place in the code; the table test proves its result
- [x] each changed hook file stays under 1,000 lines, and no code moves only to make room → `tests/test_gitlab_ci.py::test_gitlab_paths_protected_and_hooks_stay_under_limits` (exists, no change)
- [x] No hook entry gets an import, a file open, a process start or a pattern compile, except in the refused case (J5) → N/A — a measure with `hook_work.py`; the result goes in Verification
- [x] one command prints accepted or refused with the first line, for `develop` and for the head, and reads only the workflow files and the config → N/A — a tool of the batch outside the repository; the coordinator runs it
- [x] the Reader and one agent run read the refusal text, and the blind judge folder is ready → N/A — a read by a model; the agent run ends "BLOCKED" while the second model family has no usage, and the result goes in Verification

## Baseline + execution

Result: Passed
Evidence: On `4f1898b46`, ten test files gave 669 passed, exit 0: `tests/test_shipping_policy.py`, `tests/test_shard_workflow.py`, `tests/test_local_stack_setup.py`, `tests/test_ci_blocking.py`, `tests/test_gitlab_ci.py`, `tests/test_ci_default.py`, `tests/test_gitlab_ci_run_facts.py`, `tests/test_mise_cache.py`, `tests/test_workflow_step_lines.py` and `tests/test_shard_join.py`.
Execution: One builder. Order: the plan, the red tests, the rulings, the plan and the red rows of the rulings, the fix, the refusal text checks, the comparison command. The coordinator runs the review through `challenge`.

Passing rows read before the tables, each with a join in its text (recorded from a run of the ten files):

- `tests/test_shipping_policy.py`: the row of R1 changes by the ruling. The row of the two workflow files of this repository stays. The five refused sharded rows stay refused.
- `tests/test_shard_workflow.py`: the join test, the impact step test and the update test stay. Their joins have the wait and the guard.
- `tests/test_local_stack_setup.py`: the setup row has no join and stays.
- `tests/test_ci_blocking.py`: the row "shard merge step" has a guard and no `rest` job. It stays, because its project has no sharded gate.
- `tests/test_gitlab_ci.py` and `tests/test_gitlab_ci_run_facts.py`: the generated joins wait and stay.
- `features/backlog-batch-53/PLAN.md`: its rows on the join concern the proof file and an older workflow that stays as it is. None accepts an unsafe join.

## Risks + recovery

- Not checked in the host documents: how GitLab treats a job whose `needs` job failed, and what a GitHub job gets for the result of a job that is not in its `needs`. No accepted cell stands on one of them.
- A new stop in installed projects: a project with a workflow of its own can get a new refusal → the comparison on real projects before the last review round. The refusal prints the repair.
- Existing tests: the policy check is called in `tests/test_ci_default.py`, `tests/test_gitlab_ci.py`, `tests/test_local_stack_setup.py`, `tests/test_shard_workflow.py` and `tests/test_shipping_policy.py`. The file check is called in `tests/test_e2e_recording.py`, `tests/test_gitlab_ci.py`, `tests/test_gitlab_ci_run_facts.py`, `tests/test_local_stack_setup.py`, `tests/test_mise_cache.py`, `tests/test_shard_workflow.py`, `tests/test_workflow_step_lines.py` and, through the project scan, `tests/test_ci_blocking.py`. One expected value changes (R1). Tests that run the whole check on a project with a sharded gate come on top; the build stage lists and runs them.
- Shared reach: `ci_default.push_checks_gap` also calls `workflow_gap`, so setup does not write `ci` for an unsafe sharded workflow. Other local branches also change `.hooks/ci_jobs.py` and `.hooks/comments.py` (#962), `.hooks/comments.py` and `.hooks/whole_project.py` (#999), `.hooks/whole_project.py` (#1718) and `.hooks/gitlab_ci.py` (#1494). Which of them are still open is not checked.
- Cost: a project with no sharded gate, or a workflow with no join, gets no added work but one text search. A sharded project gets a second walk over the parsed jobs. The scan of a change opens the config one time, only for an unsafe join. No new pattern and no new import. Measured in a fresh process, each changed hook file loads the same number of modules and compiles the same number of patterns as on `develop`. The result of `hook_work.py` is in Verification.
- Boundary: no path outside the project folder.
- Size: `.hooks/ci_jobs.py` 992 lines (`develop` 994), `.hooks/gitlab_ci.py` 982 (972), `.hooks/workflow_blocking.py` 990 (384), `.hooks/whole_project.py` 996 (996) and `.hooks/comments.py` 996 (996). The next change of the join judgement needs a new module.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 23 Dec 2026, on the joined `develop`: static and quick pass. In the rest shard all gates pass but `source-freshness`, which gets HTTP 403 on this machine because it cannot read other repositories; CI runs it. The nine test files of the two checks: 653 passed. The red proof on the head before the rebase: six red runs, none wrong. `hook_work.py` on the head before the rebase: no hook entry has more imports, file opens, process starts or pattern compiles than its base, and the CPU time is inside the band. A Reader with no context read the changed reason for a step condition; it named the right change for both forms and found no false statement.
Repair of 24 Dec 2026: before it, 20 of the 24 rows of `tests/test_join_swift_split.py` failed; after it all pass, with the two other join test files (128 tests). `actionlint` reports nothing on a Swift split with the printed guards. Static and quick pass, and the rest shard passes but for `source-freshness` (HTTP 403).
Second repair of 24 Dec 2026, on the newer `develop`: before it, 27 of the 60 rows of `tests/test_join_hand_forms.py` failed; after it all pass, with the three other join test files. 207 different workflow texts, from 71 older trees of the setup code and each older workflow of this repository, and 20 texts of today for four languages: no result differs from `develop`. The scan of a project copy with an unsafe join prints the refusal, and `develop` prints nothing. 1,702 changed guard scripts that the check accepts ran in `bash` with each result that is not `success`: none ended green. The 137 test files that name a changed module: five tests fail, and each fails for a reason of this machine: one has no Swift compiler, and the other four fail on `develop` too. A change of `hard-eng.yml` with a join loads `.hooks/ci_jobs.py` when the process does not hold it; no other change costs more. Then the reader of a shell test became plain text, as the security and type checks ask, and the 24 files that call the two checks passed again, 1,330 tests. Static and quick pass, and the rest shard passes but for `source-freshness` (HTTP 403). `hook_work.py` did not run again after this repair, and `actionlint` and `zizmor` did not read the new printed edits; the two new GitLab edits and the circle edit are read only by the tests.
Hook cost after that repair: `hook_work.py` on 24 Dec 2026, all five hook entries: no more imports, file opens, process starts or pattern compiles than the branch point, and the CPU time is inside the control band.
Earlier runs: The final test files on `develop`: 34 failed, 124 passed; the first form, before the rulings, gave 18 failed, 27 passed. On the head the same files passed, 158 tests. The new GitLab sentence: 10 failed, 58 passed without its fix, and 68 passed with it. The clear words for a join with `when: always`: 5 failed, 63 passed without the fix, and 68 passed with it. The first static run found one fault, a set that a loop built each time; it is repaired in its own commit, and static, quick and rest then passed. They passed again after the rebase onto `56a211d87`. The 70 test files that name a sharded gate or one of the two workflow files: 4,291 passed, 1 failed; the one failure is `tests/test_swift.py::test_xccov_coverage_fails_for_a_production_file_missing_from_the_report`, which needs a Swift compiler that this machine does not have. The wording and the function form changed after that run; the tests of this change and of the two policy files ran again.
Review round 1 gave three faults, and rules X, Y and Z repair them. The tests of these rules on the head before the repair: 31 failed, 73 passed. After it they pass, 36 in the new file. The first static run after the repair found an in-process cache; it is removed, and the join judgement reads fewer steps instead. Each newly refused same-job cell names its edits, and the edits give a pass, for both forges and both checks.
A new Reader read eight same-job lines with their files. It named the right change for each one. It found "a step of its own", "remove the line", a plain `check` and "a failed job" unclear; each is reworded, and it then named no unclear target.
The count for each direction: 146 generated texts, none with a new refusal. Cells from refused to accepted: 0 for both forges and both checks. With no sharded gate each cell keeps its result.
The printed edits: 282 refused GitHub cells give 84 different texts after the edits. `actionlint` and `zizmor` report nothing on a printed edit; what they report comes from the short test text around it. The own workflow of this repository, made unsafe and then repaired by the three edits, gives no report from either.
The Reader read each form of the line two times, in two wordings. After its second report only the reason for the join condition changed, and nobody read that last form again but the agent case. It read the new GitLab sentence one time; then the sentence got the name of the job in place of "it", and the job that runs the check. A new Reader with no context then read the three GitLab forms with their files. It named the right change for each one. It found three unclear parts in the form with two faults: `:1`, "of the same run" and the two numbers. The last two are repaired, and the same Reader then named both changes and no unclear word. `:1` stays, because each line of the check for this file has it. The first Reader asked for quotes around the job names, numbers, the name of the step to change, the parts of a new `rest` job and the reason for the join condition; each is in the text now. Not changed: "replace or combine" for `if`, because `develop` refuses each other condition first; "keep the options" of `needs`, because a list with options gets the `add` edit.
The agent case `join-refusal-edits`: one Claude run gave the repaired job with the three edits and the right two answers. It ended "BLOCKED", because the judge family has no usage. The blind judge folder is ready.
E2E: N/A — no user journey; the check reads a file.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product makes none.

Retro: The check asked only that the `rest` job and the join exist, and not that the join waits for it → `tests/test_join_needs_rest.py::test_each_cell_of_the_table_has_its_result`. No new rule text.

Delivery target: Merge
Delivery: Pending — the review and the pull request run.
