# Backlog batch 1: six small faults

Status: Draft

## Outcome + scope

Six open issues each get a test that fails on develop and a fix at the owner of the fault: #1491 faults 1 and 2, #1422, #1472, #1466, #1427 and #1450. Non-goals: #1491 faults 3 and 4 (a line for a red verdict in `check`, the offline download of the Dart reader); a reader that tells a crashed gate from findings by its text; any new check, option or dependency.
Journeys: N/A — no person uses a screen or a message here; each fix changes a check, a printed line or a test.

## Sources + coverage

Sources: the coordinator's builder brief of 20 Dec 2026 for this batch, read in full; issue #1491 (body), read in full; issue #1422 (body), read in full; issue #1472 (body), read in full; issue #1466 (body), read in full; issue #1427 (body and its acceptance list), read in full; issue #1450 (body), read in full.
Reviewer: Pending — the brief lets this builder start no reader; the coordinator starts the second reader on this plan's first commit.
Deliverables: None

- #1491 fault 1, a failing assertion prints no mapping built from the process environment: In scope — no assertion in `tests/` prints a mapping built from the process environment
- #1491 fault 2, the tests read their own value of `UV_PROJECT_ENVIRONMENT`: In scope — pass with the caller's `UV_PROJECT_ENVIRONMENT` set and unset
- #1491 faults 3 and 4: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1422, a script gate with a moved pin is changed: In scope — is changed when a tool that the script runs moved its pin
- #1422, a script gate whose tool pin did not move, and a missing script: In scope — leave the gate unchanged and raise nothing
- #1422, a script that runs two tools: In scope — also when the script runs two tools and one of them moved
- #1472, a line that only names the skip text is not held: In scope — only in a code span or in double quotes is not held at Stop
- #1472, a real skip with no words from the person is still held: In scope — a line that records a real skip with no words from the person is still held
- #1466, every rule group in one run: In scope — names the problems of every rule group beside the question it waits for
- #1466, no rule becomes weaker: In scope — show every problem that they showed before
- #1427 acceptance 1, the reason names a project change: In scope — prints a reason that names a project change, never an installed file that the proof cleared
- #1427 acceptance 2, an unproven installed rule file: In scope — an update with an unproven installed rule file still names that file
- #1427 acceptance 3, the scope is equal: In scope — the checked packages are the same in both cases
- #1450, each unrecorded finding with file, line and rule: In scope — prints each new finding that it did not record
- #1450, a crashed gate as a gate error, not findings: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, no hook gets slower and no check becomes weaker: In scope — keeps the same file reads and process starts on the hook path

## Repository context

Owners: `tests/test_regression_red_round8.py`, `tests/test_regression_red_cases.py` and the other test files that assert on a run environment (#1491); `.hooks/update_gates.py` (`changed`, `changed_gate_keys`) (#1422); `.hooks/turn_rules.py` (`plan_problems`) (#1472); `.hooks/plans.py` (`_draft_errors`) (#1466); `.hooks/gate_config.py` (`changed_packages`) (#1427); `.hooks/debt.py` (`record`, `written`) (#1450).
Same cause: #1491 → every assert in `tests/` that has a mapping from the process environment as an operand: a scratch scan of all asserts lists each one, and each is repaired here. #1422 → the Biome path already follows a package script (`biome_command`); `changed` now follows one too, through the same `package_script_invocation` call. #1472 → `skip_problem` already drops quoted text before its test; `plan_problems` now does the same, except on a `Sources:` line, where the plan check counts the skip text anywhere. #1466 → the Ready path (`active_plan_errors`) and the Ready refusal of a Draft (`ready_gaps`) already list every group; only the Stop notice of a Clarification draft stopped at its question. #1427 → the only reason that `changed_packages` returns for an update is this one. #1450 → `judge` already prints new lines in their real form (`print_new`); `adopt` printed only a count.
Single source: the skip text → `turn_rules.PATTERNS["user_skip"]` and the quoted-text pattern `turn_rules.QUOTED`, reused, not copied; the script-to-tool reading → `project_setup.package_script_invocation`, shared with `update_gates.biome_command`; the real spelling of a finding → `debt.real_forms` and `debt.print_new`, shared with `judge`.

## Decisions + authorization

Blockers: The second reader of the sources and this plan has not run: the brief lets this builder start no reader. The coordinator starts it on this plan's first commit; once its result is on the Reviewer line, the plan returns to Ready.
Handoff: Clarification
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [ ] Regression: the two tests that build a run environment pass with the caller's `UV_PROJECT_ENVIRONMENT` set and unset → `tests/test_regression_red_round8.py::test_r8_python_shell_set_a_pwd_cd_addopts_ds_uv_project_and_env_u` and `tests/test_regression_red_cases.py::test_python_shell_bare_cov_uv_frozen_poetry_workspace_and_bun_cwd`; fixed files `tests/test_regression_red_round8.py` and `tests/test_regression_red_cases.py`
- [ ] Logic: no assertion in `tests/` prints a mapping built from the process environment; each asserts on the one value → N/A — no test of test files exists and the brief rules out a new check; a scratch scan of every assert, kept outside the repository, lists none after the fix
- [ ] Regression: a gate that runs a package script is changed when a tool that the script runs moved its pin, also when the script runs two tools and one of them moved; a script whose tools did not move, and a script that does not exist, leave the gate unchanged and raise nothing → `tests/test_debt_update.py::test_a_package_script_gate_is_changed_only_when_a_tool_it_runs_moved`; fixed file `.hooks/update_gates.py`
- [ ] Regression: a plan line that names the text that records a skip by the person only in a code span or in double quotes is not held at Stop; a line that records a real skip with no words from the person is still held, also a `Sources:` entry that puts that text in a code span → `tests/test_turn_text.py::test_a_plan_line_that_only_names_the_skip_text_is_not_held`; fixed file `.hooks/turn_rules.py`
- [ ] Regression: the Stop notice of a Clarification draft names the problems of every rule group beside the question it waits for and still holds no turn; Approval drafts and Ready plans show every problem that they showed before → `tests/test_plan_coverage.py::test_a_clarification_draft_names_its_coverage_problems_beside_its_question`; fixed file `.hooks/plans.py`
- [ ] Regression: a proven update beside project changes that reach every package prints a reason that names a project change, never an installed file that the proof cleared; an update with an unproven installed rule file still names that file; the checked packages are the same in both cases → `tests/test_updates.py::test_the_reason_for_every_package_names_the_changes_that_widen_it`; fixed file `.hooks/gate_config.py`
- [ ] Regression: `adopt` prints each new finding that it did not record, as the tool printed it (file, line and rule), before its count line → `tests/test_debt.py::test_adopt_prints_each_new_finding_that_it_did_not_record`; fixed file `.hooks/debt.py`
- [ ] Logic: a fix on a hook path keeps the same file reads and process starts on the hook path → N/A — the coordinator times the hook paths with `hook_work.py`; the report names each fix that touches one

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on the clean branch at develop `8458e1c52` passed with exit 0 (no package reads the change; the secret scan found no leak). With `UV_PROJECT_ENVIRONMENT` set, the two #1491 tests fail on develop (2 failed, 16 passed).
Execution: One builder, issues in the order above. For each issue a test commit that fails on the unchanged code, then a fix commit; #1491 changes only tests, so its red proof is the run with the variable set. Focused tests after each fix; static and quick once at the end; the commit order check. The coordinator runs the second reader, `hook_work.py`, the rest shard, `challenge`, the Complete check, push and delivery.

## Risks + recovery

A plan line that puts the skip text in a code span outside a `Sources:` line is no longer held; the plan check reads that text only on a `Sources:` line and at the start of an `E2E:` or `Real service:` value, so no recorded skip escapes. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — focused tests per fix, then static and quick on the head.
E2E: N/A — no user journey; each fix is proved by its unit test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — at task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
