# Backlog batch 2: five small faults

Status: Ready

## Outcome + scope

Fix five open faults: a browser test that depends on the machine's font, a shared and kept pytest base folder, a rule line that asks for a refused foreground poll, a single-gate coverage proof read from the narrowed group, and a setup refusal over files that setup itself writes. Non-goals: other tests of the browser measure, the tests gate's own temp folder, the poll guard itself, other settings judges, and the refusal of a person's own untracked file.
Journeys: N/A — local test, rule text and check behavior; no user-facing screen or message journey.

## Sources + coverage

Sources: [#1529](https://github.com/sgaabdu4/hard-eng/issues/1529), [#1403](https://github.com/sgaabdu4/hard-eng/issues/1403), [#1397](https://github.com/sgaabdu4/hard-eng/issues/1397), [#1454](https://github.com/sgaabdu4/hard-eng/issues/1454), [#1318](https://github.com/sgaabdu4/hard-eng/issues/1318) and the coordinator's brief for this batch, all read in full.
Reviewer: N/A — the coordinator reviews the branch after the build; each issue is small and its acceptance words are copied below.
Deliverables: None.

- Browser gap test (#1529): In scope — the gap and row test gives one exact gap whatever the machine's `sans-serif` font
- Base temp folder (#1403): In scope — two direct runs at the same time with no `--basetemp` get two base folders, each removed when its run ends, and a caller's `--basetemp` still wins
- Subagent rule line (#1397): In scope — the subagent rule tells a builder to wait for a background run's end notice and, with no notice, to start a background run that ends on the condition
- Single-gate coverage proof (#1454): In scope — `check --gate` on a Fallow gate that reads coverage reads the coverage proof from the configured gate group, not from the narrowed one-gate group
- Setup refusal (#1318): In scope — setup does not refuse over an untracked file whose bytes equal what setup itself writes

## Repository context

Owners: `tests/test_look_reach_browser.py` (the page under test); `tests/conftest.py` (the seal folder of each test process, `SEAL`, and its dead-owner sweep); `.claude/rules/subagents.md` (the rule line) and `tests/test_polling.py`; `.hooks/resolved_settings.py` `fallow_tasks` (the coverage proof), fed by `.hooks/gate_runner.py` `judge_before_run` with the narrowed group from `.hooks/process_group.py` `_pick_named_gate`; `.hooks/local_edits.py` `refuse_untracked_overlap`, called by `.hooks/update_runner.py` `build_update` after `repair_checkout`.
Same cause: #1529 — no earlier fix; the other pages of the file set `sans-serif` too, and their assertions are checked under a second font. #1403 — 632a8de7b gave the tests gate its own base folder (#927), which direct runs do not use. #1397 — 386705e35 (#993) kept the foreground poll for a run with no notice; this removes that clause. #1454 — no earlier fix; `ruff_tasks` and `decimate_tasks` read no tests gate, so only `fallow_tasks` reads the narrowed group's checks. #1318 — 18f1b4570 and 9f193db21 (#1279) changed the message and kept the refusal over setup's own files; the cause, a rerun that writes the files and then refuses over them, stays on develop.
Single source: N/A — no rule, value or type gains a second copy; the coverage proof keeps its one reader in `fallow_tasks`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for backlog batch 2 orders these five fixes on one branch, with no push.

## Acceptance + steps

- [x] Logic: the gap and row test gives one exact gap whatever the machine's `sans-serif` font: the page pins the text edge and the control edge with fixed widths, and the test asserts the exact gap, not a range → `tests/test_look_reach_browser.py::test_the_measure_records_the_gap_and_row_of_a_control_and_its_text` passes with DejaVu Sans and with a second font family. Before: `assert 150 < 141` (DejaVu Sans) and `assert 150 < 108` (DejaVu Sans Mono). After: `11 passed` with DejaVu Sans, DejaVu Sans Mono and DejaVu Serif as `sans-serif`; the Mono run also showed that the `Call landlord` gap moved with the font (`996 > 1000` failed), so that row is pinned too.
- [x] Regression: two direct runs at the same time with no `--basetemp` get two base folders, each removed when its run ends, and a caller's `--basetemp` still wins → `tests/test_seal_folders.py::test_two_runs_without_a_base_folder_each_get_their_own_and_remove_it`, fixed in `tests/conftest.py`. Before, with the repo's `tmp_path_retention_policy = "failed"` given to both child runs: the two runs already had separate numbered folders and the passing run's folder went, but the failed run's folder stayed under `pytest-of-<user>`; the shared folder of the issue did not reproduce, and folders that a caller's `--basetemp` names still stay. After: `7 passed` in `tests/test_seal_folders.py`; each run's folder sits in its seal folder, xdist workers get `popen-gw<n>` below it, and no folder stays.
- [x] Regression: the subagent rule tells a builder to wait for a background run's end notice and, with no notice, to start a background run that ends on the condition; it has no foreground poll, and the file does not grow → `tests/test_polling.py::test_the_subagent_rule_waits_on_a_background_run_and_never_polls`, fixed in `.claude/rules/subagents.md`. Before: the clause after `no notice` was a foreground poll. After: the file is 957 bytes (was 967), and the test passes.
- [x] Regression: `check --gate` on a Fallow gate that reads coverage reads the coverage proof from the configured gate group, not from the narrowed one-gate group → `tests/test_fallow_resolved.py::test_a_single_gate_run_reads_the_coverage_proof_from_the_configured_group`, fixed in `.hooks/resolved_settings.py`. Before: the single-gate run raised `HE-NO-SWITCH-OFF ... health.coverage is coverage/coverage-final.json`. After: it passes.
- [x] Logic: a project that truly switches coverage off still gets the finding in a single-gate run: a committed coverage file, and a group whose tests gate does not write that file → `tests/test_fallow_resolved.py::test_a_single_gate_run_still_refuses_coverage_that_no_tests_gate_writes` passes before and after the fix.
- [x] Regression: setup does not refuse over an untracked file whose bytes equal what setup itself writes → `tests/test_update_refusal_steps.py::test_a_setup_rerun_takes_the_files_that_it_writes`, fixed in `.hooks/local_edits.py` and `.hooks/update_runner.py`.
- [x] Regression: a setup rerun takes a file that it wrote in the same run when the update plans other bytes for it → `tests/test_update_refusal_steps.py::test_a_setup_rerun_takes_its_own_files_when_the_update_plans_other_bytes`, fixed in `.hooks/local_edits.py` and `.hooks/update_runner.py`.
- [x] Regression: a file with other bytes is still refused, and the printed step ends the refusal when a person follows it through `setup.sh` → `tests/test_update_refusal_steps.py::test_the_printed_step_ends_a_setup_refusal_over_other_bytes`, fixed in `.hooks/local_edits.py` and `.hooks/update_runner.py`. Before: each of the three tests was refused over the files that setup wrote; through `setup.sh`, the rerun after the step was refused again. After: all three reach `ready on hard-eng/update`; a person's own `.mcp.json` is still refused, and the refusal also names the files that the same run wrote, so one move of every named file ends it; after the refusal no update branch exists and the recorded result names the refused file, as the replaced test checked. The message words did not change.
- [x] Logic: a setup rerun over an untracked file inside a folder where the update puts a link names that file and the retry step, with no crash in the equal-bytes check → `tests/test_update_refusal_steps.py::test_a_setup_rerun_names_an_untracked_file_where_the_update_puts_a_link`. Before: `invalid literal for int() with base 10: b'missing'`. After: the equal-bytes check reads blobs through `plan_texts.batch_git_blobs`, which skips a missing answer, and the refusal names the file.
- [x] Logic: only a setup rerun takes an untracked file with the update's bytes; an ordinary update still refuses it with the move step → `tests/test_update_refusal_steps.py::test_an_ordinary_update_still_refuses_an_untracked_file_with_the_same_bytes`. Before: the ordinary update was `ready on hard-eng/update`. After: it is refused with the move step, and the equal-bytes check runs only when `prepare_update` passes the setup rerun's written names.
- [x] Logic: after the move of `start_tidy`, `ship` still keeps its records open for the whole run, so a merge reads the shipping policy once → `tests/test_worktree_background.py::test_ship_merge_starts_the_tidy_in_the_background` asserts that the records scope is open during the merge. Before: `assert 'records' in {}`. After: `@keeping("records")` is back on `run`; `tests/test_worktree_background.py`, `tests/test_ship_actions.py`: `52 passed`.

## Baseline + execution

Result: Passed
Evidence: 2026-12-20, develop 8458e1c52 on this machine: `uv run pytest tests/test_seal_folders.py tests/test_polling.py tests/test_fallow_resolved.py tests/test_update_hooks_folder.py` gave `187 passed`. `uv run pytest tests/test_look_reach_browser.py` gave `1 failed, 10 passed` (`assert 150 < 141`); that failure is #1529, item 1 of this plan, and appears only where `sans-serif` is DejaVu Sans.
Execution: One builder, this session, one issue at a time in the order above: a red test commit, then its fix commit. The coordinator reviews, pushes and opens the PR.

## Risks + recovery

The base folder change moves every direct run's tests into the run's seal folder; a run killed by a signal leaves it until the next run's sweep, and a failed direct run no longer keeps its tests' folders for a look after the run. Recovery: revert the `tests/conftest.py` commit.

## ux_reference

N/A — tests, rule text and check code only; no visible UI.

## Verification

Result: Pending
Evidence: #1529 — `uv run pytest tests/test_look_reach_browser.py` under three `FONTCONFIG_FILE` mappings of `sans-serif`: `11 passed` each; the other ten tests assert classes and wide margins, and passed under all three fonts. #1403 — `tests/test_seal_folders.py`, `tests/test_ship_cleanup.py`, `tests/test_temp_budget.py`, `tests/test_storage_hygiene.py`: `78 passed`; the static check's dead-code gate then named the new hook unused, as its other callers are child runs, so `tests/test_seal_folders.py::test_a_worker_or_a_caller_keeps_its_base_folder_and_a_plain_run_gets_one` calls it directly, as other conftest hooks are called: `8 passed`; the last two files again with no `--basetemp`: `44 passed`, and no new `pytest-of-<user>` folder. #1397 — `tests/test_polling.py`, `tests/test_updates.py`, `tests/test_skill_links.py`: `196 passed`. #1454 — the 12 test files that call `fallow_tasks`, `judge_before_run` or `validate_resolved`: `321 passed`. #1318 — the 12 test files that call `refuse_untracked_overlap`, `build_update`, `repair_checkout`, `prepare_update` or `locked_update`: `314 passed` and 2 failed on the first try (a test compare that dropped a leading newline, and a second refusal over files written from the person's file); after both repairs `tests/test_update_refusal_steps.py`: `15 passed`. The first test also reruns setup once more after `ready`: that run writes nothing and passes only through the equal-bytes skip; with that skip turned off it was refused over `.agents/mcp_config.json` and `.codex/config.toml`. The 12 files with `tests/test_seal_folders.py` on the branch head: `324 passed`. File length: `start_tidy` and its program text moved from `.hooks/update_runner.py` to its only caller, `.hooks/ship_actions.py`; `tests/test_worktree_background.py`, `tests/test_ship_actions.py`: `52 passed`. The `old_fallow_release` fixture moved from `tests/conftest.py` to its only user, `tests/test_updates.py`; that file with `tests/test_update_refusal_steps.py`: `73 passed`, after its React Doctor command-input test found an f-string inside the new `git cat-file` call, which now builds its input first. Review round 1: `tests/test_update_refusal_steps.py`, `tests/test_updates.py`: `74 passed` after the batch reader change; `tests/test_update_refusal_steps.py`, `tests/test_update_hooks_folder.py`, `tests/test_update_runner.py`, `tests/test_update_race.py`, `tests/test_updates.py`: `197 passed` after the setup-only change.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid-media call.
Delivery target: Merge
Delivery: Pending — required remote proof.
