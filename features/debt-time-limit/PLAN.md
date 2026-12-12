# A gate that stops at its time limit records no debt

Status: Draft

## Outcome + scope

When a gate stops at its time limit during `adopt` or an update, the debt step records the gate's own progress text as old findings, and the next CI check fails HE-DEBT-SHRINK-ONLY (#1195). Now a gate that stops at its limit is not judged: a first `adopt` writes no record and names the gate, and a record that exists keeps that gate's lines unchanged. A gate beside it that fails with a real finding is still judged. Side note of #1195: two Semgrep packs with the same pinned rules no longer pass one rules file twice. Non-goals: reading debt only from a findings report for every tool; an automatic retry of a stopped gate.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1195, read in full; the coordinator's message that queued #1195 after #1181, read in full; the coordinator's rule while the Mac is busy, "a gate that stops at its time limit is not a finding; rerun that gate alone, and never commit hard-eng.debt.json after a time-limit stop", read in full.
Reviewer: Pending — the coordinator starts the second reader at the plan's first commit.
Deliverables: None

- #1195 suggestion 1, "A gate that stops at its limit ... records no debt": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- #1195 suggestion 1, "The update or adopt fails with the timeout line, or retries that gate once, as the normal check does": Proposal — a first `adopt` fails before it writes and names the stopped gate, after the run's own line with the step to run that gate alone; a record that exists keeps the gate's lines unchanged; no automatic retry, since the normal check does not retry a stopped gate either; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1195 suggestion 2, "Debt is read only from the gate's findings output (for Semgrep, the JSON report), never from its console text": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); it changes how the debt of every tool is read, while a full run prints the same console lines each time, so only a run cut short differs, which suggestion 1 covers
- #1195 suggestion 3, "A test: a timed-out security gate adds no entry to hard-eng.debt.json": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- #1195 side note, "the same `--config` pack path is passed twice in one Semgrep command line": In scope — A Semgrep command that names two packs with the same rules passes their rules file once
- Coordinator rule, "a gate that stops at its time limit is not a finding": In scope — A counted change whose gate stops at its time limit keeps that gate's recorded lines unchanged
- Coordinator rule, "never commit hard-eng.debt.json after a time-limit stop": In scope — A gate that stops at its time limit adds no line to hard-eng.debt.json
- No real finding is lost beside a stopped gate: In scope — A gate that fails with a real finding beside a stopped gate is still recorded

## Repository context

Owners: `.hooks/gate_times.py` owns `STOPPED_AT_LIMIT`, the gates that stopped at their limit in this run; `.hooks/debt.py` `unjudged` and `held` decide which failed gates are not judged and keep their lines; `.hooks/semgrep_packs.py` `pinned_packs` builds the Semgrep command.
Same cause: `run_limited_gate` in `.hooks/gate_runner.py` keeps the gate log in its `finally`, so a gate cut at its limit leaves its progress text in `OUTPUTS`, and `settle_gate_time` marks it failed; `debt.recorded_gates` then read that text as findings. `unjudged` already refused a Semgrep scan that was not made in full, and `held` kept the old lines only for that case, so the fix joins the time-limit stop to both. `debt.judge` reads `unjudged` too, so a normal check of a gate with debt keeps the stop as a failure. The `updated_debt` docstring said `adopt` has no time limit, but `adopt` passes `gate_budget` to `run_gates`.
Single source: whether a gate stopped at its limit is read from `gate_times.STOPPED_AT_LIMIT` through one helper beside it; nothing is copied.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message: "After #1181 is pushed, take #1195 (a timed-out gate records its progress text as debt) as queued."

## Acceptance + steps

- [ ] A gate that stops at its time limit adds no line to hard-eng.debt.json → `tests/test_debt_time_limit.py`
- [ ] A counted change whose gate stops at its time limit keeps that gate's recorded lines unchanged → `tests/test_debt_time_limit.py`
- [ ] A gate that fails with a real finding beside a stopped gate is still recorded → `tests/test_debt_time_limit.py`
- [ ] A Semgrep command that names two packs with the same rules passes their rules file once → `tests/test_semgrep_packs.py`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: one builder; plan, then each failing test, then its fix.

## Risks + recovery

A first `adopt` on a loaded machine now fails where it wrote a wrong record before; the run names the gate and the step to run it alone. Recovery: revert the commits; no change keeps stored state.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
