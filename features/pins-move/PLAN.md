# Pins move: a daily pull request for official copies (#1203) and a notice for a project's own action pins (#1708)

Status: Complete

## Outcome + scope

A daily job of this repository moves each due pin of an official copy and of a skill submodule, and opens one pull request. A project's CI check prints a notice, never a failure, for each action pin in the project's own workflow files that trails its newest release. Non-goals: a new secret or a personal token, a merge by the job, a move of the tool pins or the Python packages by the job, a file that setup installs for the job, a new blocking rule, a network call on a hook path.
Journeys: N/A — no person uses a screen here; a daily job and a CI check print lines and open a pull request.

## Sources + coverage

Sources: issue #1203 with its status comment, read in full; issue #1708 with its status comment, read in full; the batch note, read in full; the coordinator's task and shared rules of 23 Dec 2026, read in full; the coordinator's repair task of 23 Dec 2026, read in full; the GitHub documentation pages "GITHUB_TOKEN", "Trigger a workflow", "Approve runs from forks" and "Managing GitHub Actions settings for a repository", read in full
Reviewer: A fresh second reader and a text reader read the sources, this plan and the change. They found: a rename that hides a deletion from the path check; no check of the file mode; a list of pull requests that ends at 30 and that a fork can fill; step text that can end its code block; a notice that can fail the check; one pin for a person that holds back each other pin; no row for the skill submodules; the order "count first" of #1708 with no decision; two landed parts of #1708 under `Later`; one row that no source asks for; and three acceptance rows that cite a source for a rule of this plan. Each is repaired below.
Deliverables: None

- #1203, "The daily tool update moves the pinned commit, as for the other official skills.": In scope — the bump job moves each due pin of an official copy
- #1203, status comment, "The daily tool update must run `official_skills.py --bump` (and the same for the other official copies) by itself.": In scope — the bump job moves each due pin of an official copy
- Batch note, "source_pins.py": the skill submodules, which the same freshness check reads: In scope — the bump job moves a due skill submodule, and the publish step commits its new pin
- #1203, parts 1 to 3 (the pinned guidance, the owner skill, the checks): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); 23 Dec 2026: the batch note names only the scheduled move, and the status comment says these parts exist
- Batch note, "opens one pull request when files changed": In scope — the publish step gives each row of the closed table its result
- Batch note, "A pull request made with the workflow's own token may start no checks: settle that first.": In scope — the pull request text says that a person must select "Approve workflows to run"
- Task, "ask for no new secret and no personal token; give each job only the permissions it needs; never merge by itself; pin each action by commit": In scope — the workflow has two jobs with their own permissions
- Task, "The scheduled job only runs in this repository and is never installed into projects.": In scope — the two jobs run only in this repository
- Task, "say plainly what is missing": In scope — a refused pull request prints what a person can do
- #1708, suggestions 1 and 2: In scope — the three pins moved and the daily check reads each action pin of Hard Eng's own files
- #1708, suggestion 3, "a freshness finding for the action pins of a project's own workflow files.": In scope — an action pin of a project gets the result of the closed table
- Task, "a notice, never a failure": In scope — the notice never changes the result of the check
- Task, "it uses the age rule and holds of the action pin module": In scope — an action pin of a project gets the result of the closed table
- Task, "no network call on a hook path": In scope — outside GitHub Actions the check reads no workflow file and calls nothing
- #1708, "after a comparison on installed projects", and the batch note, "First count on copies of installed projects": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); 23 Dec 2026: the notice ships first, because it never fails a check; the count on installed projects is owed before the issue closes
- Repair task, a rename "hides a deletion" and "Check modes from the same output": In scope — the second job refuses each change that is not in the closed table of paths and modes
- Repair task, "a fork cannot hide or fake it": In scope — the own open pull request is found after any number of pull requests from forks
- Repair task, "refuse text with three backticks": In scope — the second job refuses text with three backticks before it pushes
- Repair task, "Nothing that the notice does may change the result": In scope — a notice that stops prints one line and the check passes
- Repair task, "a pin that needs a person must not hold back the pins that can move": In scope — the due pins move when another pin needs a person

## Repository context

Owners: `official_skills.py` (294 lines; the rebuild of the official copies, never installed), `.github/workflows/tool-pins.yml` (the daily job), `.hooks/dependency_bump.py` (the repairs of a freshness failure), `.hooks/action_pins.py` (47 lines; the form of an action pin), `.hooks/tool_pins.py` (296 lines; the age rule, the holds and the release reader), `.hooks/freshness.py` (738 lines; the freshness check)
Same cause: N/A — this change adds a job and a notice and repairs no broken behavior. Searched `.github/` and `.hooks/` for `--bump`, `dependency_bump.py bump` and `sync-official`: no workflow runs one.
Single source: the due target of a pin stays in `source_stale` of `.hooks/source_pins.py`, and its commands stay in `source_failure`; the job runs them through `due_repairs` and `apply_repairs`. The comparison of a pin with its newest release is one function in `.hooks/tool_pins.py` for the daily check and the notice. The files that Hard Eng installs stay in `INSTALLED_FILES` of `.hooks/update.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, as the coordinator's shared rules record. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.

- Decision: the GitHub documentation settles the first question. A pull request that a workflow opens with its own token creates check runs that wait for approval. A person with write access starts them with "Approve workflows to run". Only a GitHub App token or a personal token avoids that step. So the job opens a pull request, and one click starts its checks.
- Decision: a personal repository does not let a workflow open a pull request until its owner turns on "Allow GitHub Actions to create and approve pull requests". The job cannot read this setting. When GitHub refuses, the branch is there and the job fails with the link and the text for a person.
- Decision: the job takes the target of the freshness check, not the upstream head of `--bump`. A commit younger than two days stays out, and a dated hold of the `source-freshness` gate counts.
- Decision: a job with read access runs the outside code (Bun, mise, Biome). A second job with write access gets only the patch and its text. It reads the staged change with no rename detection, so a move shows as a deletion and an addition. The closed table for each changed path:

| New mode | Path in `.agents/skill-sources/` | File in an `official/` folder of a skill | Any other path |
| --- | --- | --- | --- |
| `160000` (a submodule commit) | pushed | refused | refused |
| `100644` (a plain file) | refused | pushed | refused |
| `000000` (a deletion) | refused | pushed | refused |
| any other, such as an executable or a symlink | refused | refused | refused |

- Decision: one refused path refuses the whole patch, and nothing is pushed. No official copy of today holds an executable file.
- Decision: the text for the pull request stands in code blocks. The second job refuses text with three backticks, because that text could end its block. Nothing is pushed.
- Decision: the job moves each pin by itself. A pin needs a person when it is off its branch, has no sync script, cannot be looked up, or its rebuild fails. The closed table for the first job:

| A pin moved | A pin needs a person | Result |
| --- | --- | --- |
| no | no | no patch; the job passes |
| no | yes | no patch; the job names the pin and fails |
| yes | no | the patch holds the moves; the job passes |
| yes | yes | the patch holds the moves; the output and the pull request text name the other pin; the job passes |

- Decision: the pull request text says that a person must select "Approve workflows to run" and names each pin that needs a person.
- Decision: the closed table for the publish step, for a patch and a text that pass. An open pull request decides first. An own open pull request comes from the branch `pins/official-copies` of this repository, not from a fork. The job asks GitHub for the pull requests of this branch and this owner, and reads every page.

| A pin moved | An own pull request is open | GitHub opens the pull request | Result |
| --- | --- | --- | --- |
| no | any | any | the second job does not run |
| yes | yes | any | nothing is pushed; the job prints the link and passes |
| yes | no | yes | the branch is written new, one pull request is opened, the job passes |
| yes | no | no | the branch is written new, the job prints what a person can do and fails |

- Decision: an open pull request stays as it is, because a person may have added a commit to it, and a push would ask for a new approval.
- Decision: the closed table for one action pin in a workflow file of a project. A pin is a line of the form of `.hooks/action_pins.py`; its version comment has three numbers. "Own" is a file in `.github/workflows/` that is not in `INSTALLED_FILES`. The notice needs a passed freshness check of a run in GitHub Actions of an installed project; in each other run nothing is read.

| The line is a pin of an own file | The release list can be read | A newer stable release is at least 2 days old | A hold names that release | Result |
| --- | --- | --- | --- | --- |
| no | any | any | any | not read |
| yes | no | any | any | a line that names the failed lookup |
| yes | yes | no | any | no line |
| yes | yes | yes | yes | the hold line of the daily check |
| yes | yes | yes | no | the pin is in the notice |

- Decision: no result of this table changes the result of the check, so this is no blocking rule. An error in the notice prints one line, and the check still passes. The lint refuses `except Exception`, so the code names the error classes.

## Acceptance + steps

- [x] Logic: the bump job moves each due pin of an official copy to the target of the freshness check, rebuilds the copy and writes the patch (#1203, status comment) → `tests/test_pins_pr.py::test_a_due_copy_moves_and_the_patch_holds_the_move`
- [x] Logic: the bump job runs only the `source-freshness` gate, writes no patch when nothing is due, and fails with no patch when the only due pin needs a person (batch note, "when files changed") → `tests/test_pins_pr.py::test_nothing_due_and_a_manual_pin_give_no_patch`
- [x] Logic: the publish step gives each row of the closed table its result (decisions: the publish table; an open pull request stays as it is) → `tests/test_pins_pr.py::test_the_publish_step_gives_the_result_of_the_table`
- [x] Logic: a refused pull request prints what a person can do (task, "say plainly what is missing") → `tests/test_pins_pr.py::test_a_refused_pull_request_prints_what_a_person_can_do`
- [x] Logic: the bump job moves a due skill submodule, and the publish step commits its new pin (batch note, "source_pins.py") → `tests/test_pins_pr.py::test_a_due_skill_submodule_moves_and_its_pin_is_published`
- [x] Logic: the due pins move when another pin needs a person, and the output and the pull request text name that pin (decision: the table of the first job) → `tests/test_pins_pr.py::test_a_pin_for_a_person_does_not_hold_back_the_others`
- [x] Logic: the second job refuses each change that is not in the closed table of paths and modes (decision: the table of paths and modes) → `tests/test_pins_pr.py::test_a_change_outside_the_table_is_refused`
- [x] Logic: the own open pull request is found after any number of pull requests from forks (decision: the publish table) → `tests/test_pins_pr.py::test_forks_cannot_hide_or_fake_the_own_pull_request`
- [x] Logic: the second job refuses text with three backticks before it pushes (decision: the text for the pull request) → `tests/test_pins_pr.py::test_text_that_ends_its_code_block_is_refused`
- [x] Logic: the pull request text says that a person must select "Approve workflows to run", and it passes the text rules of this repository (decision: the pull request text) → `tests/test_pins_pr.py::test_the_pull_request_text_passes_the_text_rules`
- [x] Logic: the workflow has two jobs with their own permissions, no secret and no merge (task, limits) → `tests/test_pins_pr.py::test_the_two_jobs_have_only_the_permissions_they_need`
- [x] Logic: the two jobs run only in this repository, and setup installs no such job (task, last line) → `tests/test_pins_pr.py::test_the_two_jobs_have_only_the_permissions_they_need` + `tests/test_tool_pins.py::test_the_pin_check_runs_daily_in_this_repository_only`
- [x] Logic: an action pin of a project gets the result of the closed table (#1708, suggestion 3) → `tests/test_action_notice.py::test_a_project_pin_gets_the_result_of_the_table`
- [x] Logic: the notice never changes the result of the check, and it has tested words (task, "a notice, never a failure") → `tests/test_action_notice.py::test_the_notice_prints_its_words_and_the_check_passes`
- [x] Logic: a notice that stops prints one line and the check passes (repair task, "Nothing that the notice does may change the result") → `tests/test_action_notice.py::test_a_notice_that_stops_prints_one_line_and_the_check_passes`
- [x] Logic: outside GitHub Actions the check reads no workflow file and calls nothing; Hard Eng itself gets no notice (task, "no network call on a hook path") → `tests/test_action_notice.py::test_only_a_ci_run_of_an_installed_project_reads_action_pins`
- [x] Logic: the three pins moved and the daily check reads each action pin of Hard Eng's own files; done before this change in `960d8173b` (#1708, suggestions 1 and 2) → `tests/test_tool_pins.py::test_an_action_pin_gets_the_result_of_the_table`
- [x] Logic: the old results of the tool pins and the freshness check stay (shared rules, "No check becomes weaker.") → `tests/test_tool_pins.py::test_an_action_pin_gets_the_result_of_the_table` + `tests/test_source_pins.py::test_pins_behind_the_cutoff_fail_with_one_step_each_and_pins_at_or_past_it_pass`

## Baseline + execution

Result: Passed
Evidence: On the branch point, a trial join of `main`, the eleven test files that call the owners gave 277 passed, exit 0.
Execution: One builder. The plan, then for each part a test commit that is red and a fix commit. The coordinator runs the hook timing, the review, push and delivery.

## Risks + recovery

- Risk: a person does not approve the runs. GitHub ends them after 30 days, and the freshness check of other branches still names the pin.
- Limit: while one pull request is open, later moves wait for it.
- Limit: a move needs a plan when it changes more than 20 lines of `SOURCE.json`, or adds or deletes a file that the size rule counts. The move of the web guidance of 14 Dec 2026 is such a move. A person adds the plan to the branch. The job gets no exemption from the size rule, because that would make a check weaker.
- Limit: a CI run that reuses a passed freshness result, or whose freshness check fails, prints no notice.
- Limit: an action pin with a tag, or with a comment of one or two numbers, is not read. A pin that a project adds to a file that Hard Eng installs is not read.
- Limit: each rebuild makes all copies again. A copy whose source cannot be read stops the move of each copy, but not of a skill submodule.
- Recovery: revert the change commits and delete the branch `pins/official-copies`. A closed pull request opens again the next day while its pin is due; a dated hold on the `source-freshness` gate stops that.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 23 and 24 Dec 2026, on the joined `develop`: static and quick pass. In the rest shard all gates pass but `source-freshness`, which gets HTTP 403 on this machine because it cannot read other repositories; CI runs it. `hook_work.py` on the pre-push entry: no more imports, file opens, process starts or pattern compiles than the base, and the CPU time is inside the band.
Earlier runs: Before the fixes, 11 of 11 cases of `tests/test_pins_pr.py` and 7 of 13 of `tests/test_action_notice.py` failed. After them, the thirteen test files that call the owners gave 301 passed, and the freshness files passed again with the variables of a GitHub run. After the second read, each repair had a test that failed first: 7 cases for the list of pull requests, 11 for the paths, modes and text, 3 for the notice and 1 for the pin that needs a person. The skill submodule test passed at once, because that move worked. The thirteen test files then gave 361 passed.
Trial: before the second read, the command of the first job started Bun, mise, uv and the bump on this machine, and stopped because GitHub refused the compare call without a token. The rebuild of all three copies from another real upstream commit took 5 seconds.
Count: on this repository and its two skill submodules, the reader finds 8 pins at 5 actions, and each is at the newest release tag, so the notice would name none. In 34 installed projects it finds 143 pins in 29 projects; how many of them trail was not counted, because this machine cannot read the releases of other repositories.
Workflow checks: `actionlint` and `zizmor` (offline, auditor persona) find nothing.
E2E: N/A — no user journey; the tests run the two steps on real local Git repositories.
Real service: N/A — the job runs only on GitHub after the merge; this machine has no approved account to open a pull request, and the coordinator starts the first run by hand.
AI calls: N/A — none.
Retro: No check moved an official copy, so a person had to run the move after the freshness check failed → `tests/test_pins_pr.py::test_a_due_copy_moves_and_the_patch_holds_the_move`. No new rule text.

Delivery target: Merge
Delivery: Pending — the review, the pull request run and the first run of the daily job.
