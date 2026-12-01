# Let a step that shows no screen go ahead of its parent's design proof, and say that independent steps run side by side

Status: Complete

## Outcome + scope

A step plan that shows no screen can be Ready and Complete while its parent plan is still a Draft that waits only on the design proof of its screens. The check proves "no screen" from the changed files, not from the plan's word. The skill texts say that such steps start at once and that steps which do not depend on each other run side by side. The notice of a plan that waits only on its design proof says that other steps need not wait. Non-goals: any change to what a screen needs before it ships (reference, look review, captures at each width, all as before); a parent that waits on an open question; a project without `shipping.ui_paths`; how often the Stop hook repeats its notice while no step is open.

## Sources + coverage

Sources: the maintainer's decision in session, read in full: "yes change that, if there is no screen, why hold back", in answer to the proposal that work with no screen starts at once, that independent steps run in parallel, and that every screen still needs its design proof before it ships. One report from an installed project is the case: its backend step waited about two and a half hours behind a design review of the screens, and its screen steps were built one after another.
Reviewer: N/A — one rule with a stated proof and a stated set of cases that must still be refused.
Deliverables: None

- Work with no screen starts at once: In scope — A step with no screen passes while its parent waits only on the design proof
- Nothing gets looser for screens: In scope — A step that changes a screen file waits for its parent's design proof
- No guess where the project names no screen files: In scope — A project that names no screen files keeps every step behind the design proof
- Only the design proof is set aside, nothing else: In scope — A parent held back by more than its design proof holds every step
- A screen step keeps the old rule: In scope — A screen step still needs a Ready parent
- The agent is told so at the moment it waits: In scope — A plan that waits only on its design proof says that other steps can start
- Independent steps run side by side: In scope — The skill texts say that no-screen steps do not wait and that independent steps run side by side, within the skill size limit
- A change cannot take a screen file out of the list that judges it: In scope — A change to the list of screen files cannot hide a screen file, read at the same base as the changed files, and a base list that cannot be read holds the step
- The parent is judged by the whole Ready check: In scope — A parent whose delivery target does not fit the project holds every step
- The build of an allowed step is seen as a build: In scope — A Ready step under a parent that waits on design is a build in progress
- The Stop hook lets the step go on: In scope — A parent that waits only on its design proof holds no turn once one of its steps is open
- The old rule holds everywhere else: In scope — A step whose parent is a Draft for any other reason still fails

## Repository context

Owners:
- `.hooks/plan_parent.py` owns the rules between a step plan and its parent. `parent_problem` now takes the changed files and the base they were compared with; `no_screen_step`, `waits_on_design_only` and `screen_patterns` (new) decide the one case in which a Draft parent is allowed; `rides_on_steps` (new) names the Draft parent whose open steps carry the work, and `carried_by_steps` (new) puts its steps that are in the middle of their build in its place; `design_notice` (new) writes the notice of a Draft plan and says whether it holds the turn.
- `.hooks/plans.py` (`plan_stage`, `planning_feedback`, `build_in_progress`) calls them. It holds no rule of its own here and is at the file length limit.
- `.hooks/ui_proof.py` (`matches`) and `.hooks/capture_fresh.py` (`ui_patterns`) already own "which files are screen files": the `shipping.ui_paths` patterns of `hard-eng.gates.json`. The new rule reuses both.
- `.agents/skills/he/references/plan-checks.md` owns the rule text of step plans. `workflow.md`, `he-build/SKILL.md` and `he-plan/references/ux.md` each get one pointer.

Same cause: `status_problem` asked that a parent is Ready or Complete before any step may be Ready. A parent cannot be Ready while its `ux_reference` is not Passed. So one pending design proof held every step of the effort, also the ones that show no screen. The texts said the same: one combined approval of plan and design, and production code that waits for readiness. Searched `.hooks` for every reader of a parent's status: `status_problem`, `may_ride_along` and `close_problem`, all in `plan_parent.py`. `may_ride_along` already lets a Draft ride along with finished work, so a Draft parent beside a Complete step passes the Complete stage.
Single source: the rule lives in `plan_parent.no_screen_step` and its text in plan-checks.md; the other texts point there. "Screen file" is not defined again: it is `ui_proof.matches` on the `ui_paths` patterns, the same test that `ship` and the local proof apply first to every changed file.

How the check decides:
- The parent is a Draft, and judged as a Ready plan its every fault is a `ux_reference` fault, with at least one. That is the full Ready check: open `Blockers`, a missing baseline, an acceptance line without its test, a delivery target that does not fit the project, and every other fault of a Ready plan hold the step.
- The step's own `ux_reference` is `N/A — <reason>`.
- `shipping.ui_paths` is set. Without it the check cannot see what a screen file is, and it refuses with a message that says so.
- When the change edits `hard-eng.gates.json`, the patterns of the base count as well, so a change cannot delete a screen and drop its pattern together. The base is the one that the changed files were compared with: the branch point at push and in CI, the last commit in the Stop check. A base that holds no such file adds nothing, since no screen file can have left a list that was not there. A base file that cannot be read refuses the step.
- No changed file is under `ui_paths`, and none is a `tailwind.config.*`. The test reads the path alone, so it is wider than the test for a visible change, which also reads the patch. One such file refuses the step and names the file.
- The changed files are those of the whole branch at push and in CI, and those of the session in the Stop check.
- The Stop hook holds a turn for a Draft plan that is not ready for its handoff. A plan that waits only on its design proof no longer holds the turn once one of its steps is Ready or Complete; the notice stays, and the step's own plan is checked as before. When the Stop check asks whether a build is in progress, the steps of such a parent that are in the middle of their build stand in for it. So a Ready step counts as the build it is, also in a session that edits the parent and the code but not the step plan, and a Draft step beside it that the session does not edit changes nothing. A parent with no step in the middle of its build stands for no build.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer approved this change in session and asked that no rule for a screen gets looser.

## Acceptance + steps

- [x] A step with no screen passes while its parent waits only on the design proof → `tests/test_plan_parent.py::test_a_step_with_no_screen_passes_while_its_parent_waits_only_on_the_design_proof`
- [x] A step that changes a screen file waits for its parent's design proof → `tests/test_plan_parent.py::test_a_step_that_changes_a_screen_file_waits_for_its_parents_design_proof`
- [x] A project that names no screen files keeps every step behind the design proof → `tests/test_plan_parent.py::test_a_project_that_names_no_screen_files_keeps_every_step_behind_the_design_proof`
- [x] A parent held back by more than its design proof holds every step → `tests/test_plan_parent.py::test_a_parent_held_back_by_more_than_its_design_proof_holds_every_step`
- [x] A screen step still needs a Ready parent → `tests/test_plan_parent.py::test_a_screen_step_still_needs_a_ready_parent`
- [x] A plan that waits only on its design proof says that other steps can start → `tests/test_plan_parent.py::test_a_plan_that_waits_only_on_its_design_proof_says_that_other_steps_can_start`
- [x] The skill texts say that no-screen steps do not wait and that independent steps run side by side, within the skill size limit → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`, `tests/test_skill_links.py::test_distributed_skill_links_resolve`
- [x] A change to the list of screen files cannot hide a screen file, read at the same base as the changed files, and a base list that cannot be read holds the step → `tests/test_plan_parent.py::test_a_change_to_the_list_of_screen_files_cannot_hide_a_screen_file`, `tests/test_plan_parent.py::test_a_screen_file_that_the_session_base_names_cannot_be_hidden_either`, `tests/test_plan_parent.py::test_a_list_of_screen_files_that_cannot_be_read_at_the_base_holds_the_step`
- [x] A parent whose delivery target does not fit the project holds every step → `tests/test_plan_parent.py::test_a_parent_whose_delivery_target_does_not_fit_the_project_holds_every_step`
- [x] A Ready step under a parent that waits on design is a build in progress → `tests/test_plan_parent.py::test_a_ready_step_under_a_parent_that_waits_on_design_is_a_build_in_progress`, `tests/test_plan_parent.py::test_a_draft_step_beside_the_build_hides_it_only_when_the_session_edits_it`
- [x] A parent that waits only on its design proof holds no turn once one of its steps is open → `tests/test_plan_parent.py::test_a_parent_that_waits_only_on_its_design_proof_holds_no_turn_once_a_step_is_open`
- [x] A step whose parent is a Draft for any other reason still fails → `tests/test_plan_parent.py::test_a_step_whose_parent_is_a_draft_fails`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`e567bb65a`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session in its own worktree, test first: the seven new cases, then `plan_parent.py`, then the notice, then the texts.

## Risks + recovery

- A screen file that sits outside `ui_paths` is not seen as one. That boundary is the one that `ship` and the local proof already use, and the whole-project check already refuses a component or style file that is under no `ui_paths` pattern. This change adds no new way around it, and it adds `tailwind.config.*` on top.
- The step's claim of no screen is still checked against the real change at push, in the PR text check and at `ship`, by the test for a visible change that was there before.
- A parent that waits on an open question, with `Blockers` other than None, still holds every step, also when the question is only about the design. The check cannot read what a question is about, so it holds back.
- With several open steps, one PR can hold a no-screen step and a screen step. An older rule then lets one plan with a real reference stand for a visible file that no plan names. That rule is unchanged here; under a Draft parent the new check refuses any screen file before that rule is reached.
- The Stop check sees the files of the session only. A screen file from an earlier session is caught at push and in CI, which see the whole branch.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: on the code before the change, the new success case failed with `Parent features/effort/PLAN.md is Draft; it must be Ready or Complete`, and the guard cases failed on their message, 7 of 7. After the change in `plan_parent.py`: 27 of 27 in `tests/test_plan_parent.py`. The notice test failed first (1 of 1), then passed. The older test for a Draft parent with no design fault passes unchanged, so the old rule still holds outside the one new case. Review round 1 gave three findings, all taken, each with a test that failed first (4 of 4): the Stop hook still held every turn for the Draft parent, so the step that the check allows could not be built in the same session; a change that deletes a screen and drops its pattern from `ui_paths` passed, because only the new patterns were read; and my reading of the parent used a part of the Ready check, so a parent with a pending design proof and an acceptance line without its test still let a step through. After the fixes: 31 of 31 in `tests/test_plan_parent.py`. Review round 2 gave three findings, all taken, each with a test that failed first (3 of 3): the earlier list of screen files was read at the branch point while the Stop check compares with the last commit, so a screen and its pattern that both came after the branch point could be deleted together unseen; the parent was judged without the delivery target check, so a parent that names a target the project cannot use still let a step through; and the Stop check did not see a Ready step under such a parent as a build in progress, because the Draft parent beside it made the session look like planning. One more case came from my own reading of the fix: a base list that is not valid JSON was passed over, and now refuses the step (1 of 1 red first). After the fixes: 34 of 34 in `tests/test_plan_parent.py`. Review round 3 gave one finding, taken: my round 2 fix left the Draft parent out of the build question, so a session that edited the parent and the code but not the step plan had no plan left to judge and was told to finish; the steps of the parent now stand in for it. The build test got that session as a second case and failed first (1 of 1), then 34 of 34 passed. Review round 4 gave one finding, taken: every step stood in for the parent, so a Draft step that the session did not edit made the build look like planning; now only the steps in the middle of their build stand in. A test with such a step failed first (1 of 1), then 36 of 36 passed.
E2E: N/A — no interactive journey; the tests run the real plan check on real Git repositories.
Real service: N/A — the change calls no outside service.
Retro: The step plan rule was written for order: a parent is planned and approved, then its steps run. It took the parent's status as one fact, and the status mixes two things: whether the effort is agreed, and whether its screens are designed. A check that reads a status should ask what the status stands for. The texts made the same mix with "one combined approval". For a later rule that makes work wait: name what exactly must be true for the work that waits, and test a case of work that has no part in it.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
