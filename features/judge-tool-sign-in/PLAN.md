# Keep the isolated judge tool signed in

Status: Ready

## Outcome + scope

The isolated Claude agent and judge use the user's helper with its configured endpoint. Preflight checks the same settings. A sign-in or usage limit error blocks grading with its cause. Codex uses the reasoning model by default. Claude's model, fallback, Codex login, cases and rubrics stay unchanged.
Journeys: N/A — internal test runner only.

## Sources + coverage

Sources: [Issue 1532](https://github.com/sgaabdu4/hard-eng/issues/1532), read in full
- Claude helper: In scope — The isolated run carries the helper and its endpoint together
- Sign-in check: In scope — Preflight sees the run's sign-in and handles missing or malformed settings
- Calibration: In scope — A judge login or quota error blocks with its text and a wrong grade still fails calibration
- Judge model: In scope — The Codex default uses the reasoning role
- Fallback choices: Later — user, builder brief of 19 Dec 2026
The [settings reference](https://code.claude.com/docs/en/settings-reference#apikeyhelper) defines the helper. The [CLI reference](https://code.claude.com/docs/en/cli-reference) gives command line settings precedence over file values for one session.
Reviewer: N/A — one small issue supplies both reported failures. The CLI references only specify flag behavior.
Deliverables: None

## Repository context

Owners: `tests/agent_clients.py` builds the isolated settings and checks login. `tests/agent_checks.py` reads the judge reply before calibration or report grading.
Same cause: Searching the clients and hooks for setting sources and auth status found one Claude launch shared by agents and graders. Its history and the calibration tests cover sandboxing and wrong grades but miss lost sign-in and failed replies.
Single source: Share Claude settings flags between status and run. Raise `Ungraded` at the reply reader so calibration and final grading use the existing blocked outcome. Use the existing model reader for the Codex default.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the builder brief and rulings J1 to J3 of 19 Dec 2026 authorize local edits, commits, checks and a second live case. Review and delivery stay with the coordinator.
Decision: Keep project and local sources. Carry only the helper and its endpoint alongside the existing plugin exclusions and sandbox. Keep the fixed isolation description in results.
Decision: The [Claude settings reference](https://code.claude.com/docs/en/settings-reference#env) says an `env` entry replaces the same shell export for the local CLI. The highest settings source wins for each variable. Passing only `ANTHROPIC_BASE_URL` with the helper keeps the pair together. The old preflight check for a dropped address no longer applies.
Decision: `role_config` already supplies the reasoning model to the tool's quota check. The same reader keeps the default in sync with model settings without a second literal.

## Acceptance + steps

- [x] Regression: The isolated run carries the helper and its endpoint together and excludes all other user environment settings → `tests/test_agent_results.py::test_claude_isolates_user_settings_except_sign_in` (fails before the fix in `tests/agent_clients.py`).
- [x] Regression: Preflight sees the run's sign-in and handles missing or malformed settings → `tests/test_agent_results.py::test_claude_preflight_checks_isolated_sign_in` (fails before the fix in `tests/agent_clients.py`).
- [x] Regression: A judge login or quota error blocks with its text and a wrong grade still fails calibration → `tests/test_judge_cache.py::test_judge_blocker_survives_calibration` (fails before the fix in `tests/agent_checks.py`).
- [x] Regression: The Codex default uses the reasoning role → `tests/test_judge_cache.py::test_codex_judge_uses_the_reasoning_model` (fails before the fix in `tests/agent_clients.py`).
- [x] Logic: No helper or endpoint in saved diagnostics. The private settings file has mode `0600` and disappears after exit, timeout or process group termination → `tests/test_agent_results.py::test_claude_diagnostics_keep_the_helper_out_of_evidence` and `tests/test_agent_results.py::test_claude_private_settings_lifetime`.

## Baseline + execution

Result: Passed
Evidence: The [base CI run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513111) passed on develop 4c1d78ca1. On Linux with Python 3.12.16, isolated Claude status lost the login. Restoring only the helper made status report login but the live call failed.
Execution: One builder commits each failing test before the shared client fix and the judge fix. Then run the focused tests, live case, regression replay, order check, rest shard and quick check.

## Risks + recovery

Check that the helper stays out of evidence and results. A later service refusal can still block grading. Revert the client and judge changes to recover the previous behavior.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: The helper alone produced HTTP 401. With its endpoint in the private settings and absent from the shell, Claude returned the required sentence from `checks.md` in four tool steps. The case then blocked at Codex login. The proof log, results and evidence contained neither sensitive value. Tests verified file mode `0600` and removal after normal exit, timeout and group termination. Each regression failed on its pre-fix tree and passed on the changed code.
E2E: N/A — no application journey. Run the command-line case by hand.
Real service: Required — Claude: the manual `readme-look-carry` run with `--judge` completed the agent turn. The Codex judge could not sign in.
AI calls: N/A — no new model call. The existing case uses the same rubric and cache.
Retro: The first run lost the helper's endpoint → `tests/test_agent_results.py::test_claude_isolates_user_settings_except_sign_in`. Echoed diagnostics → `tests/test_agent_results.py::test_claude_diagnostics_keep_the_helper_out_of_evidence`.

Delivery target: Merge
Delivery: Pending — required remote proof.
