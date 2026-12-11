# Freshness judges releases at the merge base day, so one commit on one base gets one answer

Status: Complete

## Outcome + scope

A check with a base judges freshness at the commit time of the merge base of HEAD and that base, so one commit on one base gets one answer, and a release newer than the base does not block a PR. Holds keep today's date. The passing line names the merge base day it counted from. A check with no base, or with no merge base, keeps today's clock; so do the bump command, Bun and Poetry. Non-goals: the two-day wait, the bump command and the hold format.

## Sources + coverage

Sources: hard-eng issue #1147, read in full (it has no comments).
Reviewer: N/A — one source.
Deliverables: None

- Judge freshness against the commit date of the PR's merge base: In scope — A check with a base judges freshness at its merge base day and names that day
- Count only releases at least 2 days older than that date: In scope — A check with a base judges freshness at its merge base day and names that day
- A rerun of the same commit on the same base gives the same result: In scope — A check with a base judges freshness at its merge base day and names that day
- A new release blocks work only after the base branch moves past it: In scope — A check with a base judges freshness at its merge base day and names that day
- Holds keep working as now: In scope — A dated check keeps today's date for holds
- Bun and Poetry: Proposal — they keep today's clock; their own tools apply the release age with today's clock and take no date; yes — user, "DO NOT OVERENGINEER" (standing goal of this thread, 2026-12-10)

## Repository context

Owners: `freshness.validate_freshness` judges the report; `tool_setup.release_cutoff` floors a moment to its cutoff; `gate_runner.check` names the base; `gate_cache.freshness_plan` keys a kept uv verdict.
Same cause: the day floor in `release_cutoff` gave one answer per day; this gives one answer per base.
Single source: `freshness.judged_moment` gives the one dated moment to the verdict, the pub dry-run check and the cache key.
## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: make checks deterministic, so the same commit gets the same answer.

## Acceptance + steps

- [x] A check with a base judges freshness at its merge base day and names that day → `tests/test_freshness_cutoff.py::test_a_check_with_a_base_judges_freshness_at_its_merge_base_day`: failed before the fix (target 0.28.1, today's clock), passes after it; it also fails when `before_gates` does not name the base.
- [x] A dated check keeps today's date for holds → `tests/test_freshness_cutoff.py::test_a_dated_check_keeps_todays_date_for_holds`: failed before the fix, passes after it.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

A merge base older than its release dates lets a project trail its newest releases until the base moves; the first PR after the move does the bump as baseline repair. A hold names one version; when the dated target is an older release than today's, a hold on today's target no longer matches, and the check asks for the older release or a hold on it. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a gate's verdict date changes.

## Verification

Result: Passed
Evidence: The 41 test files that name freshness or the gate cache: 1,571 passed before the statement-count move; after it, `tests/test_freshness.py` and `tests/test_freshness_cutoff.py`: 64 passed.
E2E: N/A — a gate verdict, proved by tests of the step that `check` runs before its gates and of the verdict itself.
Real service: N/A — the tests use a recorded registry; no outside service is called.
AI calls: N/A — no AI call.
Retro: no repeat failure; a client PR failed freshness on a release newer than its base, which this removes.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
