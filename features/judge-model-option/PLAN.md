# Name the judge model for agent checks

Status: Complete

## Outcome + scope

`tests/agent_checks.py` takes an option that names the judge model and an option that names the program that grades, the Claude default comes from the reasoning role of `.agents/models.json`. Non-goals: a change to the rule for judged cases, which still asks for one Claude and one Codex case; the owner decides about a lasting fallback; a change to `challenge` or any hook, and a model run.
Journeys: N/A — Hard Eng has no app screens; the change is in a test tool that a maintainer runs.

## Sources + coverage

Sources: the text of issue 1532 with its one comment, read in full
Reviewer: a fresh agent that did not build the change read the issue, this plan and the diff, and ran the tool with stand-in client programs on 24 Dec 2026. It found two faults; both are repaired here.
Deliverables: None

- Sign-in view: In scope — Preflight and run use the same sign-in view
- Limit or sign-in reply: In scope — A judge reply that is a usage-limit or sign-in error ends as blocked with that text
- Codex judge model: In scope — The Codex judge takes the reasoning role
- Claude judge model: In scope — The Claude default is the reasoning model of the settings
- An option to name the judge model: In scope — The named judge model grades each arm
- The rule for one program with no quota: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the owner allowed a run with one program for 24 Dec 2026 only
- A way to run what the rule allows: In scope — The chosen program grades each arm
- "With one program out, both cases are out.": Later — coordinator — Authority: "Optional improvements + extra infra only on explicit request" (AGENTS.md, 23 Dec 2026)
- Kept calibration controls: Proposal — controls that a judge graded are kept only when the judge model name holds a digit, a context size such as `[1m]` left out; yes — user, standing authority for this backlog, 23 Dec 2026
- Result line of a run that grades itself: Proposal — each result line says when the agent and the judge are the same program; yes — user, standing authority for this backlog, 23 Dec 2026
- Reuse across programs: Proposal — a run that its own program graded is never reused for the other program, and takes no run from it; yes — user, standing authority for this backlog, 23 Dec 2026
- Usage-limit record: Proposal — the record that `challenge` keeps blocks the judge only when the judge model is the default of its program; yes — user, standing authority for this backlog, 23 Dec 2026

## Repository context

Owners: `tests/agent_compare.py` owns the options, the choice of the judge and the reuse of a partner run; `tests/agent_results.py` owns the key of a run; `tests/agent_clients.py` owns the default model of each client. `AGENTS.override.md` owns the rule for the judge case and stays as it is.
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

- Judge program, the facts and the result:

| `--judge` | `--judge-agent` | Result |
| --- | --- | --- |
| no | not given | no judge |
| no | given | usage error that names both options |
| yes | not given | the other program grades |
| yes | the other program | the other program grades; the same key as with no option |
| yes | the program of the agent | that program grades, only that program is asked in preflight, and each result line says so |

- Reuse of a run of the other program, under a usage limit:

| Judge of this run | Judge of the earlier run | Result |
| --- | --- | --- |
| none, or not its own program | none, or not its own program | reused when the other settings agree |
| its own program | any | not reused |
| any | its own program | not reused |

- Usage-limit record of the judge's program:

| Live record | Judge model | Result |
| --- | --- | --- |
| no | any | the judge runs |
| yes | the default of the program | blocked with the text of the record |
| yes | another name | the judge runs; its own limit reply blocks the case |

- Calibration controls that the judge graded as expected:

| Judge model name | Result |
| --- | --- |
| holds a digit before any `[` | kept and not asked again |
| holds no digit there, such as `opus` or `opus[1m]` | asked on each run |

- Judge model of an earlier run with the same agent program and the same judge program:

| This run | Earlier run | Result |
| --- | --- | --- |
| names a model | names the same model | reused when the other settings agree |
| names no model | names no model, and the default was the same | reused when the other settings agree |
| names no model | names no model, and the local overlay had another default | not reused |
| any other pair | any other pair | not reused |

- `results.json` holds the judge model of a judged run: `judge_model` for a named one, `judge_default_model` for the default.
- The Claude default is the default of the agent under test too, as the Codex default already is.
- A broken local overlay leaves the Claude default at the shipped model, so a Claude run without a judge still starts.
- Decision: an alias can move to a new model with no change of its name. So the digit rule keeps the check of commit `5056278de`: a new model behind a name is asked the controls again.
- A program that grades its own work is a weaker check than the other program. So it is never the default, each result line says it, and the rule for judged cases does not ask for it.

## Acceptance + steps

- [x] Regression: the judge model had no option → `tests/test_judge_model.py::test_the_named_judge_model_grades_each_arm`. The fix changes `tests/agent_compare.py` and `tests/agent_results.py`.
- [x] Regression: the Claude default was a fixed name → `tests/test_judge_model.py::test_the_claude_default_follows_the_settings`. The fix changes `tests/agent_clients.py`.
- [x] Logic: a run is not reused after the local overlay moved the default judge model → `tests/test_judge_model.py::test_a_run_with_another_default_judge_is_not_reused`
- [x] Logic: The named judge model grades each arm of a plain run and of a compare run; with no name the default grades → `tests/test_judge_model.py::test_the_named_judge_model_grades_each_arm`
- [x] Logic: the option without `--judge` is a usage error, and the help text names the default → `tests/test_judge_model.py::test_a_judge_model_without_judge_is_refused`, `tests/test_judge_model.py::test_the_help_names_the_default_judge_model`
- [x] Logic: a live usage-limit record blocks the default judge model only → `tests/test_judge_model.py::test_a_usage_limit_record_blocks_the_default_judge_only`
- [x] Logic: a run with another judge model is not reused → `tests/test_judge_model.py::test_a_run_with_another_judge_model_is_not_reused`
- [x] Logic: controls are kept only for a judge model name that holds a digit, a context size such as `[1m]` left out → `tests/test_judge_model.py::test_controls_are_kept_only_for_a_name_with_a_version`
- [x] Logic: The Claude default is the reasoning model of the settings → `tests/test_judge_model.py::test_the_claude_default_follows_the_settings`, `tests/test_judge_cache.py::test_codex_judge_uses_the_reasoning_model`
- [x] Logic: The Codex judge takes the reasoning role → `tests/test_judge_cache.py::test_codex_judge_uses_the_reasoning_model`
- [x] Logic: a broken local overlay does not stop a Claude run → `tests/test_agent_results.py::test_claude_without_judging_ignores_broken_model_overlay`
- [x] Logic: Preflight and run use the same sign-in view → `tests/test_agent_results.py::test_claude_preflight_checks_isolated_sign_in`
- [x] Logic: A judge reply that is a usage-limit or sign-in error ends as blocked with that text → `tests/test_judge_cache.py::test_judge_blocker_survives_calibration`
- [x] Logic: The chosen program grades each arm, asks its own controls, and only the programs of the run are asked in preflight → `tests/test_judge_model.py::test_the_chosen_program_grades_each_arm`
- [x] Logic: the option without `--judge` is a usage error, and the help text names the default → `tests/test_judge_model.py::test_a_judge_program_without_judge_is_refused`, `tests/test_judge_model.py::test_the_help_names_the_default_judge_program`
- [x] Logic: a run that its own program graded is not reused across programs → `tests/test_judge_model.py::test_a_run_that_graded_itself_is_not_reused_across_programs`
- [x] Logic: the review case reads an example that the report gives in a table row → `tests/test_judge_model.py::test_the_review_case_reads_an_example_in_a_table`. The fix changes `tests/agent_checks.py`.

## Baseline + execution

Result: Passed
Evidence: Starting commit is the branch `trial-join`, clean. The three tests that prove the fixed parts pass on it.
Execution: One builder. Order: this plan, then for each fault a failing test and its fix. No model run.

## Risks + recovery

- Risk: the alias of the Claude reasoning role can move to a new model. The controls are then asked again, and `results.json` holds the model that each agent run used.
- Limit: an earlier run of the same clean tree can be reused after an alias moved, when the client version is the same.
- Limit: with an alias as default, the check of the model that ran accepts each version of that family.
- Limit: a completed judge reply such as "5-hour limit reached" or "You've hit your session limit", which the client does not mark as an error, is blocked and never a grade, but the line then says that the judge misgraded a control. A reply that the client marks as an error shows its own text.
- Limit: when the judge's program has a live usage-limit record, the line still says "run the case on the other client". The help text names the options that work.
- Limit: a judge that reports another model than the asked one is not found; the tool compares only the model of the agent run.
- Limit: a broken or missing `.agents/models.json` in the checkout ends the tool with a Python error when it needs a default model. A broken local overlay does so when Codex is the agent or the judge.
- Limit: a judge of the same program can share the mistakes of the agent. The two controls find a judge that misgrades them, not that.
- Recovery: revert the commits; no stored state has a new form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Each new test failed on the code before its fix. On 24 Dec 2026, on the current `develop`, after the last fix: the ten test files that name a changed module pass, 557 tests; static and quick pass; in the rest shard all gates pass but `source-freshness`, which gets HTTP 403 on this machine because it cannot read other repositories; CI runs it.
Late faults: the fresh agent of the Reviewer line found that a run was reused after the default judge model moved, and that the controls of `opus[1m]` were kept. The same holds for the table row of the review case. For each one the failing test is committed before its fix. Their rows say Logic, not Regression: this branch had changed the fixed files before, so the order check, which counts from the first change of a file, refuses a Regression row for them, and its automatic proof does not cover them. The Codex half of the first fault was on `develop` before this branch.
Rule text: none changed. An earlier form of this branch let one program stand in for good when the other one is at its limit; it was taken out, because the owner allowed that for 24 Dec 2026 only ("No, test with Claude only"). Codex is not tested here.
E2E: N/A — no user journey; `tests/test_judge_model.py` runs the tool's own `main` with stand-in clients.
Real service: Passed — claude, 24 Dec 2026, on a machine with a signed-in Claude, with the agent on `claude-opus-5-6`: `planned-update-step` passed with the default judge model `opus`, and passed again with `--judge-model claude-opus-5-5`; each line said `agent and judge are both claude`. `review-only` failed first with `report gives no input whose wrong result the fixture confirms`, before its judge was asked: the agent had given two right examples in a table, which the case did not read. The last row of the acceptance list repairs that. After the repair it passed: `PASS     review-only #1    agent and judge are both claude`. Codex is not run, by the decision of the owner above.
The commands for a machine with Claude only, each run on 24 Dec 2026 with a stand-in `claude` program and no `codex` on PATH; each one graded the case:

```
uv run python tests/agent_checks.py --client claude --judge --judge-agent claude --case planned-update-step
uv run python tests/agent_checks.py --client claude --judge --judge-agent claude --judge-model claude-opus-5-5 --case planned-update-step
uv run python tests/agent_checks.py --client claude --judge --judge-agent claude --case review-only
```

The first uses the default Claude model, the second a named one, the third is a second case with Claude as the judge of a Claude run. All three name `--judge-agent claude`: without it Codex grades a Claude run, and the case is blocked where Codex is missing. So the default judge program stays unproved with real models; the stand-in tests cover it.
AI calls: N/A — the change adds no call; it names the program and the model of the judge calls that the tool already makes.
Retro: A judge had one fixed model and one fixed program, so one used-up limit stopped every judged case → `tests/test_judge_model.py::test_the_named_judge_model_grades_each_arm` and `tests/test_judge_model.py::test_the_chosen_program_grades_each_arm` now fail for that gap.

Delivery target: Merge
Delivery: Pending — required remote proof.
