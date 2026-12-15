# Guards never older than the base branch

Status: Ready

## Outcome + scope

A session whose checkout holds an older Hard Eng than its base branch runs the base branch's guards. The update that session start already runs in the background fetches the base; when the base holds a different Hard Eng revision and the checkout's branch did not change its own `.hooks`, it places that revision's `.hooks` once in an unchanging revision folder in the shared Git folder, compiled, points that base's pointer at it, and links the checkout's `.hard-eng/guards` to the base's pointer. The managed guard command runs the cached `polling.py` when the link holds one, and passes the project folder, so the guard judges the checkout and not the cache. A command gets the guards of its session checkout's base branch, and the guard judges the payload's folder. The session, stop, pre-push and guard hooks do no new work: hook work reads counts head <= base on every entry. Non-goals: Stop and session hooks, and the previews and failures tool hooks, keep running the checkout's own code; Codex has no tool hook command and keeps its rules file; a checkout from before this change keeps its old command until it holds this change; a checkout with no installed source marker, such as Hard Eng's own repository, never starts the update, so its cache never fills.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #992 with its comment of 8 Dec 2026, read in full; the coordinator's brief of 13 Dec 2026 on #992, read in full; the coordinator's go of 14 Dec 2026 with its two conditions, read in full; the coordinator's note of 15 Dec 2026, read in full; the `fix/guards-current` plan's #992 rows, read in full
Reviewer: second reader started by the coordinator at this plan's first commit; its list is pending.
Deliverables: None

- Issue #992 Reproduction, a session in an old checkout runs the old guard and command X goes through: In scope — A session in a checkout older than its base branch refuses a command that only the base branch's guard refuses
- Issue #992 Suggestion 1, place the newer revision's `.hooks` in a per-revision cache folder once per revision: In scope — The base branch's newer `.hooks` is placed once per revision in a shared cache folder, compiled
- Issue #992 Suggestion 2, the managed hook command runs the cache copy when it is newer: In scope — The managed guard command runs the cached guard when the checkout's link holds one, and the checkout's own guard otherwise
- Issue #992 Suggestion 3, the coordinator's brief and the note of 15 Dec, keep each guard call as fast as today with zero added session and guard work: In scope — Hook work reads counts head <= base for session, stop, pre-push and guard, and the guard command takes no longer than today in forced timed runs
- The coordinator's go of 14 Dec, condition 1, rebase the plan onto origin/develop: In scope — The branch sits on origin/develop 65daf874d
- The coordinator's go of 14 Dec, condition 2, a main-based and a develop-based checkout must not evict each other's cache: In scope — Two bases keep both cached revisions, and a checkout's link follows its base to a newer revision
- The `fix/guards-current` branch's built #992 fix (a copy with a detached look, a record and a Stop hand-over): Proposal — not carried over: it is 2,222 lines over 28 files and over 1,000 develop commits behind, and it also routes the Stop hook, which this plan keeps out of scope; this plan's tests cover its guard case; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Issue #992 comment of 8 Dec, item 2, the Stop hook judged the session checkout, not the helper's worktree: Proposal — out of this change: Stop and session hooks keep running the checkout's own code, since they judge that checkout's own files; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Where the cache work runs: Proposal — the cache is placed by the background update that session start already starts, right after its fetch of the base, so no hook waits on it and no measured hook entry does new work; when the base's revision equals the checkout's, that step loads no new module and starts no process; hook work's session entry runs with no source marker, so it never starts the update, and the cache step is measured with forced timed runs of the update instead; the first guard calls of a session can run before it ends and use the checkout's own guard; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- When the base branch counts as newer: Proposal — the base's `.hooks/hard-eng-source.json` revision differs from the checkout's, and the checkout's `.hooks` matches its merge base with the base branch, so a branch that changed its own hooks, such as the update branch, keeps them; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- How the guard finds the project: Proposal — the managed command passes the project folder as the script's argument, and the guard uses it in place of its own path only where it reads that path today, so a cached guard judges the checkout and a bare run still judges its own checkout; the shell picks the script with a file test and starts no process;
- Which hooks use the cache: Proposal — only the guard (`polling.py`); the previews hook has no rules that change, and the failures hook writes its counts beside its own file, so both keep the checkout's own script; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Cache layout and old folders: Proposal — each revision gets one folder that never changes once placed, built in a temporary folder and renamed into place; each base branch has one pointer to its revision; a checkout's link names its base's pointer, so it follows that base to a newer revision with no new session start; placing a revision removes only the revision folders that no base pointer names, so a main-based and a develop-based checkout never evict each other; the update's base is one per repository today (`update_base` reads the shipping base committed on `origin/<default>`, `.hooks/update_runner.py:470`), so two bases appear when that committed base moves; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/update_runner.py` (`build_update`, after `fetch_base`; the file holds 998 of 1,000 lines, so the call adds at most two) calls a new `.hooks/guard_cache.py` that owns the revision folders, the base pointers and the link; `.hooks/agent_hooks.py` (`POLL_COMMAND`, the old-command list that setup replaces) and `.hooks/settings_merge.py` (`AGY_POLL_COMMAND`) own the managed guard commands; `.hooks/command_guard.py` owns the guard's project folder.
Same cause: the managed guard commands name `$CLAUDE_PROJECT_DIR/.hooks` (Antigravity: the checkout's top folder), so the session's checkout alone decides which guard runs, and nothing reads the newer revision that the base branch holds. Searched `TOOL_COMMAND`, `POLL_COMMAND`, `AGY_POLL_COMMAND`, `start_update`, `update_base` and `parents[1]` in `.hooks`.
Single source: the cached revision → the base branch's `.hooks/hard-eng-source.json`; the base → `update_base`; the guard command form → `POLL_COMMAND`.

## Decisions + authorization

Blockers: None
Handoff: Ready
Authority: The coordinator gave the go on this design on 14 Dec 2026 with two conditions, both met above, and the go to build on 15 Dec 2026; the PR is not merged here.
Hosts: Claude Code and Antigravity run the managed tool hooks; Codex has none.

## Acceptance + steps

- [ ] A session in a checkout older than its base branch refuses a command that only the base branch's guard refuses → `tests/test_guard_cache.py::test_an_old_checkout_runs_the_base_branch_guard`, in `.hooks/guard_cache.py`, `.hooks/update_runner.py`, `.hooks/agent_hooks.py` and `.hooks/command_guard.py`
- [ ] Two bases keep both cached revisions, and a checkout's link follows its base to a newer revision → `tests/test_guard_cache.py::test_two_bases_keep_both_revisions_and_links_follow_their_base`, run through the update command with the committed shipping base moved between two updates
- [ ] The base branch's `.hooks` is placed once per revision, compiled, in a folder that never changes once placed → `tests/test_guard_cache.py::test_a_revision_is_placed_once_and_compiled`
- [ ] The managed guard command runs the cached guard when the checkout's link holds one, and the checkout's own guard otherwise → `tests/test_guard_cache.py::test_the_command_runs_the_checkouts_guard_without_a_cache`
- [ ] A branch that changed its own `.hooks`, and a checkout as new as its base, keep their own guards → `tests/test_guard_cache.py::test_a_branch_with_its_own_hooks_keeps_them`
- [ ] A cached guard judges the checkout, not the cache folder → `tests/test_guard_cache.py::test_a_cached_guard_reads_the_checkouts_shipping_policy`
- [ ] Setup replaces the old managed commands with the new form → `tests/test_agent_hooks.py::test_setup_removes_owned_routine_hooks_and_preserves_custom_hooks`
- [ ] Hook work reads counts head <= base for session, stop, pre-push and guard, the guard command takes no longer than today, and the update's cache step adds no time when the revisions are equal → N/A — measured with `hook_work.py --base origin/develop`, two forced timed runs of each guard command form and two forced timed runs of the update on each side, recorded in Verification
- [ ] Regression: an old checkout's guard lets through a command that the base branch's guard refuses → `tests/test_guard_cache.py::test_an_old_checkout_runs_the_base_branch_guard`, fixed in `.hooks/agent_hooks.py`

## Baseline + execution

Result: Pending
Evidence: Pending — the failing tests first, each failing by assertion at the parent commit: an installed fixture whose base branch's guard refuses a command that the checkout's guard allows, run through the update command and then the managed command; and the two-bases fixture, run through the update command.
Execution: one builder on `fix/newest-guards` from origin/develop 65daf874d in the reused checkout: the failing tests, then the fix; hook work and the forced timed runs; then the reviews; the PR into develop says `Closes #992` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A newer guard reads an older checkout's settings; a guard that fails exits through the command's `|| true`, as a failing checkout guard does today. Recovery: delete `.hard-eng/guards`, and the checkout's own guard runs.
- A checkout that pulls a newer Hard Eng than its base mid-session keeps the cached base guard until its next session start. Recovery: delete `.hard-eng/guards`.
- A guard call that starts while another checkout's update moves the base pointer can load modules from two revisions; it fails into `|| true` like any failing guard, and the next call reads one revision.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — hook behavior, proved by the tests above through the managed command.
Real service: N/A — the change calls no outside service; it reuses the update's existing fetch of the base branch.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
