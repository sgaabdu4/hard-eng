# Name the files behind hook-work count differences

Status: Ready

## Outcome + scope

Show which paths explain a file-open count difference between the selected runs. Keep the existing counts and verdict rules.
Journeys: N/A — local command output.

## Sources + coverage

Sources: [#1526](https://github.com/sgaabdu4/hard-eng/issues/1526) read in full.
Reviewer: N/A — one short issue.
Deliverables: None.

- File-open differences: In scope — The count table names paths and both counts for base versus control and for additional opens on head.

## Repository context

Owners: `hook_work.py` counts audit events, selects minimum counts and prints the result. `tests/test_hook_work.py` runs the fixture hooks.
Same cause: #1526 reports repeated differences with no path evidence. The earlier noise work in `features/hook-work-noise/PLAN.md` tightened the verdict but left this output gap. Only the root hook-work command prints these verdicts.
Single source: Keep the event count and path record in the same audit branch. Use the existing minimum file-open count to select each path record.

## Decisions + authorization

Blockers: None
Authority: Local plan, code, tests and commits. Delivery remains with the maintainer.

## Acceptance + steps

- [ ] Regression: The count table names paths and both counts for base versus control and for additional opens on head. → `tests/test_hook_work.py::test_one_more_of_a_counted_kind_gives_no_and_raises_its_own_row` and a control fixture. Check the lowest runs, prefix removal, sort order and 20-path limit.
- [ ] Logic: Matching totals keep the output unchanged. Path recording preserves all counters. → `tests/test_hook_work.py::test_a_tree_against_its_own_copy_does_no_more_work` and `tests/test_hook_work.py::test_path_recording_preserves_counts`.
- [ ] Logic: The real pre-push measurement supplies path evidence if its lowest file-open counts differ. → `uv run python hook_work.py --base origin/develop --entry pre-push`.

## Baseline + execution

Result: Passed
Evidence: The starting tree matches `origin/develop`, whose [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50477317821) passed.
Execution: Commit “Plan: name the files behind hook-work count differences” alone. Run the regression red, then “Show file-open differences in hook work” with the fix and tests. Finish with “Plan: record hook-work file-open verification”.

## Risks + recovery

Use the existing counter write. Check the measured counts with recording enabled and disabled.

## ux_reference

N/A — command-line diagnostics.

## Verification

Result: Pending
Evidence: Run the focused test file, the real pre-push comparison and the rest shard locally.
E2E: N/A — no application journey.
Real service: N/A — measurement uses an offline case.
AI calls: N/A — no AI calls.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
