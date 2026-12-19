# Builder model: Codex implementation moves to gpt-6.3-astra

Status: Complete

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

- [x] Logic: the shipped Codex implementation role names `gpt-6.3-astra` with effort `high` and tier `default`, and the reasoning and lookup roles stay → `tests/test_models.py::test_shipped_models_json_loads_with_expected_defaults_and_flags` fails before the config moves and passes after it.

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

Result: Passed
Evidence: Linux, Python 3.14. Red first: with the test moved and the config not, `tests/test_models.py` gave 1 failed and 40 passed; the 1 is the test that reads the shipped file. After the config change `tests/test_models.py`, `tests/test_challenge.py`, `tests/test_look.py` and `tests/test_skill_links.py` gave 148 passed. `check --base origin/develop --shard rest` passed its 22 gates; only the plan stage line failed, because the plan was Ready. Hook timing: not run, because no hook code changes; one value in a file that the hooks already read. Not checked: a builder subagent that a Codex host starts with the new value.
E2E: N/A — no user journey; the test reads the shipped file through the real loader.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added; the change names the model of subagents that a Codex host starts.
Retro: (1) The first model change moved only the review role, so the shipped file still named the old model for builders → None — the owner asked for the review model then and for every new start now; each change is one value with its own test line. (2) One test holds the shipped model names as typed text → None — it is the proof that the shipped file holds the value, so a typed value is the point of the test.

Delivery target: Merge
Delivery: Pending — required remote proof.
