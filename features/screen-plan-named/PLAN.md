# Name the plan that a screen change is judged by

Status: Complete

## Outcome + scope

When a branch changes what users see and a plan marks its `ux_reference` as not applicable, the refusal now names the plan that was judged and says why that plan answers for the files. Before, it named no plan. On a branch with more than one changed plan, an agent could not tell which plan was meant, or that a plan answers for a screen file because its text names that file. It had to read the source of the check to find out. Non-goals: which plan is judged, which files count as visible, and every other check of screen evidence. No rule is looser.

## Sources + coverage

Sources: a report from an installed project, read in full: on a branch that held the changes of two steps, the refusal named the files of one step while the plan of the other step was judged, and it named no plan. The code of `plans_reference_problem` and `reference_problem`, read in full.
Reviewer: N/A — one source
Deliverables: None

- The refusal names the judged plan and the reason: In scope — The refusal names the plan that it judges and says why
- The file of the check stays under the length limit: In scope — The plan ownership code lives in its own module

## Repository context

Owners:
- `.hooks/ui_proof.py` (`reference_problem`) writes the refusal for one plan text.
- `.hooks/ui_plan_owner.py` (new; `plan_owns_visible`, `plans_reference_problem`) decides which changed plan answers for the visible files. Both functions moved there from `ui_proof.py` with no change, in the first commit, because `ui_proof.py` had 994 of its 1,000 lines.
- `.hooks/local_ui_proof.py` (`_active_plan_texts`) and `.hooks/pr_text.py` (`_plan_reference_problems`) collect the changed plans, for the local check and for the PR text check.

Same cause: both callers passed the plan texts without their paths, so the refusal had no name to print. Searched for other refusals of screen evidence that judge one of several plans without a name: `reference_problem` is the only one that both callers reach through `plans_reference_problem`. The call in `ui_proof.py` that reads one plan for the shipping check has one plan by its command line, so it stays as it is.

Decision: the callers pass a map from plan path to plan text. The refusal gains the words ` in <plan>` and one of three reasons: the plan is the one plan that the change judges, so it answers for every changed file of the branch; the plan is judged on these files because its text names them; or no plan of the change names the files and each other plan fails on them too. The refusal for the PR note `UI appearance: unchanged` names the plan in the same way. The old words of the refusal stay in it, since other texts and tests look for them.
Single source: the three reasons are constants in `ui_plan_owner.py`, next to the code that picks the plan.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the faults that this report shows to be fixed.

## Acceptance + steps

- [x] The refusal names the plan that it judges and says why → `tests/test_ui_plan_ownership.py::test_the_refusal_names_the_plan_that_it_judges_and_says_why`
- [x] The plan ownership code lives in its own module → `tests/test_ui_plan_ownership.py::test_ci_judges_the_screen_files_by_the_plan_that_owns_them`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`40a867354`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- A branch that holds the changes of more than one step is still judged as one change, from its base. The refusal now says so in words: the one judged plan answers for every changed file of the branch. Hard Eng does not judge a step of such a branch on its own files.
- A tool that matched the whole old sentence would no longer match. The old words stay inside the new sentence, in the same order.

Recovery: revert the two commits on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the new test failed on the old code with the old sentence, which named no plan (log `planname-red.log` of the session). After the move alone, the ten test files that cover the screen evidence checks and the dead code check passed, 459 of 459. After the change, the nine test files of the screen evidence checks pass, 401 of 401, among them the 30 older cases that look for the old words of the refusal. The independent review of the first form gave one finding, taken: when no plan named the files, the refusal said that every other plan was marked not applicable, which is false when another plan fails only on the PR note. The reason now says what is always true there, and the test case for it failed first (log `planname-red2.log`).
E2E: N/A — no interactive journey; the tests call the real local check and the real PR text check.
Real service: N/A — no outside service; the check reads plan files and a list of changed files.
Retro: A refusal that judges one of several things must name the thing. The check knew the plan and the reason and printed neither.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
