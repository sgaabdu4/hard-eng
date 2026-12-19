# Builder model: Codex implementation moves to gpt-6.3-astra

Status: Ready

## Outcome + scope

The shipped Codex implementation model changes from `gpt-6.2-sol` to `gpt-6.3-astra`, with effort `high` and service tier `default` unchanged. After it, no shipped default names `gpt-6.2-sol`. Non-goals: the Codex lookup role, every Claude and Antigravity value, and all code stay.
Journeys: N/A — no user-facing journey; one value in a config file and the test that pins it.

## Sources + coverage

Sources: N/A — the owner's words of 19 Dec 2026 are the only source: "never use 6.2 sol, only allowed to use gpt 6.3 astra if you need to for gpt models", and "yes" to the coordinator's line that the shipped settings still name `gpt-6.2-sol` for Codex builders.
Deliverables: None

## Repository context

Owners: `.agents/models.json` (`hosts.codex.implementation.model`); `.hooks/models.py` (`ROLES`, `cli_flags`) reads it; `.claude/rules/model-roles.md` tells agents to take subagent models from that file.
Same cause: N/A — a model name moves in config; it fixes no code bug. A search of `tests/`, `.hooks/`, `docs/`, `.agents/skills/` and `.claude/rules/` for `6.2-sol` found the shipped value pinned only in `tests/test_models.py`.
Single source: the one owner is `.agents/models.json`. Prose in `.claude/rules/model-roles.md` and `AGENTS.md` names no model, so no copy needs a merge.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "never use 6.2 sol, only allowed to use gpt 6.3 astra if you need to for gpt models" (owner, 19 Dec 2026).
Decision: the change edits `hosts.codex.implementation.model` and nothing else. The lookup role keeps its small model: the owner's "yes" answered a line about `gpt-6.2-sol` for Codex builders only.
Decision: the review role already names `gpt-6.3-astra`, so Codex reasoning and Codex implementation now use one model. The file keeps both keys, because other hosts use two models and one reader serves all hosts.

## Acceptance + steps

- [ ] Logic: the shipped Codex implementation role names `gpt-6.3-astra` with effort `high` and tier `default`, and the reasoning and lookup roles stay → `tests/test_models.py::test_shipped_models_json_loads_with_expected_defaults_and_flags` fails before the config moves and passes after it.

## Baseline + execution

Result: Passed
Evidence: develop df3fa7462 is the branch point; its [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50477317821) passed. The coordinator ran `codex exec -m gpt-6.3-astra -c model_reasoning_effort=high -c service_tier=default --sandbox read-only` on this machine on 19 Dec (codex-cli 0.178.0) and it exited 0; implementation uses the same model, effort and tier.
Execution: the plan first, then the test red, then the JSON green, each as its own commit; then the focused tests, the `rest` shard and one independent review round.

## Risks + recovery

- The cost and the speed of the new model as a builder against the old one are not checked. Recovery: revert the one JSON line.
- `.agents/models.json` is a review input, so a saved independent review in a project ends once that project takes this release, and its next review runs again.

## ux_reference

N/A — no screen; the change is one config value.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the test reads the shipped file through the real loader.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added; the change names the model of subagents that a Codex host starts.
Retro: Pending — written at task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
