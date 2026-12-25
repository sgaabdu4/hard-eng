# Let a project that deploys without a Sentry address, or on each merge, take an update

Status: Complete

## Outcome + scope

A project takes a Hard Eng update when its base branch already deploys with no Sentry DSN, or already releases on each merge. The update records both findings as old debt, so they stay visible and must shrink as every recorded finding does. A change that causes one of them is still stopped, also inside an update. Non-goals: secrets, switched-off checks, secret uploads and `CI reuse`, which no record may ever hold; the finding texts; the release flow itself.
Journeys: N/A — no person uses a screen here.

## Sources + coverage

Sources: N/A — two failed update pull requests of installed projects, read in full by this task; no issue and no brief.
Deliverables: None

## Repository context

Owners: `never_recorded`, `scan_rules`, `recorded_rules` and `base_rules` in `.hooks/debt_rules.py`; `NEVER_RULES` in `.hooks/debt.py`; the two sentences on old debt in `.agents/skills/he/references/env-config.md` and `.agents/skills/he/references/integrations.md`.
Same cause: a rule that a new release brings, and whose finding only the owner can settle, was marked as never recordable. The update that carries the rule then fails on a finding the project had before, and the text of that finding asks to merge the update first. Other places: every kind that `never_recorded` names was compared with the real findings of 27 installed projects at their update commit. Only these two kinds occur, in 20 projects. The others are about secrets or switched-off checks and stay as they are. The gate side refuses failing tests, lockfiles and zero-delay timers, which stay as they are too.
Single source: `new_deploy` is the only place that decides whether such a finding is new. Paths searched: `.hooks`, `tests`, `.agents`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner asked on 25 Dec 2026 that the blocked projects can take the update.
Decision: the base tree decides, not the text of the change. These findings name a job or a file and no line, so the usual test of an added line cannot tell old from new. Facts and result: the same finding stands on the base commit → old, recorded or passed while the record waits; it does not stand there → new, refused and never recorded; no base is known (a first install by hand) → old.
Decision: the scratch copy of the base commit gets the project's own default branch name, because the release finding names that branch.
Decision: an environment file fix beside an update still has to settle the Sentry finding, as before (`env_blocking_finding`).

## Acceptance + steps

- [x] Regression: an update records a deploy that the base already has with no DSN → `tests/test_debt_deploys.py::test_an_update_records_a_deploy_the_base_already_has_with_no_dsn`; fixed file `.hooks/debt_rules.py`
- [x] Regression: an update records a release on each merge and stops a second job → `tests/test_debt_deploys.py::test_an_update_records_a_release_on_each_merge_and_stops_a_second_job`; fixed files `.hooks/debt.py` and `.hooks/debt_rules.py`
- [x] Regression: the release finding of a default branch with another name is recorded → `tests/test_debt_deploys.py::test_an_update_records_the_release_of_a_default_branch_with_another_name`; fixed file `.hooks/debt_rules.py`
- [x] Regression: a second deploy with no DSN is new beside a recorded one → `tests/test_debt_deploys.py::test_a_second_deploy_with_no_dsn_is_new_beside_a_recorded_one`; fixed file `.hooks/debt_rules.py`
- [x] Logic: an update that removes the DSN itself is stopped → `tests/test_debt_deploys.py::test_an_update_that_removes_the_dsn_itself_is_stopped`
- [x] Logic: a change that removes the DSN after the update is stopped → `tests/test_debt_deploys.py::test_a_change_that_removes_the_dsn_after_the_update_is_stopped`
- [x] Logic: an update that adds a release on each merge itself is stopped → `tests/test_debt_deploys.py::test_an_update_that_adds_a_release_on_each_merge_itself_is_stopped`
- [x] Logic: a stored secret is still never recorded → `tests/test_debt_deploys.py::test_a_stored_secret_is_still_never_recorded_beside_a_deploy` and `tests/test_debt_schedule.py::test_secret_env_config_findings_are_never_recorded`
- [x] Logic: a deploy that the base lacks is never old debt → `tests/test_strict_refusals.py::test_check_fails_the_project_and_a_deploy_the_base_lacks_is_never_old_debt`

## Baseline + execution

Result: Passed
Evidence: develop 84a1a962d is green. The update pull requests of two installed projects fail there with `rule HE-ENV-CONFIG has 1 finding that hard-eng.debt.json can never record` and `rule CI production deploy has 1 finding that hard-eng.debt.json can never record`.
Execution: one session, one branch from `origin/develop`: this plan, the failing tests, the fix.

## Risks + recovery

- The base commit is written to a scratch folder once more when such a finding exists. It is kept for the rest of the run. Recovery: revert the fix commit.
- A recorded finding ends within ten counted pull requests, so each such project must still add its Sentry address and move to the release flow in that time. This is the usual rule for old findings.

## ux_reference

N/A — no screen; the change is in the record of old findings.

## Verification

Result: Passed
Evidence: The first three Regression tests and the test of a second deploy fail on the test commit and pass with the fix. On Linux, Python 3.13, with the CI variables set, each test file on its own: the 36 files of the debt record, of joins and of the environment rules, and each file that names a changed module, gave 2104 passed and 1 failed. The failure is `test_a_reftable_clone_still_names_its_default_branch`: the Git 2.43 of this machine cannot make a reftable clone, and the test is untouched. Real projects: on copies of the 20 blocked projects, the update commit with the repaired files was recorded and then judged as CI judges it. All 20 pass, each with its one to three old lines in the record. Two things were assumed there: that the files come from a verified release, because the repair has none yet, and the gates of those projects were left out. On one of them the gates ran too, and `adopt --update` recorded the update. Independent review: clean in its one round, by a separate session that tried to get a new finding recorded inside an update, while a record waits and after it.
E2E: N/A — no user journey.
Real service: N/A — no outside service called.
AI calls: N/A — no AI call.
Retro: (1) A new rule was marked as never recordable, although only the owner can settle it, so its own update could not merge → `tests/test_debt_deploys.py::test_an_update_records_a_deploy_the_base_already_has_with_no_dsn` holds the first case and `test_an_update_records_a_release_on_each_merge_and_stops_a_second_job` the second. (2) The trial of the last release compared projects without judging an update pull request, so nobody saw the stop → None — the trial on copies now records and judges the update commit. (3) Three old tests asserted that such a finding is never recordable → None — two keep their meaning through `env_blocking_finding`, one changed on purpose.

Delivery target: Merge
Delivery: Pending — required remote proof.
