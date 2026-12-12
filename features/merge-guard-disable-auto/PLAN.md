# The merge guard lets a plain auto-merge switch-off pass

Status: Ready

## Outcome + scope

One plain `gh pr merge <PR> --disable-auto`, with no other flag or word, passes the PreToolUse merge guard with no ship record, because it turns auto-merge off and merges nothing. `--admin`, `--auto` and `--disable-auto` beside any merge flag stay refused, and so does a chained command. Non-goals: the Codex rule file, whose prefix rule refuses every `gh pr merge` form; GitLab merges.
Journeys: N/A — Hard Eng has no app screens.

## Sources + coverage

Sources: issue #1237, read in full
Reviewer: N/A — one small source; the independent review runs on the build.
Deliverables: None

- Issue #1237 suggestion, one plain auto-merge switch-off passes: In scope — One plain `gh pr merge <PR> --disable-auto` passes the guard with no ship record
- Issue #1237 suggestion, keep --admin and --auto refused: In scope — `--disable-auto` beside a merge flag, a second PR word or a chained merge stays refused

## Repository context

Owners: `.hooks/merge_guard.py` (`merge_problem`, `REFUSED_FLAGS`).
Same cause: `merge_guard.REFUSED_FLAGS` held `--disable-auto` beside `--admin` and `--auto`, so the guard refused the switch-off that keeps a PR from merging without ship; the fix passes the one plain form before that check. Searched `disable-auto` and `REFUSED_FLAGS` in `.hooks` and `tests`; no other check names the flag.
Single source: the plain `gh pr merge` form → `merge_guard.merge_problem`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator named the fix and the branch (12 Dec 2026); the PR is not merged here.
Hosts: the guard runs in the Claude Code and Antigravity command hook.

## Acceptance + steps

- [ ] One plain `gh pr merge <PR> --disable-auto` passes the guard with no ship record → `tests/test_merge_refusal.py::test_turning_auto_merge_off_passes_with_no_ship_record`, in `.hooks/merge_guard.py`
- [ ] `--disable-auto` beside a merge flag, a second PR word or a chained merge stays refused → `tests/test_merge_refusal.py::test_auto_merge_off_beside_a_merge_word_stays_refused`
- [ ] Regression: the guard refuses `gh pr merge 12 --disable-auto` as "skips ship" → `tests/test_merge_refusal.py::test_turning_auto_merge_off_passes_with_no_ship_record`, fixed in `.hooks/merge_guard.py`

## Baseline + execution

Result: Passed
Evidence: on origin/develop c6239c58c the two pass cases failed (2 failed, 5 passed): the guard denied `gh pr merge 12 --disable-auto` and the PR URL form.
Execution: one builder on `fix/hotfix-develop-rules` from origin/develop in its own worktree, beside #1221: the failing test, then the fix, then the reviews; hook work keeps counts head <= base; the PR into develop says `Closes #1237` after `pr-text` passes, and the coordinator merges it.

## Risks + recovery

- A PR word that is not a number or URL, such as a branch name, also passes with `--disable-auto`; that form also merges nothing. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — a command guard rule, proved by the hook tests above.
Real service: N/A — no service is called.
AI calls: N/A — no AI or paid-media call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
