# Name the judge model for agent checks

Status: Ready

## Outcome + scope

`tests/agent_checks.py` takes an option that names the judge model, the Claude default comes from the reasoning role of `.agents/models.json`, and the rule says what may stand in when one program has no quota. Non-goals: a new option that picks the judge's program, a change to `challenge` or any hook, and a model run.
Journeys: N/A — Hard Eng has no app screens; the change is in a test tool that a maintainer runs.

## Sources + coverage

Sources: the text of issue 1532 with its one comment, read in full
Reviewer: N/A — one short source; this builder may start no second agent.
Deliverables: None

- Sign-in view: In scope — Preflight and run use the same sign-in view
- Limit or sign-in reply: In scope — A judge reply that is a usage-limit or sign-in error ends as blocked with that text
- Codex judge model: In scope — The Codex judge takes the reasoning role
- Claude judge model: In scope — The Claude default is the reasoning model of the settings
- An option to name the judge model: In scope — The named judge model grades each arm
- The rule for one program with no quota: In scope — the judge of the other host may stand in
- "With one program out, both cases are out.": Later — coordinator — Authority: "Optional improvements + extra infra only on explicit request" (AGENTS.md, 23 Dec 2026)
- Kept calibration controls: Proposal — controls that a judge graded are kept only when the judge model name holds a digit; yes — user, standing authority for this backlog, 23 Dec 2026
- Usage-limit record: Proposal — the record that `challenge` keeps blocks the judge only when the judge model is the default of its program; yes — user, standing authority for this backlog, 23 Dec 2026

## Repository context

Owners: `tests/agent_compare.py` owns the options, the choice of the judge and the reuse of a partner run; `tests/agent_results.py` owns the key of a run; `tests/agent_clients.py` owns the default model of each client; `AGENTS.override.md` owns the rule for the judge case.
Same cause: the Codex default was a fixed name before and now reads the reasoning role. Searched the tracked Python files for the fixed Claude name: the only default is in `tests/agent_clients.py`; the other hits are test data.
Single source: the model of each role is in `.agents/models.json`. Both client defaults now read it through `role_config` in `.hooks/models.py`; no other copy of a default stays in the test tools.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026. Delivery by the coordinator.

- Judge option, the facts and the result:

| `--judge` | `--judge-model` | Result |
| --- | --- | --- |
| no | not given | no judge |
| no | given | usage error that names both options |
| yes | not given | the reasoning model of the judge's program |
| yes | given | the named model |

- Usage-limit record of the judge's program:

| Live record | Judge model | Result |
| --- | --- | --- |
| no | any | the judge runs |
| yes | the default of the program | blocked with the text of the record |
| yes | another name | the judge runs; its own limit reply blocks the case |

- Calibration controls that the judge graded as expected:

| Judge model name | Result |
| --- | --- |
| holds a digit | kept and not asked again |
| holds no digit, such as an alias | asked on each run |

- Reuse of an earlier run: only when both runs name the same judge model, or both name none.
- The Claude default is the default of the agent under test too, as the Codex default already is.
- Decision: an alias can move to a new model with no change of its name. So the digit rule keeps the check of commit `5056278de`: a new model behind a name is asked the controls again.
- Open: the tool runs the judge on the other program only. So no command can do the stand-in that the rule allows. An option for the judge's program is not in this change: the batch note names the model option only.

## Acceptance + steps

- [ ] Regression: the judge model had no option → `tests/test_judge_model.py::test_the_named_judge_model_grades_each_arm`. The fix changes `tests/agent_compare.py` and `tests/agent_results.py`.
- [ ] Regression: the Claude default was a fixed name → `tests/test_judge_model.py::test_the_claude_default_follows_the_settings`. The fix changes `tests/agent_clients.py`.
- [ ] Logic: The named judge model grades each arm of a plain run and of a compare run; with no name the default grades → `tests/test_judge_model.py::test_the_named_judge_model_grades_each_arm`
- [ ] Logic: the option without `--judge` is a usage error, and the help text names the default → `tests/test_judge_model.py::test_a_judge_model_without_judge_is_refused`, `tests/test_judge_model.py::test_the_help_names_the_default_judge_model`
- [ ] Logic: a live usage-limit record blocks the default judge model only → `tests/test_judge_model.py::test_a_usage_limit_record_blocks_the_default_judge_only`
- [ ] Logic: a run with another judge model is not reused → `tests/test_judge_model.py::test_a_run_with_another_judge_model_is_not_reused`
- [ ] Logic: controls are kept only for a judge model name that holds a digit → `tests/test_judge_model.py::test_controls_are_kept_only_for_a_name_with_a_version`
- [ ] Logic: The Claude default is the reasoning model of the settings → `tests/test_judge_model.py::test_the_claude_default_follows_the_settings`, `tests/test_judge_cache.py::test_codex_judge_uses_the_reasoning_model`
- [ ] Logic: The Codex judge takes the reasoning role → `tests/test_judge_cache.py::test_codex_judge_uses_the_reasoning_model`
- [ ] Logic: Preflight and run use the same sign-in view → `tests/test_agent_results.py::test_claude_preflight_checks_isolated_sign_in`
- [ ] Logic: A judge reply that is a usage-limit or sign-in error ends as blocked with that text → `tests/test_judge_cache.py::test_judge_blocker_survives_calibration`
- [ ] The bullet of the judge case says that the judge of the other host may stand in when one program has no quota → N/A — rule text; a test of its words proves no behavior.

## Baseline + execution

Result: Passed
Evidence: Starting commit is the branch `trial-join`, clean. The three tests that prove the fixed parts pass on it.
Execution: One builder. Order: this plan, then for each fault a failing test and its fix, then the rule text. No model run.

## Risks + recovery

- Risk: the alias of the Claude reasoning role can move to a new model. The controls are then asked again, and `results.json` holds the model that each agent run used.
- Limit: an earlier run of the same clean tree can be reused after an alias moved, when the client version is the same.
- Limit: with an alias as default, the check of the model that ran accepts each version of that family.
- Recovery: revert the commits; no stored state has a new form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; `tests/test_judge_model.py` runs the tool's own `main` with stand-in clients.
Real service: Required — claude and codex: one `--judge` case graded with the default Claude model and one with a named judge model. No model was run in the build.
AI calls: N/A — the change adds no call; it names the model of the judge calls that the tool already makes.

Delivery target: Merge
Delivery: Pending — required remote proof.
