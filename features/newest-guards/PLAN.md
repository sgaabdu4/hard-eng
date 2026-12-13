# Guards never older than the base branch

Status: Draft

## Outcome + scope

A session whose checkout holds an older Hard Eng than its base branch runs the base branch's guards. The update that session start already runs in the background fetches the base; when the base holds a newer Hard Eng revision and the checkout's branch did not change its own `.hooks`, it places that revision's `.hooks` once in a cache folder in the shared Git folder, compiled, and points the checkout's `.hard-eng/guards` link at it. The managed tool hook commands run the cached script when the link holds one, and pass the project folder, so the guard judges the checkout and not the cache. The session, stop, pre-push and guard hooks do no new work: hook work reads counts head <= base on every entry. Non-goals: Stop and session hooks keep running the checkout's own code; Codex has no tool hook command and keeps its rules file; a checkout from before this change keeps its old command until it holds this change.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #992 with its comment of 8 Dec 2026, read in full; the coordinator's brief of 13 Dec 2026 on #992, read in full
Reviewer: N/A — one source; the independent review runs on the build.
Deliverables: None

- Issue #992 Reproduction, a session in an old checkout runs the old guard and command X goes through: In scope — A session in a checkout older than its base branch refuses a command that only the base branch's guard refuses
- Issue #992 Suggestion 1, place the newer revision's `.hooks` in a per-revision cache folder once per revision: In scope — The base branch's newer `.hooks` is placed once per revision in a shared cache folder, compiled
- Issue #992 Suggestion 2, the managed hook command runs the cache copy when it is newer: In scope — The managed tool hook commands run the cached guard when the checkout's link holds one, and the checkout's own guard otherwise
- Issue #992 Suggestion 3 and the coordinator's brief, keep each guard call as fast as today: In scope — Hook work reads counts head <= base for session, stop, pre-push and guard, and the guard command takes no longer than today in forced timed runs
- Issue #992 comment of 8 Dec, item 2, the Stop hook judged the session checkout, not the helper's worktree: Proposal — out of this change: Stop and session hooks keep running the checkout's own code, since they judge that checkout's own files; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Where the cache work runs: Proposal — the cache is placed by the background update that session start already starts, right after its fetch of the base, so no hook waits on it and no measured hook entry does new work; the first guard calls of a session can run before it ends and use the checkout's own guard; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- When the base branch counts as newer: Proposal — the base's `.hooks/hard-eng-source.json` revision differs from the checkout's, and the checkout's `.hooks` matches its merge base with the base branch, so a branch that changed its own hooks, such as the update branch, keeps them; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- How the guard finds the project: Proposal — the managed command passes the project folder as the script's argument, and the guard uses it in place of its own path, so a cached guard judges the checkout; the shell picks the script with a file test and starts no process; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Old cache folders: Proposal — placing a new revision removes the older revision folders; a checkout whose link points at a removed folder runs its own guard until its next session start; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/update_runner.py` (`build_update`, after `fetch_base`) calls a new `.hooks/guard_cache.py` that owns the cache folder and the link; `.hooks/agent_hooks.py` (`TOOL_COMMAND`, the old-command list that setup replaces) and `.hooks/settings_merge.py` (`AGY_POLL_COMMAND`) own the managed commands; `.hooks/command_guard.py` owns the guard's project folder; `pyproject.toml` lists the new module as first-party.
Same cause: the managed tool hook commands name `$CLAUDE_PROJECT_DIR/.hooks` (Antigravity: the checkout's top folder), so the session's checkout alone decides which guard runs, and nothing reads the newer revision that the base branch holds. The same command form serves the polling, previews and failures scripts; all three take the new form. Searched `TOOL_COMMAND`, `POLL_COMMAND`, `AGY_POLL_COMMAND` and `parents[1]` in `.hooks`.
Single source: the cached revision → the base branch's `.hooks/hard-eng-source.json`; the command form → `TOOL_COMMAND`.

## Decisions + authorization

Blockers: the coordinator's go on this design before the build, as the brief of 13 Dec 2026 asks ("Report the plan before you build").
Handoff: Approval
Authority: The coordinator assigned #992 with a plan first and a report before the build (13 Dec 2026); the PR is not merged here.
Hosts: Claude Code and Antigravity run the managed tool hooks; Codex has none.

## Acceptance + steps

- [ ] A session in a checkout older than its base branch refuses a command that only the base branch's guard refuses → `tests/test_guard_cache.py::test_an_old_checkout_runs_the_base_branch_guard`, in `.hooks/guard_cache.py`, `.hooks/update_runner.py`, `.hooks/agent_hooks.py` and `.hooks/command_guard.py`
- [ ] The base branch's newer `.hooks` is placed once per revision in a shared cache folder, compiled → `tests/test_guard_cache.py::test_a_revision_is_placed_once_and_older_ones_removed`
- [ ] The managed tool hook commands run the cached guard when the checkout's link holds one, and the checkout's own guard otherwise → `tests/test_guard_cache.py::test_the_command_runs_the_checkouts_guard_without_a_cache`
- [ ] A branch that changed its own `.hooks`, and a checkout as new as its base, keep their own guards → `tests/test_guard_cache.py::test_a_branch_with_its_own_hooks_keeps_them`
- [ ] A cached guard judges the checkout, not the cache folder → `tests/test_guard_cache.py::test_a_cached_guard_reads_the_checkouts_shipping_policy`
- [ ] Setup replaces the old managed commands with the new form → `tests/test_agent_hooks.py::test_setup_removes_owned_routine_hooks_and_preserves_custom_hooks`
- [ ] Hook work reads counts head <= base for session, stop, pre-push and guard, and the guard command takes no longer than today in forced timed runs → N/A — measured with `hook_work.py --base origin/develop` and two forced timed runs of each command form, recorded in Verification
- [ ] Regression: an old checkout's guard lets through a command that the base branch's guard refuses → `tests/test_guard_cache.py::test_an_old_checkout_runs_the_base_branch_guard`, fixed in `.hooks/guard_cache.py`

## Baseline + execution

Result: Pending
Evidence: Pending — the failing test first: an installed fixture whose base branch's guard refuses a command that the checkout's guard allows, run through the managed command.
Execution: one builder on `fix/newest-guards` from origin/develop 9dc2d11b1 in the reused checkout: the failing test, then the fix; hook work and forced timed runs of the command; then the reviews; the PR into develop says `Closes #992` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A newer guard reads an older checkout's settings; a guard that fails exits through the command's `|| true`, as a failing checkout guard does today. Recovery: delete `.hard-eng/guards`, and the checkout's own guard runs.
- A checkout that pulls a newer Hard Eng than its base mid-session keeps the cached base guard until its next session start. Recovery: delete `.hard-eng/guards`.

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
