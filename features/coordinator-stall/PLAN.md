# Coordinator stall: a worker with no run going is resumed in the same run

Status: Complete

## Outcome + scope

A Trello coordinator reads a worker's run state from the host before it trusts the worker's last message. A worker that has not reported and has no run going is resumed in the same coordinator run, from its handover note; a worker that waits on its own run is left alone; a host that shows no run state keeps the 20-minute rule. Non-goals: any script, hook or config change, other skills, and the general subagent rule in `.claude/rules/subagents.md`.
Journeys: N/A — no user-facing journey; the coordinator's skill text changes.

## Sources + coverage

Sources: issue #1189, read in full; the coordinator's brief for this builder in this session (scope, review rule, end checks and delivery), read in full
Reviewer: a fresh Opus reader (issue, brief and plan only, 2026-12-12) found 8 gaps, each repaired: the six blind states and their expected actions are listed in Verification, with the reason no live coordinator run is possible here; rows for a worker waiting on a person and for a running worker; the interrupt rule says why a listed task does not count; "answer" means a new message or write, and the cancel keeps one worker per worktree; the `mode: "auto"` behaviour cites the tool's own text; the regression test has a coverage row and names what it asserts; rows for the three end checks.
Deliverables: None

- #1189 mechanism, read the worker's run state from the host before its last message: In scope — A worker that has not reported since its last brief is judged by its run state on a host that shows one
- #1189 mechanism, no run going = thread not running and no pending background task: In scope — A worker that has not reported, whose thread is not running and holds no pending background task, is resumed in the same run
- #1189 mechanism, no run going = an interrupt after its last turn: In scope — An interrupted worker that has not reported is resumed in the same run, even when the host still lists a background task
- #1189 mechanism, send the handover note at once with `mode: auto`: In scope — On T3 Code the resume is `t3_thread_send` with `mode: "auto"` and the handover note path
- #1189 mechanism, a fresh worker only if it does not answer: In scope — A resumed worker that still has no run going and no new message or write at the next coordinator run is cancelled and replaced by a fresh worker in the same worktree
- #1189 mechanism, keep the 20-minute rule for hosts with no run state: In scope — A host that shows no run state keeps the 20-minute stall rule
- #1189 proof, an idle worker with no pending task is resumed in the same run: In scope — A worker that has not reported, whose thread is not running and holds no pending background task, is resumed in the same run
- #1189 proof, a worker with a pending background task is left alone: In scope — A worker whose thread waits with a pending background task is left alone
- #1189 mechanism, "thread is not running": In scope — A worker whose thread is running is left alone
- Decision, a worker waiting on a person is not resumed: In scope — A worker whose thread waits on a person's answer is left alone
- Brief, bug-shaped parts get a failing repro test first: In scope — a host section that starts workers and says nothing about their run state
- Brief, Hard Eng is repo-agnostic, no project names: In scope — The changed text and tests name no project
- Brief, end check `challenge --local`: In scope — The closing `challenge` prints "Independent review by codex at <head>: clean"
- Brief, end check Complete: In scope — `check --base origin/develop --plan-stage Complete` prints "build checks passed"
- Brief, end check hook work: In scope — `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every hook it measures
- Brief, skill text checks (path search in tests/, skill links, biome): In scope — Every test that names an edited file passes, with `tests/test_skill_links.py` and biome on `.agents/skills`

## Repository context

Owners: `.agents/skills/trello-coordinator/references/run.md` (Workers rules, line 55 stall rule; line 62 `idle` cards); `.agents/skills/trello-coordinator/references/hosts.md` (each host's worker tools; T3 Code line 16 `Stalls`); `tests/test_trello_coordinator.py` (skill structure tests, `sections`). Observed host state on 2026-12-12 with `t3_thread_list`: a worker waiting on its own run shows `status: waiting` and lists the run in `pendingBackgroundTasks` with `awaited: true`; an interrupted worker shows `status: interrupted` with no pending task; a finished one shows `completed`; a thread waiting on an approval shows `waitingForInput: true`.
Same cause: the 20-minute stall rule in `run.md` line 55 is the only copy in the Trello skill; `.claude/rules/subagents.md` line 6 holds a general 20-minute rule for subagents, outside this brief's Trello scope (searched the repo for `20 minutes`, `20+ minutes` and `stall`). No earlier fix of this cause.
Single source: the stall rule keeps one owner, the Workers section of `run.md`; each host's tool names and fields live only in its `hosts.md` section, as the worker tools do today.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: build #1189 in the Trello skill area, plan first, failing test first, push and open the PR into develop; do not merge or watch.

Decision: the run-state rule applies only to a worker that has not reported since its last brief or follow-up, the scope that `run.md` already gives `idle` cards; a worker that reported, or waits on a person, is not resumed.
Decision: "does not answer" = at the next coordinator run the resumed worker still has no run going and no new message or write since the resume; the cancel before the fresh worker keeps the rule "Never two workers on one worktree" (`run.md`, Workers); `handover.md` records the resume time and the new task id that a send to a finished child returns, so a later cancel stops the right task.
Decision: `status: interrupted` counts as no run going even when `pendingBackgroundTasks` still lists a task, as the issue names an interrupt as its own condition: the interrupt can stop that run before its end notice. A wrong resume of a worker whose run still goes costs one message: the worker reads its run's log and waits.
Decision: only T3 Code shows run state today; Claude Code and Codex keep the 20-minute rule, as neither host gives a coordinator run a worker's run state across runs.

## Acceptance + steps

- [x] Regression: a host section that starts workers and says nothing about their run state → `.agents/skills/trello-coordinator/references/run.md` `.agents/skills/trello-coordinator/references/hosts.md` → `tests/test_trello_coordinator.py::test_every_host_that_starts_workers_says_how_to_read_their_run_state` asserts that each `hosts.md` section with a `- Workers =` line also has a `- Run state =` line; it fails before the rule text and passes after it.
- [x] Logic: A worker that has not reported since its last brief is judged by its run state on a host that shows one → N/A — no test can run a coordinator here: the skill stops in a worktree and needs the project's board; the Writing Great Skills Reader answers seven thread states blind, listed with their expected actions in Verification.
- [x] Logic: A worker that has not reported, whose thread is not running and holds no pending background task, is resumed in the same run → N/A — as above; blind state 1.
- [x] Logic: A worker whose thread waits with a pending background task is left alone → N/A — as above; blind state 2.
- [x] Logic: An interrupted worker that has not reported is resumed in the same run, even when the host still lists a background task → N/A — as above; blind state 3.
- [x] Logic: A worker whose thread waits on a person's answer is left alone → N/A — as above; blind state 4.
- [x] Logic: A worker whose thread is running is left alone → N/A — as above; blind state 5.
- [x] Logic: A thread that shows `running` with no pending background task and no new message or file change for 20 minutes counts as no run going → N/A — as above; the old 20-minute rule caught a hung turn, and this keeps it on T3 Code.
- [x] Logic: On T3 Code the resume is `t3_thread_send` with `mode: "auto"` and the handover note path → N/A — as above; blind states 1 and 3. The tool's own text says `mode:'auto'` "starts an idle thread, steers a running turn, or queues".
- [x] Logic: A resumed worker that still has no run going and no new message or write at the next coordinator run is cancelled and replaced by a fresh worker in the same worktree → N/A — as above; blind state 6.
- [x] Logic: A host that shows no run state keeps the 20-minute stall rule → N/A — as above; blind state 7.
- [x] Logic: The changed text and tests name no project → N/A — a review of text, not a test: `pr-text` passes and a search of the diff finds no project name.
- [x] Logic: Every test that names an edited file passes, with `tests/test_skill_links.py` and biome on `.agents/skills` → N/A — a run of existing tests, recorded in Verification.
- [x] Logic: The closing `challenge` prints "Independent review by codex at <head>: clean" → N/A — a review run, recorded in Verification.
- [x] Logic: `check --base origin/develop --plan-stage Complete` prints "build checks passed" → N/A — a gate run, recorded in Verification.
- [x] Logic: `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every hook it measures → N/A — a measured run on an installed project, recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on 27ebf6fef (the branch point): 7 gates pass, exit 0.
Execution: one builder (this thread) writes the failing test, then the rule text; one second reader checks this plan against the issue and brief; one Writing Great Skills Reader reads the changed text and answers the thread states blind. Each code-defect review runs through `challenge`: one first round, then one closing round on the delta.

## Risks + recovery

A wrong reading of the host fields resumes a worker that still runs. Recovery: the tool's own text says `t3_thread_send` with `mode:'auto'` "starts an idle thread, steers a running turn, or queues", so a wrong resume adds one message and no second worker; only a turn that shows `running` with no change for 20 minutes gets `mode: "restart"`; revert the rule commit to restore the 20-minute rule.

## ux_reference

N/A — no screen changes; skill text only.

## Verification

Result: Passed
Evidence: `tests/test_trello_coordinator.py::test_every_host_that_starts_workers_says_how_to_read_their_run_state` failed at c9ccfa0a1 (3 host sections with no `- Run state =` line) and passes after the rule text. Tests that name the edited files: `tests/test_trello_coordinator.py` and `tests/test_skill_links.py` 58 pass; the 5 coordinator cases of `tests/test_scaffold_replay.py` pass; an earlier run of all three files passed 115. Biome on `.agents/skills` is the `shipped-format` gate, which passed in `check --quick --plan-stage Ready`. A search of the diff finds no project name. The end checks (closing `challenge`, Complete and hook work) run together on the final head; their lines are in the PR body. The Writing Great Skills Reader (fresh Opus, only `run.md` and `hosts.md`, 2026-12-12) gave the expected action in all seven states; in state 4 it found that `run.md` said "No run going → stalled now" while `hosts.md` said a worker waiting on a person is not stalled, so `run.md` now names that case. It also found 9 unclear points, each repaired or declined: the old "should end" sentence now applies only to hosts with no run state; the resume message is given word for word; "write" became "file change"; a hung `running` thread counts as no run going after 20 minutes; any `taskId` a send returns is recorded; Claude Code's line says "a new session"; T3 Code names how a fresh worker reuses the worktree. Declined: a resumed worker that posts one message each run is not escalated, as a message is an answer by the issue's words; Claude Code's cancel tool is outside this change. The first `challenge` round, on 87fa2b9d8, found 4 points, each fixed: the run-state rule now runs each run for each worker in `handover.md`, not only for `idle` cards; a hung `running` thread is resumed with `mode: "restart"`, which stops the hung turn; the owner notice for a worker waiting on a person is removed, as the issue only asks to leave it alone; `t3_thread_list` is the one lookup, as it alone shows `waitingForInput`. The closing round, on da9a88fed, found 2 points: a hung `running` turn with a pending task could be restarted, now fixed so a pending task wins over 20 minutes of silence, as in the old rule; one is declined below.
Review declined: .agents/skills/trello-coordinator/references/run.md:55 .agents/skills/trello-coordinator/references/run.md:8 .agents/skills/trello-coordinator/references/run.md:31 the `mergedInDoing` follow-up reaches a worker before the run-state check :: that send queues for a worker waiting on a person and starts an interrupted one, which is a resume, so the result does not change. Blind states for the reader, each a worker on T3 Code with no report since its last brief, and the expected action: 1 `status: completed`, no pending task → resume now with the handover note; 2 `status: waiting`, one pending command task → leave alone; 3 `status: interrupted`, one task still listed → resume now; 4 `waitingForInput: true` → leave alone, it waits on a person; 5 `status: running` → leave alone; 6 resumed in the last run, now `completed` with no new message or write → cancel the newest task id, then a fresh worker in the same worktree; 7 an unattended Claude Code coordinator, no writes for 25 minutes and no run of its own → stalled by the 20-minute rule.
E2E: N/A — no user journey; the change is coordinator skill text.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — no AI or paid-media call is added.
Retro: the escaped bug (a worker idle 18 minutes) → `tests/test_trello_coordinator.py::test_every_host_that_starts_workers_says_how_to_read_their_run_state` at the test gate, which failed on the base; the rule text that `run.md` and `hosts.md` disagreed on for a worker waiting on a person → a step: the Writing Great Skills Reader answers thread states blind before the review; the plan check refused rows that named a command instead of a test → None — the plan check caught it before the build; a shell edit of the plan's non-ASCII text → None — the working-style rule already names it and the text stayed valid UTF-8; T3 server restarts stopped three background test runs → None — a host event; the runs were repeated.

Delivery target: Merge
Delivery: Pending — required remote proof.
