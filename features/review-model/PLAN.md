# Review model: Codex reasoning moves to gpt-6.3-astra

Status: Complete

## Outcome + scope

The shipped Codex reasoning model changes from `gpt-6.2-sol` to `gpt-6.3-astra`, with effort `high` and service tier `default` unchanged. Non-goals: the Codex implementation role stays `gpt-6.2-sol`, the lookup role and every Claude and Antigravity value stay, and no code changes.
Journeys: N/A — no user-facing journey; one value in a config file and the tests that pin it.

## Sources + coverage

Sources: N/A — the owner's request of 19 Dec 2026 is the only source: "Can we update models.json to use gpt 6.3 astra instead of sol as the adversarial review model now?"
Deliverables: None

## Repository context

Owners: `.agents/models.json` (`hosts.codex.reasoning.model`); `.hooks/models.py` (`cli_flags`); `.hooks/challenge.py` (lines 252, 319, 840) and `.hooks/look_reviewer.py` (line 37), which read the `reasoning` role.
Same cause: N/A — a model name moves in config; it fixes no code bug. A search of `tests/`, `.hooks/`, `docs/`, `.agents/skills/` and `.claude/rules/` for `gpt-6` found the shipped Codex reasoning model pinned only in `tests/test_models.py`, `tests/test_challenge.py` and `tests/test_look.py`.
Single source: the one owner is `.agents/models.json`. There is no separate review key, so the move also reaches the design review on Codex and Codex reasoning subagents, because every one of them reads the `reasoning` role. Prose in `.claude/rules/model-roles.md` and `AGENTS.md` names no model, so no copy needs a merge.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "Can we update models.json to use gpt 6.3 astra instead of sol as the adversarial review model now?" (owner, 19 Dec 2026).
Decision: the change edits `hosts.codex.reasoning.model` and nothing else, because the reviewers read no other key.
Decision: tests that read the shipped file name the new model; tests that write their own fixture file keep their value.

## Acceptance + steps

- [x] Logic: the shipped Codex reasoning role names `gpt-6.3-astra` with effort `high` and tier `default`, and the Codex implementation role stays `gpt-6.2-sol` → `tests/test_models.py::test_shipped_models_json_loads_with_expected_defaults_and_flags` passes with the new model.
- [x] Logic: the adversarial review on a Claude host and the trusted-base review run `codex exec -m gpt-6.3-astra` → `tests/test_challenge.py::test_claude_host_runs_codex_read_only_without_user_plugins_and_closed_stdin` and `tests/test_challenge.py::test_branch_models_json_edit_cannot_override_trusted_base_for_challenge` pass.
- [x] Logic: the design review on a fallback host runs `codex exec -m gpt-6.3-astra` → `tests/test_look.py::test_look_passes_models_json_flags_and_supports_agy_host_fallback` passes.

## Baseline + execution

Result: Passed
Evidence: develop 17f491410 is the branch point; the coordinator ran `codex exec -m gpt-6.3-astra -c model_reasoning_effort=high -c service_tier=default --sandbox read-only` on this machine (codex-cli 0.178.0) and it exited 0.
Execution: one builder on branch `fix/review-model-1219`; the plan first, then the tests red, then the JSON green, each as its own commit; the coordinator runs the review rounds.

## Risks + recovery

- The cost and the speed of the new model against the old one are not checked, and the Codex CLI on other machines is not checked. Recovery: revert the one JSON line.

## ux_reference

N/A — no screen; the change is one config value.

## Verification

Result: Passed
Evidence: Linux, Python 3.14. Red first: with the tests moved and the config not, `tests/test_models.py`, `tests/test_challenge.py` and `tests/test_look.py` gave 7 failed and 124 passed; the 7 are the tests that read the shipped file. After the config change the same three files and `tests/test_skill_links.py` gave 148 passed. `check --base origin/develop --shard rest` passed its 22 gates; only the plan stage line failed, because the plan was Ready. Hook timing: not run, because no hook code changes; one value in a file that the hooks already read. Not checked: a real review round by the new model, which can run only after the merge, because the review reads its model from the base branch.
E2E: N/A — no user journey; the three tests above run the real hook code with a stand-in Codex program.
Real service: N/A — no outside service is called by the tests; the coordinator's one real CLI call is recorded in Baseline.
AI calls: N/A — no AI call is added; the change names the model of an existing review call.
Retro: (1) The request named the adversarial review, and one key also feeds the design review on Codex and Codex reasoning subagents → None — one key for the review role is by design; the plan and the pull request state the reach. (2) Seven tests hold the shipped model name as typed text → None — they are the proof that the shipped value reaches the reviewer command, so a typed value is the point of each test.

Delivery target: Merge
Delivery: Pending — required remote proof.
