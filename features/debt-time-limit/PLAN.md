# A gate that stops at its time limit records no debt

Status: Complete

## Outcome + scope

When a gate stops at its time limit during `adopt` or an update, the debt step records the gate's own progress text as old findings, and the next CI check fails HE-DEBT-SHRINK-ONLY (#1195). Now `adopt` and `adopt --update` write nothing when a gate stopped at its limit: they fail and name the gate, the run prints the step to run that gate alone, and `hard-eng.debt.json` stays as it was, whether or not a record exists. Side note of #1195: two Semgrep packs with the same pinned rules no longer pass one rules file twice. Non-goals: reading debt only from a findings report for every tool; an automatic retry of a stopped gate; other exits that are not findings (Later row below).
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1195, read in full; the coordinator's message that queued #1195 after #1181, read in full; the coordinator's rule while the Mac is busy, "a gate that stops at its time limit is not a finding; rerun that gate alone, and never commit hard-eng.debt.json after a time-limit stop", read in full.
Reviewer: second reader (Opus), started with only #1195, the two coordinator messages and this plan — 13 findings, all repaired: rows for the Problem, "or exits for any reason other than its findings", "rerun that gate alone" and the merge target; the Proposal now says why `adopt` refuses to write instead of keeping the stopped gate's lines in a rewritten record; the overclaims "is still recorded", "counted change" and "which suggestion 1 covers" are gone; the unsourced "No real finding is lost" row is gone; the never-commit rule now maps to an unchanged file; Same cause names the side note's cause, the other exits and the `@related` key; a test for `--update` was added.
Deliverables: None

- #1195 Problem, "the debt step records the gate's own progress output as old findings": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- #1195 suggestion 1, "A gate that stops at its limit ... records no debt": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- #1195 suggestion 1, "or exits for any reason other than its findings": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a run stopped by a signal raises `KeyboardInterrupt` before anything is recorded (`.hooks/process_group.py:107`), and a gate that cannot start is refused at a first adopt already (`tests/test_debt.py:168`); a tool that crashes and prints a trace is the change of suggestion 2
- #1195 suggestion 1, "The update or adopt fails with the timeout line, or retries that gate once, as the normal check does": Proposal — `adopt` and `adopt --update` fail before they write whenever a gate stopped at its limit, with or without a record, and name the gate after the run's own "stopped at its limit; run it alone" line; a record is not rewritten with the stopped gate's old lines kept, because a rewritten file is a change to commit, which the coordinator's rule forbids after a stop; no automatic retry, since the normal check does not retry a gate that stops at its limit either (its only retry is Semgrep's own per-file retry); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1195 suggestion 2, "Debt is read only from the gate's findings output (for Semgrep, the JSON report), never from its console text": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); it changes how the debt of every tool is read; this change stops only the case the issue saw, a gate cut at its limit
- #1195 suggestion 3, "A test: a timed-out security gate adds no entry to hard-eng.debt.json": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- #1195 side note, "the same `--config` pack path is passed twice in one Semgrep command line": In scope — A Semgrep command that names two packs with the same rules passes their rules file once
- Coordinator rule, "a gate that stops at its time limit is not a finding": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- Coordinator rule, "rerun that gate alone": In scope — A first adopt with a stopped gate fails, names the gate and prints the step to run it alone
- Coordinator rule, "never commit hard-eng.debt.json after a time-limit stop": In scope — A record stays byte for byte as it was when a gate stops at its time limit
- Coordinator, "Do not merge or watch the PR": Proposal — `Delivery target: Merge` stays, and the coordinator merges, as for #1181; this builder opens the PR and does not watch or merge it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/gate_times.py` owns `STOPPED_AT_LIMIT`, the gates that stopped at their limit in this run; `.hooks/debt.py` `record` decides whether `adopt` writes; `.hooks/semgrep_packs.py` `pinned_packs` builds the Semgrep command.
Same cause: `run_limited_gate` in `.hooks/gate_runner.py` keeps the gate log in its `finally`, so a gate cut at its limit leaves its progress text in `OUTPUTS`, and `settle_gate_time` marks it failed; `debt.recorded_gates` then read that text as findings. `record` already refused a first adopt with a gate it cannot record; now it also refuses, with or without a record, when a failed gate is in `STOPPED_AT_LIMIT`, before anything is written. A normal check does not change: `settle_gate_time` already fails a stopped gate, a related one too. Other exits that are not findings are the Later row. Side note cause: a built rules file is named by its pinned hash, so two packs with the same rules gave one path twice, as the log in the issue shows. The `updated_debt` docstring said `adopt` has no time limit, but `adopt` passes `gate_budget` to `run_gates`.
Single source: whether a gate stopped is read only from `gate_times.STOPPED_AT_LIMIT`, by `record`, with the same gate keys as the failed set; nothing is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message: "After #1181 is pushed, take #1195 (a timed-out gate records its progress text as debt) as queued."

## Acceptance + steps

- [x] A gate that stops at its time limit adds no line to hard-eng.debt.json → `tests/test_debt_time_limit.py::test_a_first_adopt_writes_no_record_when_a_gate_stops_at_its_limit`
- [x] A first adopt with a stopped gate fails, names the gate and prints the step to run it alone → `tests/test_debt_time_limit.py::test_a_first_adopt_writes_no_record_when_a_gate_stops_at_its_limit`
- [x] A record stays byte for byte as it was when a gate stops at its time limit → `tests/test_debt_time_limit.py::test_a_record_stays_as_it_is_when_a_gate_stops_at_its_limit`
- [x] `adopt --update` with a changed gate that stops at its limit fails and leaves the record unchanged → `tests/test_debt_update.py::test_adopt_update_writes_nothing_when_a_changed_gate_stops_at_its_limit`
- [x] A Semgrep command that names two packs with the same rules passes their rules file once → `tests/test_semgrep_packs.py::test_two_packs_with_the_same_rules_pass_their_rules_file_once`
- [x] A pack with every rule excluded writes no rules file → `tests/test_semgrep_packs.py::test_a_pack_with_every_rule_excluded_writes_no_rules_file`
- [x] Regression: a gate cut at its time limit during `adopt` wrote its progress text as debt → `.hooks/debt.py` → `tests/test_debt_time_limit.py::test_a_first_adopt_writes_no_record_when_a_gate_stops_at_its_limit` fails before the change: `adopt` returned 0 and wrote the record
- [x] Regression: two packs with the same rules passed one rules file twice → `.hooks/semgrep_packs.py` → `tests/test_semgrep_packs.py::test_two_packs_with_the_same_rules_pass_their_rules_file_once` fails before the change: `--config` appeared 2 times

## Baseline + execution

Result: Passed
Evidence: The new tests at the test commits, run against develop 6e3f195a8's hooks: 4 failed on behavior (`adopt` returned 0; `record` returned 0 and rewrote the record, with and without `--update`; `--config` appeared 2 times) and the 13 other pack tests passed.
Execution: one builder; plan, then each failing test, then its fix; the coordinator's second reader read the plan; review round 1 ran at 601b89ae1.

## Risks + recovery

An `adopt` or update on a loaded machine now fails where it wrote a wrong record before, and a real finding of another gate in that run waits for the next run too; the run names the gate and the step to run it alone. The update's `scan_update` then prints "Recording the old findings failed (exit 1)" and pushes nothing. Recovery: revert the commits; no change keeps stored state.

Review declined: .hooks/debt.py:646 .hooks/debt.py:571 a stop can vanish when `settled_run` runs the gates again after a worktree change :: the second run clears `OUTPUTS` and runs every gate in full, so the record comes from that complete run, and a gate that stops again in it is refused
Review declined: .hooks/gate_runner.py:286 a root package gate and a shared gate with the same name share one stop mark :: the two share one `OUTPUTS` entry and one record key on develop already, for every gate kind; this change adds no new collision
Review declined: features/debt-time-limit/PLAN.md:68 the Retro line directs a reader :: the plan form asks the retro for lessons; it records what went wrong and directs no review
Review declined: .hooks/debt.py:646 .hooks/gate_runner.py:884 .hooks/debt_update.py:284 CI's update rescan reads a stopped gate's progress text and asks for `adopt --update` :: develop does the same, and the CI check fails either way, since `settle_gate_time` fails a stopped gate and the run prints its "stopped at its limit; run it alone" line; only the extra hint differs, and #1195 is about what `adopt` writes
Review declined: .hooks/debt.py:635 the rule scan runs before a first adopt refuses a stopped gate :: develop's first-adopt refusal of a gate it cannot record has the same order; it costs time only on a run that already fails

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Red then green: the 4 new tests failed against develop's hooks and pass on this branch. Review round 1 (codex at 601b89ae1): the empty pack file and the update test were repaired with red-first tests (the `adopt --update` test fails on develop's `debt.py`), the stop rule moved from `unjudged` to `record` so a normal check is as before, and three points are declined above. Complete at 601b89ae1 found an autouse fixture that vulture reports as unused and a missing Regression row; both repaired. Focused run with the tests gate's xdist workers: the `test_debt*` files, gate cache, gate timeouts, gate limits, Semgrep packs, Semgrep rule check, proven copy, shards, shard workflow and basic mode — 565 passed after the round 1 repairs. Ruff, pyrefly and the Semgrep performance rules on the changed hook files: clean.
E2E: N/A — agent tool command with no user journey.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: (1) The first fix kept a stopped gate's lines in a rewritten record; the second reader showed that a rewritten file is still a change to commit after a stop, so `record` now refuses to write. Check a fix against each rule in the sources, not only against the issue's test. (2) A test left a gate in the module's stop set and changed the next test; an autouse fixture now resets it. (3) A plain `uv run pytest` lacks the xdist plugin that the tests gate adds, so a shard test failed on `-n`; run focused tests with the gate's `--with` plugins. Escaped bug (HE Learn): the tests gate had no case of `adopt` with a gate cut at its limit; the new tests fail on develop and now guard it.

Delivery target: Merge
Delivery: Pending — required remote proof.
