# Browser namespaces, failed-gate messages, hook text rules and skill size limits

Status: Ready
Journeys: N/A — no product user journey; these are Hard Eng's own browser command, gate messages and check rules.

## Outcome + scope

Four fixes and three checks of issues that are already fixed. (1) Closing the last browser session of a checkout removes that checkout's agent-browser namespace folder, which the tool reports itself; the test helpers close their shared namespace the same way (#974). (2) A failed scan whose report cannot be read names the read error; a failing changed-line text rule under `check --commit-secrets` says that it is not the secret scan; the Stop summary lists the first lines of each failing gate after the first gate's output; a stale dependency's failure text names the hold (#1016). (3) This repository's `check --static` and local full check run the two tests that read every shipped hook file as text (#1081). (4) A changed skill file over the size that Codex reads fails in every check that runs the changed-line rules, `check --quick` among them, and a passing check prints the room left for each changed skill file (#1040). Non-goals: a second test run in another time zone (#1051); running local tests on the CI Python version (#1079); a version range in a hold; a start of agent-browser's native program without its launcher (#1130); bounded output for every command (#1040 comment); removal of the namespace folders that older runs left.

## Sources + coverage

Sources: the coordinator's brief, which names hard-eng issues #1051, #1079, #1081, #1040, #1091, #974, #1130 and #1016, each with its comments, read in full
Reviewer: N/A — not run: the coordinator's brief forbids subagents, so no second reader read the issues and this plan; the coordinator's own review owns that read.
Deliverables: None

- #974, a test run leaves the namespace count unchanged and closing the last session of a checkout removes its namespace folder while a live session elsewhere keeps working: In scope — Closing the last session of a checkout removes its namespace folder, and a session of another checkout keeps working
- #1016, gate messages hide the real failure (read error, push text step, first gate only, holds): In scope — A failed scan whose report cannot be read names the read error
- #1081, tests that scan every hook file run only in CI: In scope — This repository's `check --static` and local full check run the tests that read every shipped hook file as text
- #1040, size limits on references show only in tests or CI: In scope — A changed skill file over the size that Codex reads fails the changed-line rules
- #1091, the tidy and update steps leave their temp folders behind: In scope — already fixed on develop: a tidy that fails or is killed leaves at most one scratch folder
- #1130, browser capture fails with a utf-8 decode error and a one-line message: In scope — already fixed on develop: binary agent-browser output gives an agent-browser message
- #1130 comment, start the native program directly: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003); it copies the launcher's lookup of the native program, so it needs a comparison with the real launcher on each platform, which is a separate task
- #1051, a second test run in a far time zone: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003); every tests gate already runs in UTC+14 (`gitleaks_scan.ROLE_ENVIRONMENT`, since e65472e47); a compare run of changed test files is a new gate for three test runners that adds CI time, far bigger than a fix
- #1079, local tests on the CI Python version: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003); a product decision: `uv run --no-sync` ignores a pinned Python and keeps the project's `.venv` (scratch test), so a pin must rebuild the project's `.venv` at each check or keep a second one per project
- #1016 suggestion 4, a hold on a version range: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003); it changes the hold schema and its documentation; the failure text now names the hold
- #1040 comment, bounded output for every command: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003); a change to every command's output, far bigger than this fix

## Repository context

Owners: `.hooks/browser.py` (`run_tool`, `dispatch`) and `.hooks/browser_engine.py` (the pinned shell, its sandbox profile, and now the namespace removal); `tests/ui_capture.py` (`close_shared`); `.hooks/scan_findings.py` (`tool_error`) and `.hooks/reports.py` (the failed-scan branch); `.hooks/push_text.py` (`push_text_checks`); `.hooks/agent_hooks.py` (`failure_summary`, moved to a new `.hooks/failed_gates.py` that only a failing Stop loads); `.hooks/freshness.py` (`failure_text`); `hard-eng.gates.json` (this repository's gates); `.hooks/rule_files.py` (`instruction_check`, the owner of what Codex reads).
Same cause: #974: every Hard Eng close of a session goes through `browser.run_tool` or `browser.dispatch`; the tests' shared session closes in `tests/ui_capture.close_shared`; all three get the removal. The `hard-eng-seal-*` folders of the #974 comment are swept after 24 hours by `stale_updates.sweep_temporary` (`tests/test_storage_hygiene.py::test_sweep_temporary_removes_stale_seal_folders`). #1016: every JSON finding reader returns no line on a read error, so the fix sits in the one place that prints a reason for a failed scan with no finding line. #1081: the other test that reads every hook file, the 1000-line count in `tests/test_gitlab_ci.py`, repeats HE-FILE-LENGTH, which every check runs at config load. #1040: `official_skills.py` and `tests/test_skill_links.py` each hold the reference limit.
Single source: the Codex skill limits (8000 bytes for SKILL.md, 36000 for a reference) live in `rule_files.py`; `official_skills.py` and `tests/test_skill_links.py` import them. The 1000-line hook count in `tests/test_gitlab_ci.py` goes; HE-FILE-LENGTH in `gate_config.validate_file_sizes` stays the one owner. The agent-browser socket folder comes from the tool's own `session info --json`, so no copy of its layout is added.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief: "Design choices inside these issues are yours."; standing words "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003)

## Acceptance + steps

- [ ] Closing the last session of a checkout removes its namespace folder, and a session of another checkout keeps working → `tests/test_browser_engine.py::test_closing_the_last_session_of_a_checkout_removes_its_namespace_and_keeps_another_checkout_working`: fails before the fix (the folder stays), passes after it.
- [ ] A namespace with an open session, or a socket folder that is not the namespace's own, is kept → `tests/test_browser_engine.py::test_a_namespace_is_kept_while_a_session_is_open_or_the_tool_names_another_folder`.
- [ ] A failed scan whose report cannot be read names the read error → `tests/test_scan_findings.py::test_a_failed_scan_whose_report_cannot_be_read_names_the_read_error`: fails before the fix (no reason line), passes after it.
- [ ] A failing changed-line text rule under `check --commit-secrets` names its step, not the secret scan → `tests/test_push_text_checks.py::test_a_failing_text_rule_names_its_step_and_not_the_secret_scan`.
- [ ] The Stop summary lists the first lines of each failing gate after the first gate's output → `tests/test_failed_gates.py::test_the_stop_summary_lists_the_first_lines_of_every_failing_gate`.
- [ ] A stale dependency's failure text names the hold beside the separate PR → `tests/test_freshness_steps.py::test_a_stale_dependency_names_the_hold_beside_the_separate_pr`.
- [ ] This repository's `check --static` and local full check run the tests that read every shipped hook file as text → `tests/test_updates.py::test_the_hook_text_tests_run_in_the_local_static_check`; evidence: `check --static` fails on the issue's f-string line in a scratch clone.
- [ ] A changed skill file over the size that Codex reads fails the changed-line rules → `tests/test_rule_files.py::test_a_changed_skill_file_over_the_codex_size_fails_and_one_under_it_prints_its_room`: fails before the fix, passes after it.
- [ ] already fixed on develop: a tidy that fails or is killed leaves at most one scratch folder → `tests/test_tidy_safety.py::test_a_killed_tidy_leaves_one_scratch_folder_that_the_next_tidy_removes` and `tests/test_storage_hygiene.py::test_update_sweeps_keep_an_old_push_copy_whose_owner_lock_is_held` pass on develop.
- [ ] already fixed on develop: binary agent-browser output gives an agent-browser message → `tests/test_browser.py::test_binary_tool_output_names_the_tool` passes on develop.
- [ ] Hook work stays equal → N/A — a measurement, not a test: `hook_work.py --base origin/develop` on one installed project.

## Baseline + execution

Result: Passed
Evidence: 2026-12-12, origin/develop b73cf2daa plus this plan: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` exit 0, 19 gates passed and none failed; the tests, security and performance gates are left to CI. The three proof tests of the already-fixed rows and the seal sweep test pass on develop under Python 3.12 (4 passed).
Execution: This builder, one branch; each issue gets a failing test commit, then its fix commit; moves of code to an owner come first, one commit each. Each code-defect review runs through `challenge`.

## Risks + recovery

The namespace removal could remove a folder that a new session in the same checkout opens between the listing and the removal; the window is two tool calls in one checkout, and the session then fails to start and is opened again. Undo: revert the commits.

## ux_reference

N/A — no visible UI; command output and check rules.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the browser close runs the real agent-browser in its test.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending
Delivery target: PR
Delivery: Pending — required remote proof.
