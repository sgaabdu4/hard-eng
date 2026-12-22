# A dependency update with a plan keeps its debt exemption

Status: Complete

## Outcome + scope

A dependency update that needs a plan, because its lock gains or loses entries, owes no old debt fix; non-goals are any change of the plan rule, any new reading of lock content, a lighter plan form, `go.sum` and the rebuild.
Journeys: N/A — no screen changes; a developer runs the printed update command and ships it as one pull request with a plan.

## Sources + coverage

Sources: Issue #1320 and its comment, read in full; the coordinator's brief for batch 47, read in full; the coordinator's later point on end 2 about plan files, read in full; the coordinator's rulings on the report, read in full; the coordinator's later messages on the `ship` fault and on round 1, and the records of round 1 and of the closed check, read in full
Reviewer: A second reader read only the issue, the brief and the draft plan. It found that the exemption words of end 4, the both case of end 1, the base answer for other paths, two claims of end 5, the reason to change `dependency_versions.py`, a row for a changed range form and the tests of the builder readings were missing. All are added. It found no rule that no source states. It ran before the coordinator's later messages, which add the rows on plan files and on the printed sentence.
Deliverables: None

- #1320, the printed step cannot pass: In scope — a dependency update with a plan, whose lock gains or loses entries, owes no old debt fix
- #1320, count a lock change as version-only when entries come or go, a route that the brief stops: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1320 comment, a changed range form as version-only in the plan rule, a route that the brief stops: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1320 comment, both cases under a plan: In scope — a lock with a changed range form keeps the exemption too
- Brief, end 1, proof: In scope — the existing tables stay unchanged, with new rows for a lock that gains an entry, loses one, and both
- Brief, end 2, other paths: In scope — Any other path gives the base answer
- Brief, end 4, the words: In scope — with a plan the pull request keeps the dependency update exemption from debt fixes
- Brief, end 5, order: In scope — path first, content after
- Brief, end 1: In scope — For every set of changed files, `dependency_bump_needs_no_plan` gives the same answer as on `origin/develop`
- Brief, end 2, the new form: In scope — The debt rule has one new passing form, stated by what MAY be in the change
- Brief, end 2, something moved: In scope — At least one manifest, pin file or pointer must have changed
- Coordinator, end 2, plan files: In scope — Plan files means only the plan files of this change: the files that the plan check itself takes as the plans of the change
- Coordinator, end 2, other plan names: In scope — A changed file that only has a plan file's name, or a plan of other work that the change edits, gives the base answer
- Coordinator ruling, the printed sentence: In scope — two sentences of at most 20 words each
- Coordinator ruling, the reading checks: In scope — Run the Writing Great Skills Reader on the two sentences, and one Claude and one Codex judge case that reads them from the code
- Brief, end 3: In scope — A lock file is never judged by a model of its content in this batch
- Brief, end 4: In scope — The printed refusal names a step that can pass
- Brief, end 5, reads: In scope — No added process start and no added file read for a change that holds another path
- Brief, end 5, hooks: In scope — The hook entries (stop, pre-push, session, guard) get no added call on their normal path
- Brief, limit, the plan stays: In scope — A lock change with entries that come or go still needs a plan and its review; only the debt duty is removed
- Brief, limit, a wrong lock: In scope — A pull request of this form with a wrong lock is caught by the plan's review and by the checks, not by this rule
- Coordinator ruling, end S, callers: In scope — every caller of a function that this branch changed gets the `develop` answer, except the two debt callers that the issue names
- Coordinator, round 1, the sentence: In scope — the sentence is printed only when the whole change, with every changed path before any path is taken out, is a change that the new form takes once a plan is added
- Coordinator, round 1, the load: In scope — no load of `dependency_versions` for a change that holds another path
- Brief, not in scope: any change of `lock_lines.py` or `dependency_versions.py` content rules, a lighter plan form, `go.sum` and the rebuild: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/change_size.py` `bump_with_notes` judges the files of a dependency bump, path first; the plan rule and the debt rule both ask it. `.hooks/debt_change.py` `dependency_bump` answers as on `develop` by default; the debt rule alone passes `planned`, from `debt_change.record_problems` and `debt_schedule.keeps_schedules`. `.hooks/dependency_versions.py` `versions_only` judges content. `change_size._verdict` adds the printed sentence where `bump_with_notes`, asked with every changed path, takes the change. `.hooks/project_files.py` owns the path forms of a dependency file.
Same cause: batch 42 tried to judge lock content and was stopped after three review rounds; nothing of it lands. The fault here is that the debt rule reuses the path list of the plan rule, so any plan file removes the exemption.
Single source: lock names are `project_files.DEPENDENCY_LOCKS`, plan paths `plans.is_plan_path`, root notes `change_size._bump_note`, candidate paths `project_files._bump_candidate`. No second list is written.
Callers, by `command grep -rn "<name>(" .hooks`: `dependency_bump` has `debt_change.record_problems` and `debt_schedule.keeps_schedules`, which pass `planned`, and `ship_scope.ship_size`, which does not. `bump_with_notes` has `debt_change.dependency_bump`, `change_size.dependency_bump_needs_no_plan` and `change_size._verdict`. The reason of `_verdict` reaches `size_verdict`, which `change_size.plan_not_needed`, `challenge`, `challenge_tree.join_verdict` and `ship_scope.ship_size` read. `ship_size` has `ship_scope.delivery_scope`, `ship_actions` and `ship_status`. `planned_update_note`, `update_versions_only`, `is_lock` and `plans_of_change` are new, with callers only in this change. Moved to `project_files`: `PROTECTED_DIRECTORIES`, read by `change_size._is_protected` and `_is_dependency_file`; `_is_dependency_file`, read by `change_size._file_reason`, `_bump_candidate`, `dependency_versions` and `challenge_carry`; `_pin_file`, read by `_bump_candidate` and `dependency_versions.versions_only`; `_bump_candidate`, read by `change_size.bump_with_notes` and `_verdict`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the brief authorizes local test and fix commits on this branch. The coordinator owns review, push and delivery.

## Acceptance + steps

The new form. The plan rule asks as before. The debt rule also takes a change when every file is one of these: a manifest, pin file or skill pointer that `versions_only` passes; a lock file of the owner's list, in a place where a dependency file counts, with any content; a root note; the debt file; a plan of this change. At least one manifest, pin file or pointer changed. All else gets the base answer.

Four builder readings, each with a test row:

- An MCP file is not a manifest, pin file or pointer, so a change that holds one gets the base answer.
- A lock file that is added or removed is a lock file with any content.
- The form does not ask for a plan file; the plan rule asks for one by itself.
- The plan check also takes a plan of other work that the change edits, and it cannot tell such a plan from a carried-on plan. So only a plan that the base does not hold counts. This is one condition more than the owner has.

- [x] Regression: a dependency update with a plan, whose lock gains or loses entries, owes no old debt fix → `tests/test_planned_update.py::test_an_update_with_its_plan_owes_no_tenth`; the fix changes `.hooks/change_size.py`, `.hooks/dependency_versions.py`, `.hooks/debt_change.py`, `.hooks/debt_schedule.py`, `.hooks/project_files.py` and `.hooks/challenge_carry.py`. `dependency_versions.py` only gains the choice of which files `versions_only` judges and which plans are of this change; no content rule changes.
- [x] Logic: For every set of changed files, `dependency_bump_needs_no_plan` gives the same answer as on `origin/develop`; A lock change with entries that come or go still needs a plan and its review; only the debt duty is removed; the existing tables stay unchanged, with new rows for a lock that gains an entry, loses one, and both → `tests/test_planned_update.py::test_a_lock_that_gains_or_loses_entries_still_needs_a_plan`
- [x] Logic: every caller of a function that this branch changed gets the `develop` answer, except the two debt callers that the issue names → `tests/test_planned_update.py::test_ship_still_needs_a_plan_for_a_changed_lock`, `tests/test_planned_update.py::test_the_plan_check_still_needs_a_plan_for_the_same_change` and `tests/test_planned_update.py::test_every_caller_outside_the_debt_rule_answers_as_develop`
- [x] Logic: the sentence is printed only when the whole change, with every changed path before any path is taken out, is a change that the new form takes once a plan is added → `tests/test_planned_update.py::test_the_step_is_printed_only_where_the_debt_rule_takes_the_change` and `tests/test_planned_update.py::test_a_verdict_on_a_commit_prints_no_step`
- [x] Logic: no load of `dependency_versions` for a change that holds another path → `tests/test_planned_update.py::test_a_refusal_for_a_change_with_another_path_loads_no_version_rule`
- [x] Logic: The debt rule has one new passing form, stated by what MAY be in the change; At least one manifest, pin file or pointer must have changed; Any other path gives the base answer; an MCP file gets the base answer, an added or removed lock has any content, and no plan file is asked for → `tests/test_planned_update.py::test_the_debt_rule_takes_only_the_planned_update_form`
- [x] Logic: Plan files means only the plan files of this change: the files that the plan check itself takes as the plans of the change; A changed file that only has a plan file's name, or a plan of other work that the change edits, gives the base answer → `tests/test_planned_update.py::test_the_debt_rule_takes_only_the_planned_update_form`
- [x] Logic: The printed refusal is two sentences of at most 20 words each; the first keeps the words of `develop`, and the second says what a plan gives → `tests/test_planned_update.py::test_the_refusal_names_the_planned_update`
- [x] Logic: Run the Writing Great Skills Reader on the two sentences, and one Claude and one Codex judge case that reads them from the code → `tests/test_agent_rule_cases.py::test_planned_step_prompt_holds_the_printed_line`
- [x] Logic: A lock file is never judged by a model of its content in this batch; a lock with a changed range form keeps the exemption too → `tests/test_planned_update.py::test_the_debt_rule_takes_only_the_planned_update_form`
- [x] Logic: The printed refusal names a step that can pass: with a plan the pull request keeps the dependency update exemption from debt fixes → `tests/test_planned_update.py::test_the_refusal_names_the_planned_update` and `tests/test_planned_update.py::test_one_update_passes_the_plan_check_and_owes_no_debt_cut`
- [x] Logic: No added process start and no added file read for a change that holds another path, path first, content after → `tests/test_planned_update.py::test_a_change_with_another_path_starts_no_process` and `tests/test_planned_update.py::test_a_refusal_for_a_change_with_another_path_loads_no_version_rule`
- [x] Logic: The hook entries (stop, pre-push, session, guard) get no added call on their normal path → N/A — no hook gets a new step; the debt check tests one more path form for each name that is no dependency file, and a refusal of a change that the new form takes asks that form once. The coordinator measures hook work.
- [x] Logic: A pull request of this form with a wrong lock is caught by the plan's review and by the checks, not by this rule → N/A — a stated limit under Risks.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `9ae739eba`; with no change it ran the secret scan only.
Execution: One builder. One slice: the debt form, then the printed sentence. A second reader checks this plan against the sources first. The coordinator runs the review.

## Risks + recovery

- A lock change with entries that come or go still needs a plan and its review; only the debt duty is removed.
- A pull request of this form with a wrong lock is caught by the plan's review and by the checks, not by this rule.
- The added sentence prints only where the new form takes the whole change and a lock file sits beside a manifest that the content rule reads.
- Limit: a verdict on a commit prints no added sentence, because the new form reads the working tree. A verdict on the working tree carries it, at `ship` too.
- Limit: a new plan of another feature, added beside an update, also keeps the exemption for that commit.
- Limit: the version check reads no requirements text file and no Deno manifest, so such an update with its plan still owes the debt share.
- A refused change that holds only paths of the new form now costs one content read, and one plan read where it holds a plan.
- A manifest edit that changes only white space counts as changed, by the words of end 2. The form allows no source file, so no code can land through it.
- A plan that an earlier merged pull request started is not a plan of this change, so that update owes the debt cut.
- A plan beside a manifest that changes more than versions now costs one content read in the debt check.
- `go.mod`, `deno.json`, `composer.json`, `Gemfile`, `Podfile` and `Package.swift` updates get no new exemption, because the content rule does not read them.
- `requirements.md` says that a dependency bump is not counted. That stays true, so no rule text changes.
- Revert the fix commits to restore the base.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `ed1754e37`, the reviewed head and the last commit before this plan edit: `check --static` passed 5 gates, `check --quick` 7 and `check --shard rest` 22, each with exit 0; the rest shard owes the regression proof to the tests gate. 126 test files that read the changed modules: 5,712 passed and 1 failed. That one, `tests/test_proof_owner.py::test_pytest_subdirectory`, found no `pytest` program on the PATH of the run. It fails the same way on `develop` and passed alone with the project environment on the PATH. The changed tests with `CI=true`: 163 passed, among them every test that an acceptance row names. The commit order check printed `order: None`.
Red first: the first debt test failed before its fix. The two `ship` rows failed before their fix, and the table of 41 changes, which passes on `develop`, had 17 failures there. The repair of round 1 had 12 failing tests first. The coordinator's red replay on `fc886c645` gave 1 RED and 0 bad.
Changed expected values: none in a test of `develop`.
Words: a Reader and one Claude and one Codex judge case read the printed sentence, and both cases passed. The printed text did not change after that.
Review: round 1 on `fc886c645` was clean with 0 `must fix` and 1 `worth fixing`, which is repaired. The closed check on `ed1754e37` was clean with 0 `must fix`. The reviewer was of another model family than the builder.
Comparison on installed projects: run by the coordinator on the patch of `fc886c645` over real project history. 36 changes went from False to True, 0 from True to False, with 0 errors, 0 differences without `planned` and three controls right. The source text of the compared functions and of the four moved names is equal on `fc886c645` and `ed1754e37`.
Hook work, measured on the final head: on `ed1754e37` against its merge-base `946085a6a`, after the closed check (`hook-timing-b42.log`). For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Imports, process starts and Git starts are equal on both sides: stop 341, 42 and 37; pre-push 2,008, 80 and 63; session 146, 5 and 4; guard 25, 0 and 0.
E2E: N/A — no user journey changes; the tests run the plan check and the debt check on a real git project.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no model calls.
Retro: escaped bug on the base → `tests/test_planned_update.py::test_an_update_with_its_plan_owes_no_tenth`. The first route modelled the lock and did not close; this one reads no lock. A second look before the report found that a lock name under the skill folder passed unjudged and that the printed step showed where it could not pass; both now have rows. A wider function had a third caller, `ship`, that no test asked, and the caller search skipped its file; `tests/test_planned_update.py::test_every_caller_outside_the_debt_rule_answers_as_develop` now asks it. Round 1 found the sentence printed where its step fails; `tests/test_planned_update.py::test_the_step_is_printed_only_where_the_debt_rule_takes_the_change` now walks each case.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the pull request and runs the ship stages.
