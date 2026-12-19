# Keep the isolated judge tool signed in

Status: Ready

## Outcome + scope

The isolated Claude agent and judge can use the user's sign-in helper. Preflight checks the same settings. A sign-in or usage limit error blocks grading with its cause. Models, fallback, Codex login, cases and rubrics stay unchanged.
Journeys: N/A — internal test runner only.

## Sources + coverage

Sources: [Issue 1532](https://github.com/sgaabdu4/hard-eng/issues/1532), read in full
- Claude helper: In scope — The isolated run takes only the helper and preserves settings without it
- Sign-in check: In scope — Preflight sees the run's sign-in and handles missing or malformed settings
- Calibration: In scope — A judge login or quota error blocks with its text and a wrong grade still fails calibration
- Model and fallback choices: Later — user, builder brief of 19 Dec 2026
The [settings reference](https://code.claude.com/docs/en/settings-reference#apikeyhelper) defines the helper. The [CLI reference](https://code.claude.com/docs/en/cli-reference) gives command line settings precedence over file values for one session.
Reviewer: N/A — one small issue supplies both reported failures. The CLI references only specify flag behavior.
Deliverables: None

## Repository context

Owners: `tests/agent_clients.py` builds the isolated settings and checks login. `tests/agent_checks.py` reads the judge reply before calibration or report grading.
Same cause: Searching the clients and hooks for setting sources and auth status found one Claude launch shared by agents and graders. Its history and the calibration tests cover sandboxing and wrong grades but miss lost sign-in and failed replies.
Single source: Share Claude settings flags between status and run. Raise `Ungraded` at the reply reader so calibration and final grading use the existing blocked outcome.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the builder brief of 19 Dec 2026 authorizes local edits, commits, checks and one live case. Review and delivery stay with the coordinator.
Decision: Keep project and local sources. Carry only the helper alongside the existing plugin exclusions and sandbox. Keep the fixed isolation description in results.
Decision: A helper may depend on a [custom service address](https://code.claude.com/docs/en/llm-gateway). Block preflight if isolation drops that address. Never copy the user's environment into the run.

## Acceptance + steps

- [ ] Regression: The isolated run takes only the helper and preserves settings without it → `tests/test_agent_results.py::test_claude_isolates_user_settings_except_sign_in` (fails before the fix in `tests/agent_clients.py`).
- [x] Regression: Preflight sees the run's sign-in and handles missing or malformed settings. The check also refuses a helper whose configured service would change → `tests/test_agent_results.py::test_claude_preflight_checks_isolated_sign_in` (fails before the fix in `tests/agent_clients.py`).
- [x] Regression: A judge login or quota error blocks with its text and a wrong grade still fails calibration → `tests/test_judge_cache.py::test_judge_blocker_survives_calibration` (fails before the fix in `tests/agent_checks.py`).

## Baseline + execution

Result: Passed
Evidence: The [base CI run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513111) passed on develop 4c1d78ca1. On Linux with Python 3.12.16, isolated Claude status lost the login and adding the helper restored it.
Execution: One builder commits each failing test before the shared client fix and the judge fix. Then run the focused tests, live case, regression replay, order check, rest shard and quick check.

## Risks + recovery

Check that the helper stays out of evidence and results. A later service refusal can still block grading. Revert the client and judge changes to recover the previous behavior.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: The focused login and calibration tests passed. Regression replay failed each named test on its pre-fix tree. The live CLI selected the helper but the service returned HTTP 401. Its configured service address was outside the permitted settings. Preflight now reports the mismatch. Successful live sign-in remains unverified.
E2E: N/A — no application journey. Run the command-line case by hand.
Real service: Required — Claude: one run of `readme-look-carry` with `--judge`. Check the sign-in and the reason the judge blocks.
AI calls: N/A — no new model call. The existing case uses the same rubric and cache.
Retro: The live run revealed that status can report login while the isolated service rejects the credential → `tests/test_agent_results.py::test_claude_preflight_blocks_a_helper_sent_to_a_different_service`. The diagnostic leak is covered by `tests/test_agent_results.py::test_claude_diagnostics_keep_the_helper_out_of_evidence`.

Delivery target: Merge
Delivery: Pending — required remote proof.
