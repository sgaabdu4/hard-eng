# Treat colon rows and legacy delivery targets as unedited in repointed old plans

Status: Complete

## Outcome + scope

An old `Status: Complete` plan whose only change is a repointed acceptance test stays outside the plans of the change in two more cases from issue #805: a checkbox row that names its test after a colon with no `→`, and a plan that fails only the shipping rule because its `Delivery target:` line predates today's values. Non-goals: masking a test reference inside the prose of a row (superseded by #987, `features/repoint-backtick/PLAN.md`, which masks every name that the missing-test check reads), exempting a plan whose words changed, and changing the Parent rules.

## Sources + coverage

Sources: N/A — GitHub issue #805 is the only source; checked directly against `.hooks/plan_tests.py`, `.hooks/change_size.py`, `.hooks/plans.py` and `.hooks/ship_scope.py`.
Deliverables: None

## Repository context

Owners:
- `.hooks/plan_tests.py` (`normalize_acceptance_line`, new `_normalize_colon_row`) owns which test references on a checkbox row are proof targets.
- `.hooks/change_size.py` (`fails_todays_rules`, `reformatted_plans`) owns which old plans fail today's rules and are skipped when unedited.

Same cause: Earlier fixes `c5c07f7a8` and `6766e675c` (issue #796) covered rows with `→` and plans that fail `validate_plan`. They missed rows that use a colon and the shipping rule that `plan_stage` runs after `validate_plan`. Searched every rule that `plan_stage` runs: `validate_plan` and the shipping rule are now both in `fails_todays_rules`; the missing-test rule is already handled by `verified_test_ref_repair`; the Parent rule stays out, because it depends on other plans that the same change can break. Searched every caller of `normalize_acceptance_line` and `plan_text_unchanged`: `pr_text.py`, `gitlab_ship.py`, `ship_scope.py`, `challenge.py` and `local_ui_proof.py` all read the one function in `.hooks/plan_tests.py`, so they get the colon rule with no change.
Single source: The proof-target rule lives only in `.hooks/plan_tests.py` (`normalize_acceptance_line`). The shipping rule lives only in `.hooks/plans.py` (`_validate_shipping`); `fails_todays_rules` calls it and holds no copy.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session to fix issue #805 and ship it.
- Review declined: .hooks/change_size.py:694 a legacy delivery target can hide a broken Parent link on a repointed old plan :: the same holds today for an old plan that fails `validate_plan`, so this is the existing behaviour of the skip and not new with the shipping rule; refusing the skip for a broken Parent would block format-only changes of old plans with old Parent lines, which is outside issue #805.
- Review declined: .hooks/change_size.py:836 a valid old plan that only repoints a test still satisfies the plan gate for a big change :: any changed valid Complete plan is an applicable plan in `judged_plans`, for every row form and before this change; this change does not touch that path.
- Review declined: .hooks/plan_tests.py:230 a reference that starts a new sentence right after the colon proof joins the masked run :: the colon rule reuses `_leading_proof_span`, the documented bound of arrow rows, where a period between references is a list separator; telling a second proof from a new requirement sentence needs natural-language meaning, as the declines of issue #796 record.
- Review declined: .hooks/plan_tests.py:231 changing `and` to `or` inside a colon proof list compares as unchanged :: a pure run of references is one marker on arrow rows too, so that one test can be repointed to two; the colon rule keeps the same form on purpose.

## Acceptance + steps

- [x] A checkbox row that names its test after a colon, with no `→`, counts as unchanged when only that test is repointed; since #987 (`features/repoint-backtick/PLAN.md`) a name in the prose before the colon or after the run repoints too, and a word edit stays strict → `tests/test_repointed_old_plans.py::test_a_colon_row_without_an_arrow_repoints_as_unchanged`.
- [x] An old Complete plan with a legacy `Delivery target:` line gives the untouched stage after a repoint, and still fails after a word edit → `tests/test_repointed_old_plans.py::test_repointing_an_old_plan_with_a_legacy_delivery_target_gives_the_untouched_result`.
- [x] A test reference inside the prose of a row with no `→` and no colon before it repoints since #987 (`features/repoint-backtick/PLAN.md`), which superseded this row's first rule that kept it strict; the words of the row stay strict → `tests/test_repointed_old_plans.py::test_every_test_name_on_a_row_repoints_and_its_words_stay_strict`.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`95fe70816`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session in one worktree: wrote the two failing tests first, then changed `normalize_acceptance_line` and `fails_todays_rules`, then ran the focused suites, the quick and static checks, the Complete check and `challenge`.

## Risks + recovery

The colon rule masked only the first run of references that a colon directly introduces; #987 (`features/repoint-backtick/PLAN.md`) superseded that, so every name that the missing-test check reads may repoint, a new name must exist, and a word edit still makes the plan a plan of the change. The shipping rule joins `fails_todays_rules` only; a plan is still skipped only when its words match the base and the branch point, or when it only repoints tests that exist. Recovery: revert the merge commit on `develop`.

## ux_reference

N/A — Python hook logic in `.hooks/` has no user interface.

## Verification

Result: Passed
Evidence: Red proof before the fix on `origin/develop` (`95fe70816`): `pytest tests/test_repointed_old_plans.py -k "colon_row or legacy_delivery"` failed 2 of 2, the colon row with `assert False is True` and the legacy plan with `Verification needs one Delivery target`. After the fix: `pytest tests/test_repointed_old_plans.py tests/test_old_plan_test_ref_repair.py tests/test_planning_handoffs.py` passed 118 of 118. Real case, read-only, on the blocked branch of one installed project: the installed hooks at `029aa5efb` judged 9 of 14 changed plans unedited and failed the plan stage; the fixed hooks judged 11 unedited and reached `Complete`.
E2E: N/A — CLI and hook logic with no interactive journey; the tests run `judged_stage` on real git repositories.
Real service: N/A — the change calls no outside service.
Retro: The issue's suggested fix (mask every reference on a row with no `→`) failed the strict-prose test of that time, which kept a reference inside prose strict; the fix was narrowed to references that a colon introduces. Round 1 of `challenge` showed that the colon rule also masked a later reference in the prose after the proof, and the rule was narrowed to the first run. #987 (`features/repoint-backtick/PLAN.md`) superseded both narrowings: every name that the missing-test check reads may repoint, as `tests/test_repointed_old_plans.py::test_every_test_name_on_a_row_repoints_and_its_words_stay_strict` and `tests/test_repointed_old_plans.py::test_a_colon_row_without_an_arrow_repoints_as_unchanged` hold, with the words of the row still strict. The quick check asked for a plan because `.hooks/change_size.py` always needs one; this plan is that answer.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
