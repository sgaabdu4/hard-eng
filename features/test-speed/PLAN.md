# Test suite speed: even shards and fewer slow, repeated tests

Status: Complete

## Outcome + scope

The Hard Eng test jobs finish in the same time on every shard, and the slowest repeated tests do less work, with the same proof. Non-goals: new test machinery beyond one weights command; changes to other gates.

## Sources + coverage

Sources: N/A — the request is the only source: the maintainer's request to remove low-value tests and make CI fast with no loss of proof, with a test audit of the 2026-12-05 CI runs.

## Repository context

Owners: `.hooks/shards.py` owns the shard split and its weights; `hard-eng.shard-times.json` holds them; `tests/` owns each test named below.
Same cause: the weights file was written by hand, so shards ran 223 to 1,234 worker-seconds and 47 files had no weight. The command writes the file from CI JUnit times, and a fast test fails when a file has no weight or the split is uneven.
Single source: the weights live only in `hard-eng.shard-times.json`; `shard_weights` and the new command share `scaled_weights`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator gave the brief; the branch is not pushed here.

## Acceptance + steps

- [x] The weights come from measured JUnit times, and each shard is within 10% of the mean → `tests/test_shard_workflow.py::test_the_committed_weights_name_every_test_file_and_split_the_shards_evenly`
- [x] `shard-times` writes the mean time of each file over the runs, scales a file no run has, and drops a deleted file → `tests/test_shard_workflow.py::test_shard_times_writes_the_mean_of_the_runs_and_scales_a_file_no_run_has`
- [x] The test PNG reader gives the same rows as before for every filter kind, and runs about 6 times faster on real captures (42.6 s to 6.4 s for 8 images on a loaded Mac) → `tests/test_png_reader.py::test_decode_restores_the_rows_of_every_png_filter` (all five filters, both colour types; a mutated filter 3 fails it) + `tests/test_png_reader.py::test_decode_computes_the_paeth_predictor_only_for_paeth_rows` (the count lock: the old reader called the predictor for every byte of every row) + `tests/test_browser.py::test_capture_places_fixed_bars_once_at_their_edge` and `tests/test_browser.py::test_measure_records_an_open_session_state`, which read real captured images with `decode`. The audit's idea to copy filter-0 rows does not fit: the 8 real captures hold only filters 1, 2 and 4, so each row is now unfiltered with its own filter only
- [x] The language scan test is gone, since the chunked scan reads the same fixtures with every rule → `tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines` + `tests/test_hot_paths.py::test_the_annotated_chunks_cover_every_fixture_and_every_rule`
  Removed test: tests/test_hot_path_languages.py :: test_the_findings_scan_finds_exactly_the_annotated_lines_of_its_language :: tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines scans the same annotated fixtures with no language filter and needs every finding on its line; test_the_annotated_chunks_cover_every_fixture_and_every_rule proves the chunks hold each fixture and each rule
- [x] The nine contrast rows that expect no finding share one page, and a weak-contrast case on it fails the page → `tests/test_ui_missed_faults.py::test_text_under_the_contrast_floor_gives_one_finding` (the shared row; mutation run: a #ccc text on it gave [1, 1, 1])
- [x] The Dart tests that only check a message, a command or the export barrel rule stop the real classifier; the real classifier stays in, and the classifier table gains an export-plus-code row that must not be erased → `tests/test_dart_coverage.py::test_native_dart_declarations_and_runtime_controls` + `tests/test_dart_coverage.py::test_native_dart_lcov_omits_declaration_only_libraries`
- [x] The inputs of the constants test are rows of the big classifier table → `tests/test_dart_coverage.py::test_native_dart_declarations_and_runtime_controls`
  Removed test: tests/test_dart_coverage.py :: test_a_concrete_class_of_constants_needs_no_coverage_entry :: its five inputs are rows of the table in test_native_dart_declarations_and_runtime_controls (four new names; explicit_constructor repeats the constructor.dart row), asserted with the same erased and kept results
- [x] An update with a changed manifest or lock file keeps the freshness gate; four rows keep both branch forms, a language manifest, a lock file and a nested path, since the rule matches the file name only → `tests/test_updates.py::test_update_with_dependency_change_keeps_freshness`
- [x] The Hard Eng Python rules run over `.hooks` in the security gate of Hard Eng's own workflow, which scans `.hooks` because no install record excludes it, with every performance rule and the async rules too → `tests/test_hot_paths.py::test_every_security_gate_fails_old_slow_code` (the gate fails slow code); `hard-eng.gates.json` lists `.hooks` in the security command, and `hot_paths.semgrep_options` adds `python.yaml` and the performance rules (checked by printing the command for this repository)
  Removed test: tests/test_own_hooks_semgrep.py :: test_the_consumer_semgrep_rules_find_nothing_in_the_hooks :: the security gate of hard-eng.gates.json scans .hooks with p/python, python.yaml and every performance rule that semgrep_options adds, and fails on a finding
- [x] Deptry keeps `python_dead_code` as a first-party name → `tests/test_python_dead_code.py::test_deptry_knows_python_dead_code_as_first_party`; the dead code, switch-off and gate command checks run in every `check` through `whole_project.validate_whole_project` and `gate_config.validate_gate`
  Removed test: tests/test_python_dead_code.py :: test_hard_eng_self_check_has_zero_dead_code_or_switch_off_findings :: every check runs the same functions on this repository: whole_project.validate_whole_project calls settings_switch_offs and dead_code_hits, and validate_gate calls validate_dead_code_command for each gate; only the known_first_party assertion stays, in test_deptry_knows_python_dead_code_as_first_party
- [x] A timer call in a region Semgrep cannot read fails the scan with one Semgrep run, and the message names every gap file (six of six, where the old test named the three that Semgrep reported nothing for) → `tests/test_hot_paths.py::test_a_timer_call_in_a_region_semgrep_cannot_read_fails_the_scan`
- [x] Production code that only tests call is gone, and each test reads the real owner: `challenge_order_for` (tests use `reviewer_setup(...)[0]`), `validate_xcode_performance_command` with the `clean_bundles` option that no gate passes as False, `VALUE_FLAGS_MR`, and `PRINTED_ELSEWHERE` (now data of `tests/test_scan_findings.py`) → `tests/test_models.py`, `tests/test_performance_xcode_shell.py::test_prepare_cleans_a_stale_bundle`, `tests/test_scan_findings.py::test_every_report_type_shows_its_findings_on_a_failure`
  Removed test: tests/test_performance_xcode_shell.py :: test_prepare_cleans_stale_bundle_while_static_validate_preserves_it :: the cleaning half stays in test_prepare_cleans_a_stale_bundle; the preserving half called validate_xcode_performance_command or clean_bundles=False, which no gate_runner path calls
- [x] The mirror asserts of the two constants are gone: `tests/test_tool_pins.py` no longer asserts that `BOOTSTRAP_TOOLS` equals its own definition, and `tests/test_gitlab_merge_guard.py` no longer asserts on the removed `VALUE_FLAGS_MR` → `tests/test_tool_pins.py::test_no_started_tool_takes_a_floating_version` keeps the `bootstrap_bun` and workflow checks
- [x] `tests/test_hot_paths.py` held more worker-seconds than one shard (about 530 against a mean of about 464), so the reviewer-input tests move to `tests/test_hot_paths_reviewer_inputs.py` unchanged; the weights then split evenly → `tests/test_hot_paths_reviewer_inputs.py::test_exact_reported_inputs_keep_all_expected_findings` + `tests/test_hot_paths_reviewer_inputs.py::test_the_reported_input_chunks_cover_every_input_and_every_expectation` + `tests/test_shard_workflow.py::test_the_committed_weights_name_every_test_file_and_split_the_shards_evenly`

## Baseline + execution

Result: Passed
Evidence: Starting point `origin/develop` 26b05f456, whose CI runs 47542696462 and 47520480273 gave the audit times. The builder ran each touched test file after its edit, not before it; the Mac was loaded, so seconds below are for comparison only.
Execution: One builder, one commit for each item or pair of items. Not done: audit item 10 (`tests/performance` out of the shards). A path-ignore flag is refused in a tests gate and the gain is about 2 worker-seconds of 5,570, so the change is not worth a new setting. Not done: `requirement_registry.covering_test` (16 behaviour tests call it; the only change would be to call a private function).

## Risks + recovery

The weights come from two CI runs before these changes, with the times of removed and changed tests taken out by a script, so the split is an estimate until the first CI run of this PR. Recovery: run `python3 .hooks/hard-eng.py shard-times <downloaded run folder>` on that run.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Branch rebased on `origin/develop` c2b3ab399. Focused runs on the rebased tree, all passed: `tests/test_shard_workflow.py`, `tests/test_shards.py`, `tests/test_hot_path_languages.py`, `tests/test_dart_coverage.py`, `tests/test_line_coverage.py`, `tests/test_png_reader.py`, `tests/test_browser_hover.py` and the freshness rows of `tests/test_updates.py` (227 together). Run before the rebase, after the last edit of each file: `tests/test_browser.py`, `tests/test_agent_browser.py`, `tests/test_capture_notes.py` (93 with the PNG tests), `tests/test_hot_paths.py` + `tests/test_hot_paths_reviewer_inputs.py` (124), `tests/test_ui_missed_faults.py` (39, with a mutation run), and the files of the dead code removals (254). Semgrep (`p/python`, `python.yaml`, `performance.yaml`) found nothing in the touched hook and test files; `hot-paths` found 0. Static gates passed except Semgrep in the scratch runner. Not run here: the full test suite, the security gate and the performance gate, which CI runs. Weights are an estimate, not a CI measure: two audit runs with removed and changed tests adjusted by script, and the three new UI files from a local run scaled by the local to CI ratio of `tests/test_ui_missed_faults.py` (0.66). The split gives 12 shards of 516 worker-seconds (total 6,194) where CI gave 223 to 1,234 (6,079 to 6,462 total); the first CI run of this PR gives the true figure.
E2E: N/A — the change is test code and the weights file, proved by the tests above.
Real service: N/A — no service is called.
Retro: No escaped bug; this is a speed change. Cause of the slow shards: a hand-written weights file that nothing checked. Prevention: the fast test fails when a test file has no weight or the split is uneven. The audit's filter-0 idea did not match real captures, so the reader was measured on 8 real images before the change.

Delivery target: PR
Delivery: Pending — required remote proof.
