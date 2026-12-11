# Freshness judges releases at the merge base day, so one commit on one base gets one answer

Status: Complete

## Outcome + scope

A check with a base judges freshness at the commit time of the merge base of HEAD and that base, so one commit on one base gets one answer, and a release newer than the base does not block a PR. Today's clock judges first: a pass under it is a pass at any earlier moment, so it reads no merge base, starts no Git process and is the only pass the gate store keeps. Only a package stale under today's clock is judged again at the merge base, in the check's repository root. Holds keep today's date. The passing line names the merge base day only when that day decided. A check with no base, or with no merge base, keeps today's clock; so do the bump command, Bun and Poetry. Non-goals: the two-day wait, the bump command and the hold format.

## Sources + coverage

Sources: hard-eng issue #1147 (no comments), read in full
Reviewer: N/A — one source.
Deliverables: None

- Judge freshness against the commit date of the PR's merge base: In scope — A check with a base judges freshness at its merge base day and names that day
- Count only releases at least 2 days older than that date: In scope — A check with a base judges freshness at its merge base day and names that day
- A rerun of the same commit on the same base gives the same result: In scope — A check with a base judges freshness at its merge base day and names that day
- A new release blocks work only after the base branch moves past it: In scope — A check with a base judges freshness at its merge base day and names that day
- Holds keep working as now: In scope — A dated check keeps today's date for holds
- Bun and Poetry: Proposal — they keep today's clock; their own tools apply the release age with today's clock and take no date; yes — user, "DO NOT OVERENGINEER" (standing goal of this thread, 2026-12-10)

## Repository context

Owners: `freshness.validate_freshness` judges the report; `tool_setup.release_cutoff` floors a moment to its cutoff; `gate_runner.before_gates` names the base and the root; `gate_cache.settle` keeps a passing verdict.
Same cause: the day floor in `release_cutoff` gave one answer per day; this gives one answer per base.
Single source: `freshness.judged_moment` gives the one dated moment to the verdict and to the pub dry-run check.
## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: make checks deterministic, so the same commit gets the same answer.

Review declined: .hooks/freshness.py:53 the two Git starts of a push whose dependency is stale under today's clock :: they run only where develop refuses the push on that same stale package, so base and head do different work for different outcomes; they decide the merge base verdict that #1147 asks for, and a pass under today's clock starts none (`test_a_pass_under_todays_clock_starts_no_git_process`).
Review declined: .hooks/freshness.py:563 .hooks/freshness.py:532 .hooks/source_pins.py:38 the dated pass reads the report again and lists source pins again :: same path as the merge base decline above: it runs only for a package stale under today's clock and not excused by a waiting dependency, where develop fails the gate, so base and head do different work for different outcomes; one read would need a stored parse for a pass that runs at most once per gate.
Review declined: .hooks/gate_cache.py:189 name the cutoff day in a cached pass line :: the store now keeps only a pass under today's clock, which the key's day already fixes, and a pass that the merge base decided is never kept, so a hit replays the same day's answer as before this change.
Review declined: .hooks/freshness.py:581 .hooks/freshness.py:417 a Dart or Flutter package that both days judge runs `pub upgrade --dry-run` twice :: HE-HOT-PATH forbids the in-process cache that would share the answer (the performance gate refuses `functools.cache`), and the second run happens only for a package stale on both days, so the cost is one dry run on a path that ends in a failure or a dated wait.
Review declined: .hooks/freshness.py:590 the dated Dart and Flutter pass asks today's pub solver, so a transitive release after the merge base can change whether an older direct release resolves :: pub has no solver mode for a past date, the dated pass asked today's solver before this branch too, and the case needs a transitive release that changes resolution between the two days; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).

## Acceptance + steps

- [x] A check with a base judges freshness at its merge base day and names that day → `tests/test_freshness_cutoff.py::test_a_check_with_a_base_judges_freshness_at_its_merge_base_day`: failed before the fix (target 0.28.1, today's clock), passes after it; it also fails when `before_gates` does not name the base.
- [x] The merge base, not the base tip, sets the day → `tests/test_freshness_cutoff.py::test_a_check_with_a_base_judges_freshness_at_its_merge_base_day` with a base branch whose tip is dated a day after the merge base: passes; a probe change that read the tip's day made it fail (target 0.28.1).
- [x] A dated check keeps today's date for holds → `tests/test_freshness_cutoff.py::test_a_dated_check_keeps_todays_date_for_holds`: failed before the fix, passes after it.
- [x] A hold on today's target still passes a dated check → `tests/test_freshness_cutoff.py::test_a_dated_check_keeps_todays_date_for_holds` with a hold on 0.28.1: failed before this step, passes after it.
- [x] A pass under today's clock starts no Git process → `tests/test_freshness_cutoff.py::test_a_pass_under_todays_clock_starts_no_git_process`: failed before this step, passes after it.
- [x] A gate in a nested repository judges at the merge base of the check's root → `tests/test_freshness_cutoff.py::test_a_gate_in_a_nested_repository_judges_at_the_root_merge_base`: failed before this step (target 0.28.1), passes after it.
- [x] A pass that a waiting dependency decides today starts no Git process → `tests/test_freshness_cutoff.py::test_a_pass_that_a_waiting_dependency_decides_today_starts_no_git_process`: failed first (the merge base was read before the waiting rule), passes after it; the 1,652 tests in files that name freshness pass.
- [x] A pass that the merge base decided is not kept in the gate store → `tests/test_freshness_cutoff.py::test_a_pass_the_merge_base_decided_is_not_kept`: failed before this step, passes after it.
- [x] Hook work stays equal → N/A — a measurement, not a test: `hook_work.py --base origin/develop` on an installed project with local push checks and two freshness gates, final head 66cf9215f (run 13): pre-push, session and guard count no more calls, imports, file opens, process starts or regex compiles than base; pre-push and session CPU stay inside the control band; stop found nothing to check. The guard's one CPU line is 0.2 ms over the band, but the guard loads only `polling.py` and `command_guard.py`, which this branch does not change, so both sides run the same code. The 10-call pre-push difference moves between sides from run to run (base +10 in run 10, all equal in runs 11 and 13), so it is noise. Run 14, after the key refusal moved into `secret_text.py` (head e5e2f429d): pre-push, guard and stop pass; session counted 78 more calls than base against a noise of 38. A per-function count of the session (`hook_work.py` clones, 4 paired runs) found no function in `comments.py`, `freshness.py`, `plans.py` or `secret_text.py` with a different count, the same loaded modules on both sides, and head totals at or below base in all four runs (36,844, 36,812, 36,800, 36,831 against 36,848, 36,835, 36,804, 36,835); an earlier pass of the same script swung 3,500 calls toward one side and then the other, so the session total moves with state between runs, not with this change. Its push copies all stopped at the same step (exit 1), so no freshness gate ran there; the no-Git test above covers that path. An earlier head made 10 more pre-push calls (the base was named through `keep`) and about 10 more on each load of the module (an eager type alias); both are gone. Run 15, final head dcb4384f9 with the key scan back in the shared refusal list, the one pub solver run and the fixed tidy scratch: pre-push, session and guard count no more work than base (session calls +60 against a noise of 86; every other count equal), CPU stays inside the control band for all three, and stop found nothing to check. Run 16, head c53286602 after the round 7 fixes: pre-push and guard pass; session counted 75 more calls than base against a noise of 38, with CPU inside the band. A per-function count of the session (5 paired runs) found no function in a changed module with a different count; the whole difference sits in `process_group.py` (unchanged on this branch), whose count follows the number of processes on the machine, and the fifth pair is equal (36,732 on both sides). Runs 17 and 18, final head b8cc8dca0 after the round 9 and 10 fixes: every count is equal to base or inside its noise in both runs, and stop found nothing to check. In run 17 one pre-push CPU line is 4.4 ms over the band while head made 10 fewer calls than base; in run 18 pre-push is inside the band and one guard line is 0.1 ms over it with equal guard counts. The line that is over the band changes from run to run, so it is noise.

- [x] The gates reference states the merge base rule → N/A — an agent judge run, not a test: agent question case `freshness-merge-base` with `--judge`: PASS on Claude and on Codex; the Writing Great Skills Reader's points on the sentence were fixed first, and the file stays under the 36,000-byte reference limit (`tests/test_skill_links.py`).

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

A merge base older than its release dates lets a project trail its newest releases until the base moves; the first PR after the move does the bump as baseline repair. A local update push names the last pushed tip as its base, so a later push is judged at that commit's day, not at the branch point; CI judges at the PR base. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a gate's verdict date changes.

## Verification

Result: Passed
Evidence: After the review round 1 rework: the 42 test files that name freshness, the gate cache or `before_gates`: 1,632 passed. Semgrep with the performance rules and `p/python` on the three changed hook files: no finding.
E2E: N/A — a gate verdict, proved by tests of the step that `check` runs before its gates and of the verdict itself.
Real service: N/A — the tests use a recorded registry; no outside service is called.
AI calls: N/A — no AI call.
Retro: no repeat failure; a client PR failed freshness on a release newer than its base, which this removes.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
