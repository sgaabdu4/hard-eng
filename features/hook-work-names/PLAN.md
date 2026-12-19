# Name the files behind hook-work count differences

Status: Ready

## Outcome + scope

Show which paths explain a file-open count difference between the selected runs. Limit memory sampling to watched sessions and count its reads and scans separately. Keep other file opens strict.
Journeys: N/A — local command output.

## Sources + coverage

Sources: [#1526](https://github.com/sgaabdu4/hard-eng/issues/1526) read in full.
Reviewer: A second reader confirmed the recording preserves counts and flagged control counts, private prefixes, generated names, overflow totals and coverage for child processes and exec.
Deliverables: None.

- File-open differences: In scope — The count table names paths and both counts for base versus control and for additional opens on head.
- Count instability: In scope — The real pre-push comparisons identify which paths account for the file-open gap and how many opens remain outside that group.

## Repository context

Owners: `hook_work.py` counts audit events, selects minimum counts and prints the result. `tests/test_hook_work.py` runs the fixture hooks. `.hooks/gate_memory.py` owns Linux gate memory sampling.
Same cause: #1526 reports repeated differences with no path evidence. The earlier noise work in `features/hook-work-noise/PLAN.md` tightened the verdict but left this output gap. Only the root hook-work command prints these verdicts.
Single source: Keep the event count and path record in the same audit branch. Use the existing minimum file-open count to select each path record.

## Decisions + authorization

Blockers: None
Authority: Local plan, code, tests and commits. Delivery remains with the maintainer.

## Acceptance + steps

- [x] Regression: The count table names paths and both counts for base versus control and for additional opens on head. → `tests/test_hook_work.py::test_one_more_of_a_counted_kind_gives_no_and_raises_its_own_row` and `tests/test_hook_work_outcomes.py::test_base_disagreement_explains_only_the_lowest_runs`.
- [x] Logic: Matching totals keep the output unchanged. Path recording preserves all counters. → `tests/test_hook_work.py::test_a_tree_against_its_own_copy_does_no_more_work` and `tests/test_hook_work.py::test_the_control_names_a_temp_path_without_changing_counts`.
- [ ] Logic: The real pre-push comparisons identify which paths account for the file-open gap and how many opens remain outside that group. → `own-pre-push.log` and `one-refusal-paths.log`, with complete selected counts from the same runs.
- [ ] Regression: The head path list shows paths above both base copies with all three counts. Known generated names are grouped, aggregate counts cover omitted paths and the display masks the checkout and home prefixes. → Red CLI fixtures in `tests/test_hook_work_names.py`.
- [ ] Logic: Selected counts account for named opens before and after an exec and in child processes. Absolute clone paths compare across clones. → Red CLI fixtures in `tests/test_hook_work_names.py`.
- [ ] Regression: One sampler scan reads each of K wanted processes once among N listed processes and keeps resident totals. → Red fixture in `tests/test_gate_memory.py` with one wanted session and three unrelated processes, exit and refusal cases, and a real Linux process filesystem comparison.
- [ ] Regression: The counter reports raw sampler reads and scans separately. The strict file-open row counts a read of the same `stat` path outside the sampler. → Red counter fixtures in `tests/test_hook_work_names.py`.
- [ ] Logic: The repaired pre-push entry gives a verdict with equal file-open counts in five real comparisons of the same hook tree. → Run `hook_work.py --entry pre-push` in the agreed quiet window.
- [ ] Logic: A hook with one additional open still gives a negative count verdict in three real comparisons. → Run the same entry against a temporary positive-control hook change in the quiet window.

## Baseline + execution

Result: Passed
Evidence: The starting tree matches `origin/develop`, whose [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50477317821) passed.
Execution: Commit “Plan: name the files behind hook-work count differences” alone. Run the regression red, then “Show file-open differences in hook work”. Move the tree helpers unchanged before refining the path output. Confirm the cause before “Skip unrelated processes in gate memory samples”, then give sampler reads and scans their own rows. Finish with “Plan: record hook-work file-open verification”.

## Risks + recovery

Use the existing counter write. Check the measured counts with recording enabled and disabled.

## ux_reference

N/A — command-line diagnostics.

## Verification

Result: Pending
Evidence: Three diagnostic cases failed on the original output and the matching-count case passed. The focused files passed 104 tests. In `own-pre-push.log`, base/head/control selected 3,483/3,452/3,462 opens, including 735/704/714 numeric process-stat reads. All three selected runs had 2,748 other opens. The first two count rounds gave totals consistent with 1,185 to 1,398 process-stat reads and the same 2,748 other opens. The second real comparison and rest shard are pending.
E2E: N/A — no application journey.
Real service: N/A — measurement uses an offline case.
AI calls: N/A — no AI calls.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
