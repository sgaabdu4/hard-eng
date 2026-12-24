# One run owns staging, a store release starts only from main, and PR text has a sentence measure (#1665, #1204, #1122)

Status: Ready

## Outcome + scope

`check` finds a staging deploy that no one run owns until its test ends. It finds a `codemagic.yaml` store release that another branch than the release branch starts. `pr-text` refuses a PR body with a long sentence or paragraph. Non-goals: a live staging service, a live schema comparison, Fastlane, settings on the web of a CI service, commit messages, the Stop message and a word list.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings.

## Sources + coverage

Sources: issue #1665, read in full; issue #1204, read in full; issue #1122, read in full; the triage notes of the three issues, read in full.
Reviewer: Pending
Deliverables: None

- #1665 suggestion 1, one run owns staging from its deploy to the end of its smoke test: In scope — a GitHub staging deploy with no group that holds from its deploy to its test is a finding
- #1665 suggestion 1, the same on GitLab: In scope — a GitLab staging deploy and each job after it share one `resource_group` with no `interruptible: true`, or it is a finding
- #1665 suggestion 1, the smoke test checks the deployed revision: In scope — The release flow text says that one run owns staging and that the test first compares the served revision with its own commit
- #1665 suggestion 2, evidence from another deployment is refused by name: In scope — The release flow text says that one run owns staging and that the test first compares the served revision with its own commit
- #1665 suggestion 1, the live schema, and suggestion 3, recovery of a state that a cancel left: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); no file of the project shows these, so the text states the limit
- #1665 acceptance, two staging pipelines cannot test each other's deployment: In scope — a right set-up of staging ownership gives no finding
- #1204 rule 1 and check 1, a store release with `shipping.base` on the default branch: In scope — a `codemagic.yaml` store release from main with `shipping.base` on main gives the steps to move to `develop`
- #1204 rule 1, a test track on `develop`: In scope — a store test track on `develop` gives no finding
- #1204 check 2, a store release from a branch other than main: In scope — a `codemagic.yaml` store release that a push to another branch than main starts is a finding
- #1204 rules 2 and 3 and check 3, the release PR and `update-pr`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the release flow text and `update-pr` do this already
- #1204 rule 4, a store config outside the repository, and other store build files: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a web setting cannot be read, and Fastlane names no trigger branch
- #1122 mechanism 1 and 2, the sentence measure of PR text: In scope — a PR body sentence over 20 words or a paragraph over 4 sentences is refused with its line and first words
- #1122 mechanism 1, the parts that the measure skips: In scope — code, quotes, tables, lists, folded blocks, Mermaid and form lines pass the sentence measure
- #1122 mechanism 2, commit messages, mechanism 4, the Stop message, and mechanism 5, the word list: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the triage of 12 Dec 2026 dropped them for hook work and false findings
- #1122 mechanism 3, Trello cards, and the added sentence measure of skill and rule text: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the triage kept only PR text, and the line limit for rule text is built
- The brief, a new finding must not stop a right project: In scope — The new findings are counted on the public workflow files, the test fixtures and the waiting PR bodies

## Repository context

Owners: `staging_hits` in `.hooks/release_staging.py` judges the staging jobs; `workflow_kinds` in `.hooks/whole_project.py` calls the release check; `body_problems` in `.hooks/pr_text.py` holds the PR body rules; `measure_line` in `.hooks/text_walls.py` counts words and sentences.
Same cause: N/A — three new measures, no bug fix of an earlier change.
Single source: the sentence count stays in `measure_line`, and the limits 20 and 4 live in the new `.hooks/pr_size.py`. The count moved to `.hooks/sentence_measure.py`, which `text_walls.py` and `pr_size.py` both import, so a PR text check loads no plan module. The words staging and production stay in `environment_words`. Searched `.hooks/` for `codemagic`: only the list of host configs in `env_config.py` names it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "Smallest correct fix." (the coordinator's brief).

- Decision: GitHub holds a job group only while that job runs. So a deploy with a later test needs the group on the workflow. A single job may hold it itself.
- Decision: `cancel-in-progress` passes when absent or `false`, or as one of three exact forms that are false on a push to `develop`.
- Decision: a group that names the run or the commit is new for each run, so it does not pass.
- Decision: a `preview` environment and a job that only a pull request starts are not judged, as each request has its own preview.
- Decision: a store release is `submit_to_app_store: true`, or a Google Play `track: production` that is no draft. TestFlight and other tracks are test tracks.
- Decision: the sentence measure skips list items, as the issue says.

## Acceptance + steps

- [x] Logic: a GitHub staging deploy with no group that holds from its deploy to its test is a finding → `tests/test_release_staging_owner.py::test_a_github_staging_deploy_that_no_run_owns_is_a_finding`
- [x] Logic: a GitLab staging deploy and each job after it share one `resource_group` with no `interruptible: true`, or it is a finding → `tests/test_release_staging_owner.py::test_a_gitlab_staging_deploy_that_no_run_owns_is_a_finding`
- [x] Logic: a right set-up of staging ownership gives no finding → `tests/test_release_staging_owner.py::test_a_right_set_up_of_staging_ownership_passes`
- [x] The release flow text says that one run owns staging and that the test first compares the served revision with its own commit → N/A — text
- [x] Logic: a `codemagic.yaml` store release that a push to another branch than main starts is a finding → `tests/test_store_release.py::test_a_store_release_from_another_branch_is_a_finding`
- [x] Logic: a `codemagic.yaml` store release from main with `shipping.base` on main gives the steps to move to `develop` → `tests/test_store_release.py::test_a_store_release_with_the_release_branch_as_base_names_the_move`
- [x] Logic: a store test track on `develop` gives no finding → `tests/test_store_release.py::test_a_right_store_set_up_passes`
- [x] Logic: a PR body sentence over 20 words or a paragraph over 4 sentences is refused with its line and first words → `tests/test_pr_sentences.py::test_a_long_sentence_or_paragraph_is_refused_with_its_line_and_first_words`
- [x] Logic: code, quotes, tables, lists, folded blocks, Mermaid and form lines pass the sentence measure → `tests/test_pr_sentences.py::test_text_that_is_no_prose_and_form_lines_pass`
- [x] The new findings are counted on the public workflow files, the test fixtures and the waiting PR bodies → N/A — a count

## Baseline + execution

Result: Passed
Evidence: On the starting commit `4707ee6db`, `check --static` and `check --quick` ran and each gate passed. The test shards were not run there.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results. The code review runs through `challenge`.

## Risks + recovery

- A project with its test in the deploy job and a later job that only reports must still move the group to the workflow.
- On GitLab a shared `resource_group` is free between two jobs. Only the process mode `oldest_first`, set on GitLab, closes that gap.
- A test in another workflow, a test with no `needs` in a later GitLab stage and a reusable workflow are not judged.
- The staging check runs only where the release check runs: a CI file names production and `shipping.base` is not the release branch.
- A PR body that passed before can fail on its next edit.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: On the tests commit, 25 of 67 tests of the three new test files failed; after the change all 67 pass. The other 42 expect no finding.
Test files of the changed functions: 1291 tests passed in one run and 1642 in a second one. Two tests fail there and also fail without the change: `test_a_reftable_clone_still_names_its_default_branch` needs a newer Git, and `test_a_guarded_retry_starts_no_smudge_filter_program` fails alone on the starting commit.
Changed old tests: the shared `hits` helper drops the staging owner lines, which have their own test file. One old test gives its workflow a group. The long filler text of the PR body tests is now list items.
Gates: `check --quick` and `check --static` pass each gate; the plan check waits for the second reader.
Hook work: `hook_work.py` found one more import on pre-push, so the release module now loads only when a CI file or `codemagic.yaml` asks for it. After that, the pre-push counts equal the base. The other entries did not rise.
New findings: the 5 public workflow files of this repository have no staging job and no `codemagic.yaml` exists, so 0. In the release test files, 202 of 254 staging fixture calls give the new staging finding; those small fixtures set no group. No `codemagic.yaml` fixture gives a finding.
PR bodies: the sentence measure refuses 2 of 16 waiting bodies, one sentence each, of 27 and 37 words. With list items measured it would refuse 14 of 16.
Not checked: GitHub, GitLab and Codemagic were not run with these files; the agent case on the rule text; the review through `challenge`; the full test shards.
E2E: N/A — no user journey changes; the findings come from local files and local text.
Real service: N/A — no outside service is called.
