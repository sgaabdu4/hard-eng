# Each worktree's commands meet its own guards

Status: Ready

## Outcome + scope

A command that runs in worktree B is judged by B's own guard code as well as by the session checkout's guard. The session checkout's guard runs first, as today. When it allows the command and the command's folder is another worktree of the same repository, the guard runs B's `.hooks/polling.py` in the same process, with only B's modules loaded, and B's answer is the answer. The command's folder is the payload's folder, or the folder that a leading `cd <folder>` names, because a session's shell folder resets after each call. When that folder is in the session checkout itself, nothing changes: the guard compares two strings it already holds and loads no new module. A guard of B that fails to load or run refuses the command and names the fault. The managed command, setup and the update do not change. Hook work reads counts head <= base on session, guard, Stop and pre-push. Non-goals: a command in the session checkout itself keeps that checkout's guard, so an old session checkout still runs old guards on its own folder (the issue's second seen case, a merge from the session checkout); Stop and session hooks, and the previews and failures tool hooks, keep running the checkout's own code; a folder named only by `git -C` or a later `cd` is not followed; Codex has no tool hook command and keeps its rules file; a session checkout without this change hands nothing over.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #992 with its comment of 8 Dec 2026, read in full; the coordinator's brief of 13 Dec 2026 on #992, read in full; the coordinator's go of 14 Dec 2026 with its two conditions, read in full; the coordinator's note of 15 Dec 2026, read in full; the coordinator's design ruling and gap rulings of 15 Dec 2026, read in full; the `fix/guards-current` plan's #992 rows and its guard tests, read in full
Reviewer: second reader started by the coordinator at the plan commit 64cdf91ab, round 1 on 15 Dec: 13 gaps. Gap 1 changed the design to the worktree's own guard, run in the same process. Gaps 2 to 7 fall away with it: no session or update step (2), no link to keep current (3), the worktree's own files are what runs, so no key can name the wrong files (4), no cache to share between bases (5), no pointer to move during a call (6) and no pruning (7). Gap 11 falls away because the managed command and setup do not change. Repaired: gap 8 (a failing worktree guard refuses), gap 9 and 10 (hook work row with its pass rule and stop step), gap 12 (the old branch's guard tests, each reused, replaced or dropped below) and gap 13 (yes forms, condition rows, order of steps and reports). Round 2 runs on this change.
Deliverables: None

- Issue #992 Reproduction, from an old session, in a worktree on the new base, command X goes through: In scope — From an old session checkout, a command in a newer worktree is refused when that worktree's guard refuses it
- The coordinator's ruling of 15 Dec and reader gap 1, a command in worktree B is judged by B's guard code; one old session and two target worktrees with different rules each get their own answer: In scope — Two worktrees with different guards each give their own answer to the same command from one session
- The coordinator's ruling of 15 Dec, when the folder is the session checkout itself nothing changes: In scope — A command in the session checkout runs only that checkout's guard and loads no new module
- Reader gap 8 and the coordinator's ruling, a guard that fails to load must refuse, never allow: In scope — A worktree guard that fails to load or run refuses the command and names the fault
- Issue #992 Suggestion 3, the coordinator's brief, the note of 15 Dec and reader gaps 9 and 10, zero added session and guard work: In scope — Hook work reads counts head <= base for session, guard, Stop and pre-push, and the hand-over to another worktree is timed
- Issue #992 Suggestions 1 and 2, a per-revision cache of the base branch's `.hooks` that the managed command runs: Proposal — replaced by the worktree's own guard, as the coordinator ruled on 15 Dec. Compared: the cache also covered the session checkout's own folder, but it needed an update step, a link per checkout, base pointers and pruning, which held reader gaps 2 to 7; the worktree's guard needs none of them and adds work only to a command in another worktree. The cost is that a command in the session checkout itself keeps that checkout's guard, so the issue's second seen case, a merge run from an old session checkout, is not fixed here; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Why the session checkout's guard still runs first: Proposal — so a new session never meets weaker rules than today in an old worktree, such as a task branch from before a merge-guard fix; B's guard runs only when the session's guard allows; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Which folders hand over: Proposal — only another worktree of the same repository, found by its Git folder, so a cloned project's `.hooks` never runs in the guard; the folder comes from the payload or a leading `cd <folder>`, and other forms are not followed; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- How B's guard runs: Proposal — the contract is B's `polling.py` script, JSON in and JSON out, which every revision keeps, including those from before `command_guard` existed; the session's hook modules leave the module table first and B's `.hooks` is the only hook folder on the search path, so one process holds one revision; B's guard finds B's files from its own path; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- A worktree guard that cannot load, for example with conflict markers in B's `.hooks` during a rebase: Proposal — it refuses, as the coordinator ruled on 15 Dec, and the refusal says to repair B's `.hooks` with file edits, which no guard reads; the session's own guard has already run on that command; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The coordinator's go of 14 Dec, condition 1, rebase the plan onto origin/develop: Proposal — met: the branch sits on origin/develop 65daf874d, and the push rebases again onto the newest develop; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The coordinator's go of 14 Dec, condition 2, a main-based and a develop-based checkout must not evict each other's cache: Proposal — met by the design: there is no cache, so a main-based and a develop-based worktree each run their own guards and nothing can be evicted; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- The `fix/guards-current` branch's built #992 fix (a copy with a detached look, a record and a Stop hand-over): Proposal — not carried over; its guard tests are accounted for: reused as cases here are `test_an_old_checkout_runs_the_newer_guard`, `test_a_current_checkout_keeps_its_own_guard`, `test_a_current_checkout_loads_no_guard_copy_module`, `test_a_guard_call_from_the_copy_searches_only_the_copy_s_folder` and `test_the_entry_calls_a_copy_s_respond_in_the_shape_newer_copies_take`; replaced are `test_a_missing_or_broken_copy_runs_the_own_guard` and `test_every_fault_of_a_copy_ends_with_the_checkout_s_own_hook`, because a failing guard now refuses; dropped are its copy placement, pruning, marker, record, lock, look and Stop tests, which test parts this design does not have, and its `tests/test_polling.py` speed tests, which are not #992; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Issue #992 comment of 8 Dec, item 2, the Stop hook judged the session checkout, not the helper's worktree: Proposal — out of this change: Stop and session hooks keep running the checkout's own code, since they judge that checkout's own files; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/command_guard.py` (`decision` marks a command whose folder is not the session checkout, with two string compares it can make from values it holds; `respond` hands over after the session's guard allows) calls a new `.hooks/worktree_guard.py`, loaded only for such a command, which finds the worktree, checks it shares the repository's Git folder, and runs its `polling.py` in the same process.
Same cause: the managed guard commands name `$CLAUDE_PROJECT_DIR/.hooks` (Antigravity: the hook folder's top folder), so the session's checkout alone decides which guard runs, whatever worktree the command acts in. The old form, removed in f776d49b1, read the hook process's own folder through Git, which is the session's folder too, and started a Git process on every call. Searched `TOOL_COMMAND`, `POLL_COMMAND`, `AGY_POLL_COMMAND`, `parents[1]` and `__file__` in `.hooks`.
Single source: the worktree's rules → that worktree's `.hooks/polling.py`; the repository → the shared Git folder.

## Decisions + authorization

Blockers: None
Handoff: Ready
Authority: The coordinator gave the go on #992 on 14 Dec 2026, the go to build on 15 Dec 2026 after #1310 was pushed and merged (develop 65daf874d), and the design ruling of 15 Dec 2026 that this plan follows; condition 1 is met and condition 2 has no cache to apply to; the PR is not merged here.
Hosts: Claude Code and Antigravity run the managed tool hooks; Codex has none.

## Acceptance + steps

- [ ] From an old session checkout, a command in a newer worktree is refused when that worktree's guard refuses it, for a payload folder and for a leading `cd <folder>` → `tests/test_worktree_guards.py::test_an_old_session_meets_a_newer_worktree_s_guard`, in `.hooks/command_guard.py` and `.hooks/worktree_guard.py`, run through the managed command
- [ ] Two worktrees with different guards each give their own answer to the same command from one session → `tests/test_worktree_guards.py::test_two_worktrees_each_give_their_own_answer`
- [ ] A command in the session checkout runs only that checkout's guard and loads no new module → `tests/test_worktree_guards.py::test_a_command_in_the_session_checkout_loads_no_hand_over`
- [ ] A new session keeps its own refusals in an older worktree → `tests/test_worktree_guards.py::test_a_new_session_keeps_its_refusals_in_an_old_worktree`
- [ ] Only worktrees of the same repository hand over; a cloned project's `.hooks` never runs → `tests/test_worktree_guards.py::test_a_folder_of_another_repository_runs_no_code`
- [ ] B's guard runs with only B's modules loaded, through the script contract that older revisions keep → `tests/test_worktree_guards.py::test_the_worktree_guard_loads_only_its_own_modules`
- [ ] A worktree guard that fails to load or run refuses the command and names the fault → `tests/test_worktree_guards.py::test_a_broken_worktree_guard_refuses`
- [ ] Hook work reads counts head <= base for session, guard, Stop and pre-push, and the hand-over to another worktree is timed → N/A — `hook_work.py --base origin/develop` on the installed case; its guard entry runs `polling.py`, which is the Python part of the managed command, and the managed command does not change; plus two forced timed runs of a cross-worktree call, compiled and not; if any entry reads "no", the build stops and reports the counts
- [ ] Regression: an old session checkout's guard lets through a command in a newer worktree that the worktree's guard refuses → `tests/test_worktree_guards.py::test_an_old_session_meets_a_newer_worktree_s_guard`, fixed in `.hooks/command_guard.py`

## Baseline + execution

Result: Pending
Evidence: Pending — the failing tests first, each failing by assertion at the parent commit: one session checkout and two worktrees of one repository, whose guards differ, run through the managed command.
Execution: one builder on `fix/newest-guards` from origin/develop 65daf874d in the reused checkout. Order: reader round 2 on this plan; the failing tests; the fix; hook work and the forced timed runs (stop and report the counts on any "no"); Complete; challenge; `pr-text`; push; the PR into develop with `Closes #992`. Reports to the coordinator: at each plan commit and at the PR. The coordinator merges it.

## Risks + recovery

- A worktree whose `.hooks` cannot load refuses every Bash command in it. Recovery: repair its `.hooks` with file edits, or run the command from another folder.
- A worktree with no compiled hook files compiles them on its first guard call, which is slower once. Recovery: none needed; Python writes them on that call where it can.
- The session checkout's own guard failing exits through the command's `|| true`, as today. Recovery: unchanged.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — hook behavior, proved by the tests above through the managed command.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
