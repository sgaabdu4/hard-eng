# Stable hook-work verdicts

Status: Complete

## Outcome + scope

Use the two base copies to estimate CPU noise while timing all sides. Share cached pre-push reads across both threads.
Journeys: N/A — local command and hook logic.

## Sources + coverage

Sources: [#1343](https://github.com/sgaabdu4/hard-eng/issues/1343) read in full; [#1364](https://github.com/sgaabdu4/hard-eng/issues/1364) read in full.
Reviewer: A second reader found missing worker ordering, scope coverage and a test of shared reads. It also flagged that the count verdict and CPU verdict must stay visible. The acceptance rows cover both results.
Deliverables: None.

- CPU noise: In scope — Identical hooks pass the CPU verdict and a planted rise fails.
- Count verdict: In scope — Counts retain their own verdict and one extra file open fails it.
- Pre-push cache: In scope — Both pre-push threads share one read per file and the worker starts and joins with all three scopes open.

## Repository context

Owners: `hook_work.py` measures timings and counts. `.hooks/push_text.py` owns the pre-push worker. `.hooks/project_files.py` owns record caching.
Same cause: [#1343](https://github.com/sgaabdu4/hard-eng/issues/1343) records false CPU refusals with the existing band. [#1364](https://github.com/sgaabdu4/hard-eng/issues/1364) traces duplicate opens to the pre-push worker and the text cache. The repository requires a failing test for each before repair.
Single source: Keep the CPU verdict in `hook_work.inside_band` and use `project_files.keep` for the record cache fill. Check all callers of both functions.

## Decisions + authorization

Blockers: None
Authority: Local implementation, measurement and commits for #1343 and #1364. Delivery stays with the maintainer.

## Acceptance + steps

- [x] Regression: Identical hooks pass the CPU verdict and a planted rise fails. → `tests/test_hook_work_outcomes.py::test_recorded_identical_cpu_and_planted_rise` on `hook_work.py` and `AGENTS.override.md`. Per the task brief, run three live comparisons each for Stop, guard and session, two for pre-push, and one with a planted rise. Retain the default sample floors, report the smallest measured rise caught and record the run time.
- [x] Regression: Both pre-push threads share one read per file and the worker starts and joins with all three scopes open. → `tests/test_project_files.py::test_two_threads_read_one_kept_text_once` and `tests/test_commit_cap.py::test_pre_push_worker_shares_cached_records_until_join` on `.hooks/project_files.py` and `.hooks/push_text.py`. Run all four hook entries against develop and verify the file-open count in every counted pre-push run.
- [x] Logic: Counts retain their own verdict and one extra file open fails it. → `tests/test_hook_work.py::test_the_verdict_allows_no_extra_of_a_strict_counter`.
- [x] Logic: The source rule describes the same measured range as the verdict. → `tests/test_hook_work_outcomes.py::test_recorded_identical_cpu_and_planted_rise`, the rule reader, and both agent judge cases.

## Baseline + execution

Result: Passed
Evidence: The `hard-eng` and `canary` checks passed on `b9fca5b43`. The Draft check passed the secret checks locally. The first Draft check found a missing regression label in this plan. The corrected plan passed.
Execution: One builder writes and runs the red cases, then repairs each owner. Use `challenge` to review the branch after hook measurements.

## Risks + recovery

Keep the strict count limits. Pool the two base copies' readings. The CPU allowance spans the fastest and slowest possible best-of-sample result from that pool. Retain the timing data for any refusal.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: The two CPU cases and the two cache cases failed before their fixes. The hook-work suite passed 105 tests, the cache suite passed 91, and the rule reader test files passed 878. Seven CPU tests passed again after the timing collection cleanup. Static Ready, Ruff, Semgrep performance and the hot-path check passed. The rule Reader prompted a clearer formula. Both agent judge cases passed on that formula.

- Identical hooks at `b9fca5b43` passed all three comparisons each for Stop, guard and session, and both pre-push comparisons. The two pre-push bands were 794.941 ms and 512.443 ms. The largest rises in their timed passes were 383.6 ms and 138.7 ms, respectively.
- Replay of 17 unchanged comparisons passed 14 with the old band and all 17 with the new one. The two recorded regression cases also rejected added CPU of 1.35 ms and 1.27 ms, respectively.
- A guard scratch commit raised CPU by 8.2 ms against a 7.788 ms band. The CPU verdict failed with equal work counts. This was the smallest rise caught in two live scratch comparisons.
- The changed hooks passed both verdicts for Stop, guard, session and pre-push. Each ran with `uv run python hook_work.py --base origin/develop` and its own entry. Stop added 13 calls within a spread of 16. Pre-push added 50 calls within a spread of 99. Strict counts were equal in all four. A separate pre-push recording showed exactly 3,595 file opens in each of 15 counted runs across base, head and control.
- Both timed passes, the 3 or 40 samples per pass, and the 5 counted runs per side kept their defaults. The changed runs took 18m 33s for Stop, 2m 30s for guard, 7m 38s for session and 57m 26s for pre-push. The two unchanged pre-push runs took 57m 39s and 57m 43s.
E2E: N/A — no application journey. Run the real hook commands for runtime proof.
Real service: N/A — the hook measurement uses a local fixture.
AI calls: N/A — no change to application AI calls.
Retro: The tests above cover the false CPU verdict and the cache race. The outcome suite holds the replay from the first test commit to satisfy the file limit and keep its red-first proof. The rule cases used the recorded tool output after the harness omitted a successful Read. The 54 verdict and outcome tests passed after review found and removed an unreachable CPU fallback. The type gate caught missing override annotations on the thread test.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
