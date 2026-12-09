# Review and scan faults, batch R1

Status: Draft
Hotfix: "fix all issues" — the person, standing request for the 2-day fault push, covering #940, #955, #1004, #1012 and #1014
Follow-up: None

## Outcome + scope

Five faults of the review step and the scans. After this work: a same-agent review of a big change is labelled with its model and counts for its own run only (#940); a clean review carries over a rebase only on a proven same patch and no changed PR file (#955); a reviewer that hangs with no output moves on as a quota failure (#1004); the JSON column Semgrep rule stops flagging reads of sign-in token claims and still flags a stored column read through a renamed function (#1012); bloat-audit resolves `@/` imports from the importing file's package (#1014). Non-goals: any change to the reviewer order, to the quota handling that exists, or to a file in `capture_fresh.TAKING_FILES`.
Journeys: N/A — no product user journey; these are agent tool commands and a gate scan.

## Sources + coverage

Sources: hard-eng issues #940 (with the maintainer comment of 2026-12-09), #955, #1004, #1012 and #1014, read in full; the task owner's message 1 (the brief) and message 2 (start with planning only), read in full
Reviewer: Pending
Deliverables: None

- #940 same-agent fallback on a big change is carried as clean with no label: In scope — a big change with a same-agent fallback is labelled with its model and never carried
- #940 maintainer item 1, reviewer order and quota handling stay: In scope — a test shows the reviewer order is unchanged
- #940 maintainer items 2 and 3, the label names the model in challenge, push and ship output; a big change's same-model result counts for its run only, and the next run tries the other agents first: In scope — label in `reviewed_by` and `announce`; no carry in `carry_to`, `clean_start` and `_settled_in_code`; a rerun at the same head ignores such a record
- #940 maintainer item 4, a small change keeps today's behaviour with the label: In scope — near-miss row
- #940 "Ship puts the same words in the PR body": Proposal — `ship` prints `shipping_note` and the PR text names the review through the skill text; the label sits in `shipping_note`, so no `ship_*` file changes (they are owned by branches in flight)
- #955 carry only on the same patch IDs and no changed PR file: In scope — develop already carries a blob-identical rebase over a disjoint base (`challenge_carry._base_carry_reason`) and plan-only commits; the work is the proven gap, if any (Execution)
- #955 near misses: a base commit touches a PR file, a patch changes in the rebase, a conflict was resolved: In scope — one red row each way
- #1004 hung reviewer out of quota counts as a quota failure and moves on, within a time limit: In scope — `challenge.review` and `failure_kind`
- #1004 never count a hung reviewer as clean: In scope — outcome stays `not done`
- #1012 rule keeps catching the real case after a rename, and stops flagging sign-in token claim reads: In scope — one `ruleid` and one `ok` row in the performance fixture
- #1014 `@/` resolves from the importing file's package root before the repo root: In scope — `bloat_audit._resolve_js_spec`
- Task owner's brief, work counts head against base inside the real `check` scopes: In scope — Verification
- Task owner's brief, size check before code: In scope — reported to the task owner with this plan

## Repository context

Owners: #940 `.hooks/challenge.py` (`reviewed_by`, `announce`, `shipping_note`), `.hooks/challenge_carry.py` (`carry_to`, `clean_start`, `_settled_in_code`), `.hooks/challenge_host.py` (`finished`, `shown`); #955 `.hooks/challenge_carry.py`; #1004 `.hooks/challenge.py` (`review`, `failure_kind`, `challenge`) and the runner `.hooks/process_group.py`; #1012 `.agents/skills/he/semgrep/performance.yaml` (the JSON column rule near line 11107) and `tests/fixtures/performance/schema.sql.txt`; #1014 `.hooks/bloat_audit.py` (`_resolve_js_spec`) and `tests/test_bloat_audit.py`. Every owner matches the brief; none is in the list of files held by branches in flight.
Same cause: `challenge_carry.py` also reads `tsconfig.json` aliases for its import check; it is a different job (it decides a carry) and stays.
Single source: the model name comes from the existing role profile (`role_config(reviewer, "reasoning", ...)`), not a new table.

## Decisions + authorization

Blockers: The second reader has not run: the task owner starts it on this plan ("I run the second reader on your plan; do not run one yourself."). The baseline test run waits for the task owner's go, since other builders are timing hooks.
Handoff: Clarification
Authority: Autonomous — the task owner's brief, "Hand back at about 60 commits if not done." and the standing rulings of 9 Dec in COMMON-BUILDER-RULES.md

## Acceptance + steps

- [ ] #940 a big change with a same-agent fallback is labelled with its model and not carried → test in `tests/test_challenge_host.py` or `tests/test_challenge.py`, red first
- [ ] #940 a small change keeps and carries its same-model result, labelled → near-miss test
- [ ] #940 a rerun at the same head tries the other agents first; the reviewer order is unchanged → test
- [ ] #955 the proven gap carries; each near miss opens a review → tests in `tests/test_challenge_carry.py`
- [ ] #1004 a reviewer with no output past the limit is a quota failure, the next reviewer runs, and the result is never clean; a reviewer that prints and is slow is not cut → tests with fake reviewer binaries
- [ ] #1012 `->>` on a claim list taken from `auth.jwt()` passes; a stored column read through a `jsonb_*` function is flagged → one `ok` and one `ruleid` row
- [ ] #1014 `@/b` in `packages/app/src/a.ts` resolves to `packages/app/src/b.ts` through the nearest `tsconfig.json` paths entry, else the nearest `package.json` → test, red first
- [ ] Limits: the batch stays under 60 commits; hand back the rest at about 60
- [ ] No file in `capture_fresh.TAKING_FILES` changes → `git diff --name-only origin/develop` checked against that set; none of the owners above is in it
- [ ] Complete check: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Complete`, run once at the end
- [ ] Work counts, head against base, inside the real `check` scopes → Verification

## Baseline + execution

Result: Pending
Evidence: Base `origin/develop` at `386705e35`. No test has run yet; the task owner holds the run until other builders finish timing.
Execution: one builder; for each fix a failing test commit, then the fix commit. Estimate: #940 5 commits, #955 2 (or 0 if no gap shows), #1004 3, #1012 3, #1014 2, plus plan and record commits.

## Risks + recovery

#955: develop already carries most of this case, so the first step is a red test that fails on develop. If no case fails, the issue is reported as already built and no code changes. #1004: the runner reads the reviewer's output only when it ends, so a silence limit needs reading as it grows; which reviewer prints while it works is not measured yet. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool commands with no user journey
Real service: N/A — the change adds no call to an outside service; the tests start local stand-in programs for the reviewers
AI calls: N/A — no AI call is added
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
