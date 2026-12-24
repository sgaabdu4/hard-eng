# One run owns staging, a store release starts only from main, and PR text has a sentence measure (#1665, #1204, #1122)

Status: Complete

## Outcome + scope

`check` finds a staging deploy that no one run owns until its test ends, and staging deploys of one project that hold different groups. It finds a `codemagic.yaml` store release that another branch than the release branch starts. `pr-text` refuses a PR body with a long sentence or paragraph. Non-goals: a live staging service, a live schema comparison, Fastlane, settings on the web of a CI service, commit messages, the Stop message and a word list.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings.

## Sources + coverage

Sources: issue #1665, read in full; issue #1204, read in full; issue #1122, read in full; the triage notes of the three issues, read in full.
Reviewer: a fresh reader ran inputs and found eleven faults (old projects could not record the lines, shared groups and stage order let two runs deploy, right set-ups and pull request lines were refused, promotion, tags and labels passed); each has a failing test and a repair. A second fresh reader found eight more: an issue list that took 21 s; stops after a unit or a letter; a job group hidden by the workflow group; later jobs of another branch, tag or production counted as tests; a record that another job changed; right set-ups with one deploying branch refused; no word on the cancelled waiting run; two named environments and a deploy that is none refused. Each has a failing test and a repair, and a near case that stays a finding
Deliverables: None

- #1665 suggestion 1, one run owns staging from its deploy to the end of its smoke test: In scope — a GitHub staging deploy with no group that holds from its deploy to its test is a finding
- #1665 suggestion 1, the same on GitLab: In scope — a GitLab staging deploy and each job after it share one `resource_group` with no `interruptible: true`, or it is a finding
- #1665 suggestion 1, the smoke test checks the deployed revision: In scope — The release flow text says that one run owns staging and that the test first compares the served revision with its own commit
- #1665 suggestion 2, evidence from another deployment is refused by name (guidance only, no check reads the test): In scope — The release flow text says that one run owns staging and that the test first compares the served revision with its own commit
- #1665 suggestion 1, the live schema, and suggestion 3, recovery of a state that a cancel left: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); no file of the project shows these, so the text states the limit
- #1665 acceptance, a pull request run cannot cancel a deploy: In scope — a pull request run in the same group cannot cancel the running deploy
- #1665 acceptance, two workflows or two branches cannot deploy at once: In scope — every staging deploy of one environment name holds a shared group
- #1665 acceptance, a later GitLab stage cannot lose staging: In scope — a GitLab job of a later stage with no `needs` is a test of the deploy
- #1665 acceptance, right set-ups stay free: In scope — a right set-up of staging ownership gives no finding
- A project keeps what it always had: In scope — an update records the old staging owner lines, and a new job or a changed job line is refused
- When the rules run: In scope — staging lines need the release flow and a CI job that names production, and store lines need a `codemagic.yaml` that names a store
- #1204 check 2, tags and labelled pull requests: In scope — a `tag` or `pull_request_labeled` event that starts a store release is a finding
- #1204 check 2, a promotion to production: In scope — a `release_promotion` to the production track is a store release unless `promote_as_draft` is true
- #1204 check 2, a guarded workflow: In scope — a `when.condition` that is exactly the release branch test stops the other ways
- #1122, lines that GitHub shows apart: In scope — a PR body line with its own lead starts its own paragraph, and issue lists and image text are not prose
- #1204 rule 1 and check 1, a store release with `shipping.base` on the default branch: In scope — a `codemagic.yaml` store release from main with `shipping.base` on main gives the steps to move to `develop`
- #1204 rule 1, a test track on `develop`: In scope — a store test track on `develop` gives no finding
- #1204 check 2, a store release from a branch other than main: In scope — a `codemagic.yaml` store release that a push to another branch than main starts is a finding
- #1204 rules 2 and 3 and check 3, the release PR and `update-pr`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the release flow text and `update-pr` do this already
- #1204 rule 4, a store config outside the repository, and other store build files: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a web setting cannot be read, and Fastlane names no trigger branch
- #1122 mechanism 1 and 2, the sentence measure of PR text: In scope — a PR body sentence over 20 words or a paragraph over 4 sentences is refused with its line and first words
- #1122 mechanism 1, the parts that the measure skips: In scope — code, quotes, tables, lists, folded blocks, Mermaid and form lines pass the sentence measure
- #1122 mechanism 2, commit messages, mechanism 4, the Stop message, and mechanism 5, the word list: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the triage of 12 Dec 2026 dropped them for hook work and false findings
- #1122 mechanism 3, Trello cards, and the added sentence measure of skill and rule text: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the triage kept only PR text, and the line limit for rule text is built
- a second reader, issue lists: In scope — a long issue list with words after it is read in linear time
- a second reader, stops: In scope — a unit or a lone letter before a stop ends its sentence, and a message names the line of the sentence
- a second reader, two groups: In scope — a job group that covers the deploy and its test counts beside the workflow group
- a second reader, later jobs: In scope — a later job that the staging run does not show is no test
- a second reader, the record: In scope — a recorded staging line stays when a later job or a third workflow comes
- a second reader, one deploying branch: In scope — a group of the ref passes when one branch deploys
- a second reader, the waiting run: In scope — the advice names `queue: max`, which keeps the waiting run
- a second reader, environments: In scope — two named staging environments are judged apart, and `deployment: false` is no deploy
- a second reader, the store guard: In scope — a release branch test that `&&` joins to another test is a guard
- The brief, a new finding must not stop a right project: In scope — The new findings are counted on the public workflow files, the test fixtures and the waiting PR bodies

## Repository context

Owners: `staging_hits` in `.hooks/release_staging.py` judges the request jobs; `owner_hits` in `.hooks/release_owner.py` judges the staging owner across the files; `.hooks/staging_runs.py` reads which branches deploy and which later jobs run; `workflow_kinds` in `.hooks/whole_project.py` calls the release check; `body_problems` in `.hooks/pr_text.py` holds the PR body rules; `measure_line` in `.hooks/text_walls.py` counts words and sentences.
Same cause: N/A — three new measures, no bug fix of an earlier change.
Single source: the sentence count stays in `measure_line`, and the limits 20 and 4 live in the new `.hooks/pr_size.py`. The count moved to `.hooks/sentence_measure.py`, which `text_walls.py` and `pr_size.py` both import, so a PR text check loads no plan module. The words staging and production stay in `environment_words`. Searched `.hooks/` for `codemagic`: only the list of host configs in `env_config.py` names it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "Smallest correct fix." (the coordinator's brief).

- Decision: GitHub holds a job group only while that job runs. So a deploy with a later test needs the group on the workflow. A single job may hold it itself.
- Decision: the staging owner lines have their own header, `CI staging owner`, which an update can record. Each line starts with the file and the job line and holds only that job. The reasons, with other jobs and files, stand under the header, which no record holds.
- Decision: a release line stays never recorded, as before.
- Decision: a condition, a trigger or an extended template that cannot be read gives no finding.
- Decision: the prose stops of a PR body apply to PR text only. The screen text rule counts as before.
- Decision: `cancel-in-progress` passes when absent or `false`, or as one of three exact forms that are false on a push to `develop`. With a pull request event, the group must also differ for that run.
- Decision: a group that names the run or the commit is new for each run, so it does not pass.
- Decision: a `preview` environment, a job that only a pull request starts, and a production job with the jobs after it are not judged.
- Decision: a store release is `submit_to_app_store: true`, or a Google Play `track: production` or promotion to it that is no draft. TestFlight and other tracks are test tracks.
- Decision: the sentence measure skips list items, as the issue says.

## Acceptance + steps

- [x] Logic: a GitHub staging deploy with no group that holds from its deploy to its test is a finding → `tests/test_release_staging_owner.py::test_a_github_staging_deploy_that_no_run_owns_is_a_finding`
- [x] Logic: a GitLab staging deploy and each job after it share one `resource_group` with no `interruptible: true`, or it is a finding → `tests/test_release_staging_owner.py::test_a_gitlab_staging_deploy_that_no_run_owns_is_a_finding`
- [x] Logic: a right set-up of staging ownership gives no finding → `tests/test_release_staging_owner.py::test_a_right_set_up_of_staging_ownership_passes`
- [x] Logic: a pull request run in the same group cannot cancel the running deploy → `tests/test_release_staging_owner.py::test_a_pull_request_run_that_shares_the_group_can_cancel_the_deploy`
- [x] Logic: every staging deploy of one environment name holds a shared group → `tests/test_release_staging_owner.py::test_two_workflows_with_different_groups_name_each_file`
- [x] Logic: a GitLab job of a later stage with no `needs` is a test of the deploy → `tests/test_release_staging_owner.py::test_a_later_stage_job_with_no_needs_runs_after_the_deploy`
- [x] Logic: an update records the old staging owner lines, and a new job or a changed job line is refused → `tests/test_release_staging_owner.py::test_an_update_records_the_old_lines_and_new_ones_are_refused`
- [x] Logic: staging lines need the release flow and a CI job that names production, and store lines need a `codemagic.yaml` that names a store → `tests/test_release_staging.py::test_the_staging_lines_print_under_the_production_header`
- [x] Logic: a `tag` or `pull_request_labeled` event that starts a store release is a finding → `tests/test_store_release.py::test_a_store_release_from_another_branch_is_a_finding`
- [x] Logic: a `release_promotion` to the production track is a store release unless `promote_as_draft` is true → `tests/test_store_release.py::test_a_right_store_set_up_passes`
- [x] Logic: a `when.condition` that is exactly the release branch test stops the other ways → `tests/test_store_release.py::test_a_guarded_release_with_the_release_branch_as_base_names_the_move`
- [x] Logic: a PR body line with its own lead starts its own paragraph, and issue lists and image text are not prose → `tests/test_pr_sentences.py::test_lines_that_github_shows_apart_are_not_one_sentence`
- [x] The release flow text says that one run owns staging and that the test first compares the served revision with its own commit → N/A — text
- [x] Logic: a `codemagic.yaml` store release that a push to another branch than main starts is a finding → `tests/test_store_release.py::test_a_store_release_from_another_branch_is_a_finding`
- [x] Logic: a `codemagic.yaml` store release from main with `shipping.base` on main gives the steps to move to `develop` → `tests/test_store_release.py::test_a_store_release_with_the_release_branch_as_base_names_the_move`
- [x] Logic: a store test track on `develop` gives no finding → `tests/test_store_release.py::test_a_right_store_set_up_passes`
- [x] Logic: a PR body sentence over 20 words or a paragraph over 4 sentences is refused with its line and first words → `tests/test_pr_sentences.py::test_a_long_sentence_or_paragraph_is_refused_with_its_line_and_first_words`
- [x] Logic: code, quotes, tables, lists, folded blocks, Mermaid and form lines pass the sentence measure → `tests/test_pr_sentences.py::test_text_that_is_no_prose_and_form_lines_pass`
- [x] Logic: a long issue list with words after it is read in linear time → `tests/test_pr_sentences.py::test_a_long_issue_list_with_words_after_it_is_read_fast`
- [x] Logic: a unit or a lone letter before a stop ends its sentence, and a message names the line of the sentence → `tests/test_pr_sentences.py::test_a_letter_or_unit_before_a_stop_ends_the_sentence`
- [x] Logic: a job group that covers the deploy and its test counts beside the workflow group → `tests/test_release_staging_repairs.py::test_a_job_group_that_covers_deploy_and_test_counts_beside_the_workflow_group`
- [x] Logic: a later job that the staging run does not show is no test → `tests/test_release_staging_repairs.py::test_a_github_job_that_no_staging_run_shows_is_no_test`
- [x] Logic: a recorded staging line stays when a later job or a third workflow comes → `tests/test_release_staging_repairs.py::test_a_recorded_line_stays_when_a_later_job_or_a_third_workflow_comes`
- [x] Logic: a group of the ref passes when one branch deploys → `tests/test_release_staging_repairs.py::test_a_group_of_the_ref_passes_when_one_branch_deploys`
- [x] Logic: the advice names `queue: max`, which keeps the waiting run → `tests/test_release_staging_repairs.py::test_the_advice_keeps_the_waiting_run`
- [x] Logic: two named staging environments are judged apart, and `deployment: false` is no deploy → `tests/test_release_staging_repairs.py::test_two_named_staging_environments_are_two_environments`
- [x] Logic: a release branch test that `&&` joins to another test is a guard → `tests/test_store_release.py::test_a_guard_that_is_one_part_of_the_condition_stops_the_other_ways`
- [x] The new findings are counted on the public workflow files, the test fixtures and the waiting PR bodies → N/A — a count
- [x] Logic: a workflow group of one push cannot cancel the deploy job, so its job group counts → `tests/test_release_staging_owner.py::test_a_workflow_group_of_one_push_cannot_cancel_the_deploy_job`

## Baseline + execution

Result: Passed
Evidence: On the starting commit `4707ee6db`, `check --static` and `check --quick` ran and each gate passed. The test shards were not run there.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results. The code review runs through `challenge`.

## Risks + recovery

- On GitLab a shared `resource_group` is free between two jobs. Only the process mode `oldest_first`, set through the GitLab API, closes that gap. `check` cannot read it.
- A later job with a condition that `check` cannot read is no test. So a real test behind an output of another job, or behind a variable, passes with no group.
- A later GitLab job with `changes` or `exists` in its rules is no test, unless its limits are those of the deploy.
- A `cancel-in-progress` expression that cannot be read passes, so it can cancel a deploy.
- A recorded line holds its file, job line and job name. A job that gets another reason keeps its recorded line. A renamed job or a new job line is new.
- A `workflow_dispatch` or scheduled run on the same group can still cancel a deploy. A GitLab `resource_group` that names the branch is not judged.
- A test in another workflow and a reusable workflow that deploys are not judged.
- The staging rules run only where a CI file names production and `shipping.base` is not the release branch.
- Two environment names are two environments, also when both names mean one server.
- A capital letter with a stop before a name that starts no sentence is read as an initial, so two sentences can count as one.
- A PR body that passed before can fail on its next edit.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the first tests commit, 25 of 67 tests of the three new test files failed. On the second, 42 of 97 failed. On the third, 46 of 162 tests of the four new test files failed. After the change all 162 pass.
Test files that name a changed module: 5,035 of 5,038 tests passed. Three fail, also without the change: `test_a_reftable_clone_still_names_its_default_branch` needs a newer Git, `test_a_guarded_retry_starts_no_smudge_filter_program` and `test_a_git_error_in_the_ignore_lookup_fails_check_with_a_plain_message`. After the last lint and type repairs, the release, PR text and screen text test files ran again: 577 of 578 passed, with only the Git failure.
Changed old tests: one old test gives its workflow a group. The long filler text of the PR body tests is now list items. The wrapped sentence test wraps at a longer first line. Four staging owner tests read the reason under the header, not in the line.
Gates: `check --quick` and `check --static` pass. `check --shard rest` fails only `source-freshness`, with HTTP 403.
Hook work: against the head of the release rules below this branch, each entry has no more counts than the base, and CPU stays inside the control band.
Project count: on 4 local clones, one project gets 2 new staging owner lines, as its group cancels a running staging deploy. No project gets a new release or store line.
The record was proved with `adopt` on a test project: a later job and a third workflow leave the recorded lines as they were.
Codex is not tested: the owner chose the Claude test only for changed rule text.
Agent case: a new Claude agent answered 5 questions on the changed release and pull request text rules from the guide alone; 5 of 5 right against a rubric written first.
Not checked: GitHub, GitLab and Codemagic were not run with these files; the review through `challenge`.
E2E: N/A — no user journey changes; the findings come from local files and local text.
Real service: N/A — no outside service is called.
Retro: N/A — the readers' findings are repaired here with a failing test each; no new rule or ADR follows.

Delivery target: Merge
Delivery: Pending — required remote proof.
