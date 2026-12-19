# Keep the isolated judge tool signed in

Status: Complete

## Outcome + scope

The isolated Claude agent and judge preserve the configured endpoint with or without a helper. Preflight checks the same settings. A sign-in or usage limit error blocks grading with its cause. Codex uses the reasoning model by default. Claude's model, fallback, Codex login, cases and rubrics stay unchanged.
Journeys: N/A — internal test runner only.

## Sources + coverage

Sources: [Issue 1532](https://github.com/sgaabdu4/hard-eng/issues/1532), read in full
- Claude helper: In scope — The isolated run carries the helper and its endpoint together
- Sign-in check: In scope — Preflight sees the run's sign-in and handles missing or malformed settings
- Calibration: In scope — A judge login or quota error blocks with its text and a wrong grade still fails calibration
- Judge model: In scope — The Codex default uses the reasoning role
- Fallback choices: Later — user, builder brief of 19 Dec 2026
The [settings reference](https://code.claude.com/docs/en/settings-reference#apikeyhelper) defines the helper. The [CLI reference](https://code.claude.com/docs/en/cli-reference) gives command line settings precedence over file values for one session.
Reviewer: A second reader of another model read the plan, tests and built change. It gave 4 required and 5 smaller points: the address in saved evidence, an address without a helper, cleanup when the run is stopped, incomplete judge turns, malformed settings and a broken model overlay among them. Each has a row here. The coordinator's real run then found that the tool could not start as a script; that has its own row.
Deliverables: None

## Repository context

Owners: `tests/agent_clients.py` builds the isolated settings and checks login. `tests/agent_checks.py` reads the judge reply before calibration or report grading.
Same cause: Searching the clients and hooks for setting sources and auth status found one Claude launch shared by agents and graders. Its history and the calibration tests cover sandboxing and wrong grades but miss lost sign-in and failed replies.
Single source: Share Claude settings flags between status and run. Raise `Ungraded` at the reply reader so calibration and final grading use the existing blocked outcome. Use the existing model reader for the Codex default.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the builder brief and rulings J1 to J3, L1 to L9 and N1 to N6 of 19 Dec 2026 authorize local edits, commits and checks. The builder's review rounds use only fake clients. The real run, review and delivery stay with the coordinator.
Decision: Keep project and local sources. Carry only the helper and its endpoint alongside the existing plugin exclusions and sandbox. Keep the fixed isolation description in results.
Decision: The [Claude settings reference](https://code.claude.com/docs/en/settings-reference#env) establishes that local CLI settings replace a matching shell export. The test checks the private settings file. Only the documentation establishes which value wins. Carry `ANTHROPIC_BASE_URL` even without a helper. A malformed environment or endpoint blocks sign-in.
Decision: Resolve the Codex default at use through `role_config`. A broken local overlay must not prevent loading tests or running Claude alone. If a local overlay prevents matching a Claude quota record, that record is skipped.

## Acceptance + steps

- [x] Regression: The isolated run carries the helper and its endpoint together, preserves an endpoint alone and excludes all other user environment settings → `tests/test_agent_results.py::test_claude_isolates_user_settings_except_sign_in` (fails before the fix in `tests/agent_clients.py`).
- [x] Regression: Preflight sees the run's sign-in and handles missing or malformed settings in an empty directory → `tests/test_agent_results.py::test_claude_preflight_checks_isolated_sign_in` (fails before the fix in `tests/agent_clients.py`).
- [x] Regression: A judge login or quota error blocks with its text and a wrong grade still fails calibration → `tests/test_judge_cache.py::test_judge_blocker_survives_calibration` (fails before the fix in `tests/agent_checks.py`).
- [x] Regression: The Codex default uses the reasoning role → `tests/test_judge_cache.py::test_codex_judge_uses_the_reasoning_model` (fails before the fix in `tests/agent_clients.py`).
- [x] Logic: No helper or endpoint in saved diagnostics. The private settings file has mode `0600` and disappears after exit, timeout or process group termination → `tests/test_agent_results.py::test_claude_diagnostics_keep_the_helper_out_of_evidence` and `tests/test_agent_results.py::test_claude_private_settings_lifetime`.

- [x] Logic: Invalid sign-in settings stop the run before any credentials are carried → `tests/test_agent_results.py::test_invalid_claude_routing_blocks_sign_in` and `tests/test_agent_results.py::test_claude_address_forms`.
- [x] Logic: Status and run reject unusable addresses before carrying a helper and preserve parsed event fields while hiding the active address → `tests/test_agent_results.py::test_claude_address_forms`.
- [x] Logic: SIGTERM during status or print and a status timeout end the call and remove its settings file → `tests/test_agent_results.py::test_stopping_agent_checks_removes_private_settings` and `tests/test_agent_results.py::test_claude_status_timeout_removes_private_settings`.
- [x] Logic: Timeouts preserve redacted partial output and count only complete events → `tests/test_agent_results.py::test_claude_timeout_keeps_redacted_evidence`.
- [x] Logic: A broken local model overlay allows Claude without a judge → `tests/test_agent_results.py::test_claude_without_judging_ignores_broken_model_overlay`.
- [x] Logic: The standalone runner uses the caller's reasoning model for both Codex roles and leaves other caller files outside fixture config → `tests/test_agent_results.py::test_standalone_codex_model_overlay`.
- [x] Logic: The selected Claude profile supplies the sign-in even when the default profile differs → `tests/test_agent_results.py::test_claude_settings_follow_selected_profile`.
- [x] Logic: Running the judge tool from the repository root without PYTHONPATH prints help and exits successfully → `tests/test_agent_results.py::test_agent_checks_help_without_pythonpath`.

## Baseline + execution

Result: Passed
Evidence: The [base CI run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513111) passed on develop 4c1d78ca1. On Linux with Python 3.12.16, isolated Claude status lost the login. Restoring only the helper made status report login but the live call failed.
Execution: One builder commits each failing test before the shared client fix and the judge fix. Then run the focused tests, live case, regression replay, order check, rest shard and quick check.

## Risks + recovery

Redaction covers the full and percent-encoded endpoint in any letter case. A host name with no scheme in an error text is not redacted. The evidence folder is local and ignored by Git.
Redaction covers raw and JSON-escaped values. An agent can transform a value in other ways that this filter cannot identify. SIGKILL of the parent can leave a randomly named settings file with mode `0600`. A service can still refuse a request after preflight. Revert the client and judge changes to recover the previous behavior.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
The standalone help command failed to import `challenge` before the entry point set up the hook path. With PYTHONPATH absent, the same subprocess printed help and exited successfully after the fix.
Evidence: Before the latest review fixes, the helper alone produced HTTP 401. With its endpoint in the private settings and absent from the shell, Claude returned the required sentence from `checks.md` in four tool steps. The case then blocked at Codex login. The proof log, results and evidence contained neither sensitive value. Tests verified file mode `0600` and removal after normal exit, timeout and group termination. Each regression failed on its pre-fix tree and passed on the changed code. All 32 review acceptance cases passed with fake clients. They cover SIGTERM cleanup, account routing, address redaction, malformed environment settings, incomplete judge turns, a broken model overlay and a timeout mid-event. The review rounds made no live model call. The Real service line records the coordinator's run at the head with the six review fixes.
The latest review identified six faults. All 61 acceptance cases passed using fake clients. The address table covers malformed, missing, local and shell settings. The standalone tool passed the caller's model to Codex as agent and judge. Another profile's settings stayed out. Both worker calls stopped on SIGTERM and the private file disappeared after a status timeout.
E2E: N/A — no application journey. Run the command-line case by hand.
Real service: Passed — Claude Code 2.1.353 and Codex CLI 0.178.0 on the owner's signed-in accounts, 19 Dec 2026, at f08e26575 through `real-service`: `tests/agent_checks.py --case readme-look-carry --judge` ran with `--client claude` and with `--client codex`. The machine signs Claude in through a helper and its address. The shell held no `ANTHROPIC_BASE_URL` and no Anthropic key variable, so the sign-in came only from the tool's private settings file. The Claude agent (claude-opus-5-5, 4 steps) was judged by Codex, and the Codex agent (gpt-6.3-astra, 2 steps) by Claude: both PASS, and each judge returned `capture: true, record: true` for the real report. The judges' three control replies came from the judge cache of the run at c67588e8d, where each was graded as designed. One earlier Codex run at this head signed in, answered correctly and was graded FAIL: the agent joined its read to a step that failed, and the grader does not count a read inside a chain that exits non-zero. That fault is on the base branch and is filed as #1534; this change does not touch it. A scan of the 38 evidence and log files of all runs at this head for the address in four forms and the helper text in two found none. No refusal was caused or met.
AI calls: N/A — no new model call. The existing case uses the same rubric and cache.
Retro: (1) The first brief said to carry only the helper, so the first real run sent the sign-in to the default address and got HTTP 401; the helper and its address are one unit → `tests/test_agent_results.py::test_claude_isolates_user_settings_except_sign_in`. (2) Echoed diagnostics could save the helper text → `tests/test_agent_results.py::test_claude_diagnostics_keep_the_helper_out_of_evidence`. (3) The review rounds ran only under pytest, whose setup hid that the script could not start alone; only the real run found it → `tests/test_agent_results.py::test_agent_checks_help_without_pythonpath`. (4) The first replay failed to import a new worker pool on the old tree. Resolving it at run time let all four regression tests run and fail by assertion.

Delivery target: Merge
Delivery: Pending — required remote proof.
