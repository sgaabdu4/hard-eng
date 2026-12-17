# Freshness repairs in one PR and the right PR

Status: Complete

## Outcome + scope

A failing freshness check names every pin that today's cutoff already reaches, and says to fix a pin in this PR when the branch added or moved it. It does not lower the freshness bar or widen the cutoff.
Journeys: N/A — the change is in the text and steps of a check; no screen or message journey changes.

## Sources + coverage

Sources: [Issue #1386](https://github.com/sgaabdu4/hard-eng/issues/1386) read in full; [Issue #1388](https://github.com/sgaabdu4/hard-eng/issues/1388) read in full; coordinator brief read in full.
Reviewer: A second reader read only the two issues, the brief and this plan and found 14 gaps. Fixed here: a test for a second move of the merge base, the bump before any failure, the local preview, other package caches, the flag name, per-tool proof of both forms, the narrower local-run row, the Real service reason, the brief's proof steps and the limit from a parallel branch. Left to the coordinator: the window is derived, not a fixed N, as Repository context explains.
Deliverables: None.

- One repair-sentence owner: In scope — Regression: each tool's repair sentence comes from one owner, dependency_bump.repair_step, and the bump reads both forms
- One test per form for each tool: In scope — Regression: a stale pin that the merge base lacks or pins at another version gets "in this PR"
- Compare with the merge base: In scope — Regression: a stale pin that the merge base lacks or pins at another version gets "in this PR"
- Mixed failure: In scope — Regression: a failure with both kinds names both steps, and the bump reads both
- Look-ahead pin on the merge base: In scope — Regression: a base pin that only today's cutoff reaches goes with the failing pins
- Real lock forms: In scope — Regression: the pin origin reads the named package's own version from real Bun and uv lock lines
- Look-ahead bump: In scope — Regression: a failing check moves every pin that today's cutoff reaches, and no release younger than that cutoff
- One package per merge: In scope — Regression: after the failing check's steps, a later move of the merge base flags none of the moved pins
- Bumps before the gate fails: In scope — The bump command moves every pin that today's cutoff reaches, with no base and no gate failure
- One cutoff for gate and bump: In scope — Regression: the gate's steps equal the bump's steps
- Package manager cache: In scope — Regression: a row that Bun's manifest cache hides is still found
- Local run of the gate on every package: In scope — `check --gate freshness` runs the named gate in every package, also with no changed file
- Local `bun outdated` with another cutoff: In scope — `check --gate freshness` runs the named gate in every package, also with no changed file
- CI ran the gate only for changed packages: In scope — `check --gate freshness` runs the named gate in every package, also with no changed file

## Repository context

Owners: `.hooks/freshness.py` owns the verdict and failure text. `.hooks/dependency_bump.py` owns the repair sentence and the pattern that reads it. `.hooks/lock_lines.py` owns lock entry reading. `.hooks/gate_runner.py` prepares each gate command. `.hooks/uv_freshness.py`, `.hooks/poetry_freshness.py`, `.hooks/deno_test_guards.py` and `.hooks/source_pins.py` build each tool's step.
Look-ahead window: the brief asks for a set number of days. The window runs from the merge base's UTC day to today's cutoff (`cutoff_moment(now)`: the start of today's UTC day minus two days). A longer window cannot install, because every repair command keeps the two-day wait (`--minimum-release-age=172800`, `--min-dep-age=P2D`, Poetry's two-day solver age). A shorter one leaves releases that the next base day flags. So the number is the days between the merge base's day and today, not a fixed count.
Live clock: Bun and Poetry judge on the live clock, not the merge-base day, so the look-ahead fix changes nothing for them; for a Bun project the only change is `--no-cache`. Each later run can still flag a release that has just turned two days old; only a lower bar would stop that.
Same cause: #1147 moved the cutoff to the merge-base day, but the failure step kept the merge-base targets, so each move of the base flagged the same or the next package again. The bump already judged today's cutoff, so the gate and the bump named different steps. Bun reads a manifest cache unless `--no-cache` is given. Other caches: the uv verdict cache already drops any pass that the merge base decided (`not_kept`); Dart, Deno and Poetry have no observed hidden row, so they are unchanged. A plain `bun outdated` run by hand without `--minimum-release-age` uses no cutoff; the local preview is `check --gate freshness`. Searched every caller of the repair sentence with `grep -rn "separate PR first"` in `.hooks`.
Single source: The repair sentence had six copies: `freshness.py`, `uv_freshness.py`, `poetry_freshness.py`, `deno_test_guards.py`, `source_pins.py` and the reader in `dependency_bump.py`. All now call `dependency_bump.repair_step`. The cutoff stays `freshness.cutoff_moment`, used by the gate, the bump and every registry lookup.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator's brief authorizes the fix and separate red test commits on one branch. The coordinator pushes and merges.

## Acceptance + steps

- [x] Regression: each tool's repair sentence comes from one owner, dependency_bump.repair_step, and the bump reads both forms. The choice between the forms is made once, in freshness.failure_text with base_pins; no other hook file writes either sentence. `tests/test_freshness_origin.py::test_each_tool_names_this_pr_for_a_pin_the_branch_added_or_moved` covers all builders in `.hooks/dependency_bump.py`, `.hooks/freshness.py`, `.hooks/lock_lines.py`, `.hooks/uv_freshness.py`, `.hooks/poetry_freshness.py`, `.hooks/deno_test_guards.py`, `.hooks/deno_setup.py` and `.hooks/source_pins.py`.
- [x] Regression: a stale pin that the merge base lacks or pins at another version gets "in this PR"; a pin the merge base holds gets "in a separate PR first (baseline repair)", for Bun, Dart, Deno, Poetry, uv and source pins. The sentence reads "Run <command> in this PR.", which is the issue's "fix it in this PR". `tests/test_freshness_origin.py::test_each_tool_names_this_pr_for_a_pin_the_branch_added_or_moved` runs each of the five lock tools three times (base holds the pin, base pins another version, base has no lock); `tests/test_freshness_origin.py::test_a_submodule_pin_on_the_merge_base_is_a_baseline_repair_and_a_moved_one_is_not` and `tests/test_freshness_origin.py::test_an_official_copy_pin_on_the_merge_base_is_a_baseline_repair_and_a_moved_one_is_not` cover source pins, in `.hooks/freshness.py`, `.hooks/lock_lines.py` and `.hooks/source_pins.py`.
- [x] Regression: a failure with both kinds names both steps, and the bump reads both. `tests/test_freshness_origin.py::test_a_mixed_failure_names_both_steps_and_the_bump_reads_both`, in `.hooks/freshness.py` and `.hooks/dependency_bump.py`.
- [x] Regression: a base pin that only today's cutoff reaches goes with the failing pins: in this PR when no failing pin is on the merge base, else in the baseline repair. `tests/test_freshness_lookahead.py::test_a_base_pin_due_only_by_todays_cutoff_goes_with_the_failing_pins`, in `.hooks/freshness.py`.
- [x] Regression: the pin origin reads the named package's own version from real Bun and uv lock lines, not a dependency's range, and matches Python names in their normal form. `tests/test_freshness_origin.py::test_real_lock_lines_give_the_pin_of_the_named_package`, in `.hooks/lock_lines.py` and `.hooks/freshness.py`.
- [x] Logic: A lock that Git does not track, such as an ignored `pubspec.lock`, keeps the baseline repair text, and a lock that the branch adds gives "in this PR". `tests/test_freshness_origin.py::test_an_untracked_lock_keeps_the_baseline_repair`.
- [x] Logic: With no named base, every pin keeps the baseline repair text. `tests/test_freshness_origin.py::test_with_no_named_base_every_pin_is_a_baseline_repair`.
- [x] Regression: a failing check moves every pin that today's cutoff reaches, and no release younger than that cutoff. `tests/test_freshness_lookahead.py::test_a_failing_gate_moves_every_pin_that_todays_cutoff_reaches_and_no_younger_one`, in `.hooks/freshness.py`.
- [x] Regression: after the failing check's steps, a later move of the merge base flags none of the moved pins. `tests/test_freshness_lookahead.py::test_a_later_merge_base_flags_none_of_the_moved_pins`, in `.hooks/freshness.py`.
- [x] Logic: The bump command moves every pin that today's cutoff reaches, with no base and no gate failure. `tests/test_freshness_lookahead.py::test_the_gate_and_the_bump_name_the_same_repair_commands` runs the bump with no base, and `tests/test_dependency_bump.py::test_due_releases_are_bumped_in_one_run_and_listed`.
- [x] Regression: the gate's steps equal the bump's steps. `tests/test_freshness_lookahead.py::test_the_gate_and_the_bump_name_the_same_repair_commands`, in `.hooks/freshness.py`.
- [x] Logic: `check --gate freshness` runs the named gate in every package, also with no changed file (`all_groups=gate is not None` in `.hooks/gate_runner.py`), so no new `--all-packages` flag is needed. It is the local preview: it runs the gate's own prepared command, so the Bun row below also covers it. This behavior was already there; this branch adds only the cache bypass. CI keeps its changed-package scope, and a plain `bun outdated` by hand keeps its own cutoff; both are left to the coordinator. `tests/test_check_controls.py::test_check_gate_runs_only_named_gate_with_lockfiles_and_refuses_unknown`.
- [x] Regression: a row that Bun's manifest cache hides is still found. `tests/test_freshness_lookahead.py::test_a_row_that_the_package_manager_cache_hides_is_still_found`, in `.hooks/gate_runner.py`.

## Baseline + execution

Result: Passed
Evidence: On origin/develop b389eb48d5, the freshness, bump, source pin, Deno and Poetry tests passed (144 passed).
Execution: One builder. Each regression test committed red before its fix. Hook work and the Complete gate run after the last fix.

## Risks + recovery

A lock form that the entry reader does not know gives the baseline text, as before. A pin that the branch makes direct but that the base held as a transitive entry also keeps the baseline text. Branch #1355 also edits `deno_test_guards.py` and `poetry_freshness.py`; edits there stay on the repair-sentence lines and the step signature, so a rebase after it merges stays small. Recovery: run the step the message names; both forms are steps the bump runs.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Passed
Evidence: Each regression test failed before its fix (the red commits, and the later-base test on the old failure line). The 69 test files that name a changed module: 2629 passed, on the head before the branch was rebuilt onto develop dfe50f6079 and before the untracked-lock fix; on head 53c5671760 the 17 files that import the changed modules, the look-ahead tests and the tool execution tests: 518 passed. `check --static --base origin/develop` on that earlier head: every static gate passed (security, duplicates, declarations, dead code, complexity, format, lint, types). `hook_work.py --base origin/develop` on head 53c5671760, all entries, default samples: stop, pre-push, session, guard and guard-sibling each read "counts head <= base: yes; CPU difference inside the control band: yes". The lock reader agreed with each tool's own listing on 114 of 114 inputs from real Bun, uv, Poetry, Dart and Deno locks. Real `bun outdated` with and without `--no-cache` printed the same table on one project; timed twice each side, cached 0.02 to 0.29 s and uncached 0.10 to 1.16 s. Limits: a stale Bun cache entry cannot be made on demand, so the cache test drives a stand-in `bun`.
E2E: N/A — no user journey; the check's text and steps are proved by the tests above.
Real service: N/A — the change adds no service call; the failure text reuses today's verdict, which the check already computed, the pin origin reads only Git, and `--no-cache` only stops Bun reading its local manifest copy. One real `bun outdated` with and without `--no-cache` on a scratch project printed the same table.
AI calls: N/A — the check is deterministic.
Retro: Two faults were found only after the first fix: the look-ahead and the pin origin collided on a base pin that nothing failed on yet, and hand-written lock fixtures hid two reader faults that real locks showed (a dependency's range on a Bun entry line, a Python display name). `tests/test_freshness_lookahead.py::test_a_base_pin_due_only_by_todays_cutoff_goes_with_the_failing_pins` and `tests/test_freshness_origin.py::test_real_lock_lines_give_the_pin_of_the_named_package` now hold both, with lines copied from real locks. A parallel test run also showed a copy race in `tests/test_tool_execution.py`, fixed in its own commit.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
