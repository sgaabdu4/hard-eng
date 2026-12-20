# Name the files behind hook-work count differences

Status: Complete

## Outcome + scope

Show which paths explain a file-open count difference between the selected runs. Limit memory sampling to watched sessions and count its reads and scans separately. Keep other file opens strict.
Journeys: N/A — local command output.

## Sources + coverage

Sources: [#1526](https://github.com/sgaabdu4/hard-eng/issues/1526), the reviews of pre-push plan paths and the caller's gate store, project imports, and optimized imports, hidden temporary folders and cache writers, all read in full.
Reviewer: A second reader confirmed the recording preserves counts and flagged control counts, private prefixes, generated names, overflow totals and coverage for child processes and exec. A second reader of another model then compared the old and new sampler on a live machine (equal totals in 5 rounds over 83 processes) and found that no verdict read the sampler rows; that fix and four smaller points each have a row or a line here.
Deliverables: None.

- File-open differences: In scope — The count table names paths and counts for base versus control and for additional opens on head.
- Count instability: In scope — The real pre-push comparisons identify which paths account for the file-open gap and how many opens remain outside that group.
- Pre-push review: In scope — The pre-push copy keeps tracked names distinct, even below temporary folders. Only listed names at their recorded locations compare equal. Each clone uses its own gate store.
- Project imports: In scope — The report groups CPython bytecode writes in project caches and keeps reads of similar names distinct.
- Case coverage: In scope — Compare file names in both directions for each available kind of pre-push case.
- Cache writes: In scope — Handle optimized imports, the visible fallback for a hidden temporary folder and writers outside pytest.

## Repository context

Owners: `hook_work.py` counts audit events, selects minimum counts and prints the result. `tests/test_hook_work.py` runs the fixture hooks. `.hooks/gate_memory.py` owns Linux gate memory sampling.
Same cause: #1526 reports repeated differences with no path evidence. The earlier noise work in `features/hook-work-noise/PLAN.md` tightened the verdict but left this output gap. Only the root hook-work command prints these verdicts.
Single source: Keep the event count and path record in the same audit branch. Use the existing minimum file-open count to select each path record.

## Decisions + authorization

Blockers: None
Authority: Local plan, code, tests and commits. Delivery remains with the maintainer.
Decision: Two base copies can agree on their lowest rate and leave no room for variation. The sampler reads row measures variation across more runs. Use the larger of its noise per base scan and the gap between the two base rates.
Decision: Replace a generated name only at the location and prefix used by its creator. Treat the project inside a pre-push copy as a checkout. Leave unknown names intact. Keep each clone's gate records local so a measurement cannot read or change the caller's store.
Decision: Written names are told by the open flags. The random part of a written name is told by a list of shapes. Unknown shapes stay literal. The report prints base and control differences only when their file totals differ. A path with equal counts on all three sides is never head-only.
Decision: Check the actual paths in both directions for each real gate because equal totals can hide differences. Group pytest's numbered runs and cleanup directories only directly under its user folder in the temporary root.

## Acceptance + steps

- [x] Regression: The count table names paths and counts for base versus control and for additional opens on head. → `tests/test_hook_work.py::test_one_more_of_a_counted_kind_gives_no_and_raises_its_own_row` and `tests/test_hook_work_outcomes.py::test_base_disagreement_explains_only_the_lowest_runs` on `hook_work.py`.
- [x] Logic: Matching totals keep the output unchanged. Path recording preserves all counters. → `tests/test_hook_work.py::test_a_tree_against_its_own_copy_does_no_more_work` and `tests/test_hook_work.py::test_the_control_names_a_temp_path_without_changing_counts`.
- [x] Logic: The real pre-push comparisons identify which paths account for the file-open gap and how many opens remain outside that group. → N/A — fixtures cannot identify opens from the original real hook runs. own-pre-push.log and one-refusal-paths.log show gaps of 21 and 42, all in numeric process-stat opens. The selected counts show 2,748 and 2,749 other opens per side, respectively.
- [x] Regression: The head path list shows paths above both base copies with all three counts. Known generated names are grouped, aggregate counts cover omitted paths and the display masks the checkout and home prefixes. → `tests/test_hook_work_names.py::test_head_only_names_opens_above_both_base_copies`, `tests/test_hook_work_names.py::test_open_diagnostics_mask_home_and_source_checkout_prefixes`, `tests/test_hook_work_names.py::test_count_diagnostics_group_random_folders_and_pid_files` and `tests/test_hook_work_names.py::test_groups_temporary_bytecode_settings_and_directory_probes` on `hook_work.py`.
- [x] Logic: Selected counts account for named opens before and after an exec and in child processes. Absolute clone paths compare across clones. → `tests/test_hook_work_names.py::test_file_open_records_add_up_with_child_pipes_and_exec` and the head-only fixture above.
- [x] Regression: One sampler scan reads each of K wanted processes once among N listed processes and keeps resident totals. → `tests/test_gate_memory.py::test_one_scan_reads_each_wanted_process_stat_once` on `.hooks/gate_memory.py`. The real Linux scan is in live-scan.log.
- [x] Logic: A missing process is skipped. A denied session lookup still allows a stat read. → `tests/test_gate_memory.py::test_session_lookup_errors_keep_the_old_stat_fallback_when_possible`.
- [x] Regression: The counter reports raw sampler reads and scans separately. The strict file-open row counts a read of the same stat path outside the sampler. → `tests/test_hook_work_names.py::test_only_stat_reads_under_the_memory_sampler_get_their_own_count` and `tests/test_hook_work_names.py::test_a_stat_open_outside_the_sampler_still_fails_the_strict_count` on `hook_work.py`.
- [x] Logic: The repaired pre-push entry gives a verdict with equal file-open counts in five real comparisons of the same hook tree. → N/A — fixtures cannot prove repeatability of real pre-push runs on the machine. controls/equal-1.log through controls/equal-5.log each give a positive count verdict with five counted samples per side and no CPU phase.
- [x] Logic: A hook with one additional open still gives a negative count verdict in three real comparisons. → N/A — fixtures cannot prove the real hook outcome. controls/positive-1.log through controls/positive-3.log each show one more source-file open on head and a negative count verdict.
- [x] Logic: Only numeric process stat paths under /proc count as sampler reads. The rate uses the minimum in each printed row. A side with zero scans counts its reads in full, normally zero. A lower displayed head rate gives no warning even when the pooled head rate is higher. → `tests/test_hook_work_names.py::test_only_stat_reads_under_the_memory_sampler_get_their_own_count`, `tests/test_hook_work_names.py::test_verdict_judges_sampler_reads_per_scan` and `tests/test_hook_work_names.py::test_sampler_verdict_uses_the_counts_in_the_table`.
- [x] Logic: Head may exceed the base rate by the larger of the gap between base and control rates and the read noise divided by the base scan count. Use one as the divisor for zero scans. → `tests/test_hook_work_names.py::test_sampler_rate_allows_the_larger_measured_spread`.
- [x] Logic: The command refuses fewer than one timed pass in one line. → `tests/test_hook_work_outcomes.py::test_zero_timed_passes_give_one_line_of_help`.
- [x] Logic: A linked home and its real path both display as home. → `tests/test_hook_work_names.py::test_open_diagnostics_mask_a_linked_home_and_its_target`.
- [x] Logic: File-open paths remain visible when imports disagree, a pre-push fails or counted or timed runs end differently. → `tests/test_hook_work_outcomes.py::test_two_copies_of_the_base_that_disagree_give_no_verdict`, `tests/test_hook_work_outcomes.py::test_refused_pre_push_still_names_control_opens` and `tests/test_hook_work_outcomes.py::test_unlike_endings_still_name_head_opens`.
- [x] Logic: When the base copies disagree, the report also names extra head opens above both copies. → `tests/test_hook_work_outcomes.py::test_head_and_control_opens_both_print_when_base_copies_disagree`.
- [x] Logic: Random suffixes on temporary report folders do not create differences. A tracked folder without a random suffix keeps its name. → `tests/test_hook_work_names.py::test_generated_report_folders_leave_only_the_extra_tracked_open`.
- [x] Logic: The three files in each temporary Dart parser folder compare equal across sides. Only the extra head open appears. → `tests/test_hook_work_names.py::test_temporary_dart_parser_files_leave_only_the_extra_open`.
- [x] Logic: The tracked workflow and coverage plans keep separate paths and counts even when their names end in eight letters. → `tests/test_hook_work_names.py::test_tracked_plan_folders_keep_separate_open_counts`.
- [x] Logic: The pre-push copy keeps tracked names distinct, even below temporary folders. Only listed names at their recorded locations compare equal. Each clone uses its own gate store. → `tests/test_hook_work_names.py::test_pre_push_names_only_the_extra_tracked_plan`, `tests/test_hook_work_names.py::test_measure_ignores_the_callers_gate_store`, `tests/test_hook_work_names.py::test_known_temporary_places_compare_equal` and `tests/test_hook_work_names.py::test_other_names_stay_literal`.
- [x] Logic: The report groups CPython bytecode writes in project caches and keeps reads of similar names distinct. → `tests/test_hook_work_names.py::test_pre_push_groups_project_imports_but_keeps_literal_reads`, `tests/test_hook_work_names.py::test_pre_push_groups_pytest_writes_and_keeps_the_extra_read`, `tests/test_hook_work_names.py::test_cache_writers_keep_other_names_and_reads`, `tests/test_hook_work_names.py::test_pytest_cleanup_groups_only_the_generated_directory` and `tests/test_hook_work_names.py::test_other_names_stay_literal`.
- [x] Logic: Compare file names in both directions for each available kind of pre-push case. → N/A — fixture hooks cannot prove the paths opened by installed gates. The verification table shows three identical comparisons and one extra read per case.
- [x] Logic: Handle optimized imports, the visible fallback for a hidden temporary folder and writers outside pytest. → `tests/test_hook_work_names.py::test_pre_push_groups_pytest_writes_and_keeps_the_extra_read` and `tests/test_hook_work_names.py::test_cache_writers_keep_other_names_and_reads`.

## Baseline + execution

Result: Passed
Evidence: The original starting tree matched `origin/develop`, whose [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488133434) passed at 4c1d78ca1.
Execution: Commit “Plan: name the files behind hook-work count differences” alone. Run the regression red, then “Show file-open differences in hook work”. Move the tree helpers unchanged before refining the path output. Confirm the cause before “Skip unrelated processes in gate memory samples”, then give sampler reads and scans their own rows. Finish with “Plan: record hook-work file-open verification”.

## Risks + recovery

Use the existing counter write. Check the measured counts with recording enabled and disabled.

## ux_reference

N/A — command-line diagnostics.

## Verification

Result: Passed
Evidence: The first diagnostic run had three expected failures and one matching-count pass. Five refinement cases, two sampler filter cases and three counter cases also failed before their fixes. The four hook-work test files passed 114 tests, and the gate-memory file passed 55.

- `own-pre-push.log` gives base/head/control totals of 3,483/3,452/3,462 and numeric process-stat reads of 735/704/714. The first two count rounds give totals consistent with 1,185 to 1,398 process-stat reads and 2,748 other opens.
- `one-refusal-paths.log` gives totals of 3,742/3,556/3,700 and numeric process-stat reads of 993/807/951. Each side recorded 2,749 other opens, including 225 opens without a path. The sampler opened some individual numeric stat paths 16 or 17 times.
- `own-grouped-paths.txt` and `one-refusal-grouped-paths.txt` isolate the process-stat group as the only group with different base and control counts. The additional bytecode and temporary-name fixture failed before the grouping change. All eight name tests passed afterward.
- The gate memory reader is the source of the numeric process-stat variance. The scan fixture went from four stat opens to one. The real Linux comparison in `live-scan.log` went from 62 to 2 with 47,099,904 resident bytes on both readings.
- The first replay reproduced nine hook-work failures and two sampler failures. The permission guard passed. The branch-order check passed after moving the red test commits before the fixes. The rebuilt tree matched the saved tree.
- All eight takes below ran before the rebase through `tmp/counts_only.py`. It replaced `control_band`, `cpu_lines` and `verdict` and passed `--runs 0`.
- The five identical-tree takes had 2,748, 2,746, 2,746, 2,746 and 2,746 strict opens per side. Take four had 17/16/16 sampler scans. Take five had 33/34/34 sampler reads. Each comparison took the shared lock separately while the machine remained in use.
- All three extra-open takes measured 2,746/2,747/2,746 strict opens. Each named the clone's `.hooks/hard-eng.py` at 2/3/2 opens. The outside-sampler Linux fixture also caught one additional numeric process-stat open.
- The rest shard passed against the initially assigned base. After a plain rebase onto the fetched develop tip, all 170 focused tests passed and the pre-fix replays and commit order passed again. At the Ready stage the rest shard and quick check passed every native gate and returned the Complete-stage requirement. The quick check with Ready selected passed.
- The second review led to eight failing assertions. The 19 focused cases then passed. The fake session lookup reads the fixture stat files. Each folder now goes through the same filter.
- With 16 scans per side, 1,000 sampler reads against 32 on each base give a negative verdict. The same 1,000 reads over 500 scans pass. The allowance uses the larger of the base rate gap and the measured read noise per base scan.
- On a small session fixture, `--runs 0` exited 1 with an IndexError before the fix. It now exits 1 with only `Hard Eng: --runs must be at least 1`.
- The second replay overlaid the current tests on each pre-fix tree. All ten cases collected and failed by assertion. The first row uses the file opens case. The two session lookup guards are outside this count.
- All 249 tests in the nine files that mention the tool, its case helpers or gate memory passed.
- The independent review exposed five cases of missing paths and five false report differences. All ten failed by assertion before the repairs. The path checks then passed eight cases, including unchanged output for equal totals. The folder checks passed six cases, including real temporary directories with entries, jscpd, fallow, mutation and sample prefixes.
- After the review repairs all 258 focused tests passed. Replay on the parents of the fixes gave 20 assertion failures, ten from the earlier cases and ten from the review. All collected.
- After the path repairs, `pre-push.log` gave a positive count verdict with 2,747 strict opens on every side. The corresponding `negative.log` gave a negative count verdict at 2,747/2,748/2,747 and named only the extra source open at 2/3/2. Both CPU verdicts passed.
- That negative take also warned about sampler reads despite showing 27/26/26 reads and 13/13/13 scans. The verdict pooled five runs per side while the table printed each row's minimum. The original totals were not saved. A five-run fixture reproduced the rows, the noise of 4 and 2 and the false warning. All seven sampler rate cases passed after the verdict switched to the displayed minima. The two minima on a side can come from different runs.
- Not checked: the CPU band on a quiet machine.

Before the change to displayed minima, the shipped command ran twice with `--base origin/develop --entry pre-push` and default sample counts. Both runs judged the pooled sampler rate and kept strict file opens equal across all three sides.

The following logs omit the branch and scratch commit IDs.

Take 1 from `pre-push-1.log`

```text
hook-work: base 4c1d78c head <measured>, case case (b396847 to 3c6914b); counts after one unmeasured run, CPU best of 3 for pre-push in 2 runs, sides in turns
pre-push: exit codes base 0 head 0 control 0
  count                   base        head     control     noise
  calls               33626487    33578942    33623009      6482
  imports                 2008        2008        2008         0
  file opens              2749        2749        2749         0
  sampler reads            865          26         815       110
  sampler scans             13          13          13         2
  process starts            80          80          80         0
  git starts                63          63          63         0
  regex compiles          4506        4506        4506         0
  gate runs                  3           3           3         0
CPU ms, one line for each run (counts above judge the work; CPU judges the time)
  pre-push run 1: base 5808.7 head 5569.2 control 5739.1 (head - base -239.5, control - base -69.6)
  pre-push run 2: base 5766.6 head 5800.8 control 5515.7 (head - base +34.2, control - base -250.8)
  pre-push CPU band: 437.098 ms

pre-push: counts head <= base: yes; CPU difference inside the control band: yes
```

Take 2 from `pre-push-2.log`

```text
hook-work: base 4c1d78c head <measured>, case case (957f430 to e2c1de0); counts after one unmeasured run, CPU best of 3 for pre-push in 2 runs, sides in turns
pre-push: exit codes base 0 head 0 control 0
  count                   base        head     control     noise
  calls               33630047    33578463    33630088      4553
  imports                 2008        2008        2008         0
  file opens              2747        2747        2747         0
  sampler reads            948          25         949        73
  sampler scans             13          13          13         1
  process starts            78          78          78         0
  git starts                61          61          61         0
  regex compiles          4506        4506        4506         0
  gate runs                  3           3           3         0
CPU ms, one line for each run (counts above judge the work; CPU judges the time)
  pre-push run 1: base 5844.2 head 5771.9 control 5796.8 (head - base -72.3, control - base -47.4)
  pre-push run 2: base 5915.7 head 5843.9 control 5752.9 (head - base -71.8, control - base -162.8)
  pre-push CPU band: 194.062 ms

pre-push: counts head <= base: yes; CPU difference inside the control band: yes
```

Negative take from `negative.log`. The same command compared the measured tree with a copy that opened its pre-push source once more.

```text
hook-work: base <measured> head <extra-open>, case case (299738a to 169f78f); counts after one unmeasured run, CPU best of 3 for pre-push in 2 runs, sides in turns
pre-push: exit codes base 0 head 0 control 0
  count                   base        head     control     noise
  calls               33578343    33578374    33578407       204
  imports                 2008        2008        2008         0
  file opens              2747        2748        2747         0
  sampler reads             25          25          25         2
  sampler scans             13          13          13         0
  process starts            78          78          78         0
  git starts                61          61          61         0
  regex compiles          4506        4506        4506         0
  gate runs                  3           3           3         0
  file opens by path:
    clone '/.hooks/hard-eng.py': base 2, head 3, control 2
CPU ms, one line for each run (counts above judge the work; CPU judges the time)
  pre-push run 1: base 5788.3 head 5552.5 control 5840.6 (head - base -235.9, control - base +52.3)
  pre-push run 2: base 5802.0 head 5805.1 control 5792.7 (head - base +3.1, control - base -9.3)
  pre-push CPU band: 194.302 ms

pre-push: counts head <= base: no; CPU difference inside the control band: yes
```

After the sampler verdict changed, all 259 focused tests passed. Replaying the tests on the eight trees before the fixes gave 21 expected assertion failures. All cases collected.

The shipped command ran six more times with `--entry pre-push` and default sample counts. Five comparisons of one commit against itself each measured 2,749 strict opens on all three sides. The extra-open comparison measured 2,749/2,750/2,749. It named only `.hooks/hard-eng.py` at 2/3/2. None of the six verdicts warned about the sampler.

```text
  count                   base        head     control     noise
equal-1.log
  sampler reads             25          25          26         2
  sampler scans             13          13          13         0
pre-push: counts head <= base: yes; CPU difference inside the control band: yes

equal-2.log
  sampler reads             26          25          26         3
  sampler scans             13          13          13         1
pre-push: counts head <= base: yes; CPU difference inside the control band: yes

equal-3.log
  sampler reads             26          26          26         6
  sampler scans             13          13          13         2
pre-push: counts head <= base: yes; CPU difference inside the control band: yes

equal-4.log
  sampler reads             25          26          26         2
  sampler scans             13          13          13         1
pre-push: counts head <= base: yes; CPU difference inside the control band: yes

equal-5.log
  sampler reads             26          25          25         2
  sampler scans             13          13          13         1
pre-push: counts head <= base: yes; CPU difference inside the control band: yes

negative.log
  sampler reads             26          26          27         4
  sampler scans             13          13          14         2
pre-push: counts head <= base: no; CPU difference inside the control band: yes
```

After the rebase, two review tests failed by assertion. The first listed the temporary Dart parser folder and its three files beside the one extra open. The second merged the two tracked plans into one count of two for both relative and absolute paths. Grouping now checks the temporary roots before replacing a folder suffix. Tracked paths keep their names.

The first five comparisons after that change passed at 2,747 strict opens on every side. The extra-open take caught the added source read but also listed the temporary gate times file and Semgrep settings. A third test reproduced these differences. Git's private gate cache and the home Semgrep directory retain their own temporary file rules. The test also keeps lookalikes in tracked folders separate. All 144 tests in the five hook-work files passed.

An identical-tree comparison then reported 26/27/26 reads over 13 scans per side with read noise of four. The two base rates agreed, so the old rule rejected one extra read. The tests for 27 and 30 reads failed before the fix. Both now pass, while 31 and 39 reads still give a warning. With a larger gap between base rates, the test accepts the exact limit and rejects one more read. All 13 rate cases and all 150 hook-work tests passed.

The pre-push review tests first merged two tracked plans at 2/3/2 opens and wrote three folders to the caller's gate store. The repaired tests name only the workflow plan at 1/2/1 and leave the store empty. Twelve location checks failed before the change to known prefixes and locations. A later comparison exposed temporary bytecode writes in the hook cache. Its test failed before the cache rule. All 63 name tests and all 238 focused tests then passed.

Before the project import review, five identical pre-push comparisons with the default sample counts passed with 2,749 strict opens per side and no paths listed. The extra-read comparison failed the count check at 2,749/2,750/2,749 and listed only `.hooks/hard-eng.py` at 2/3/2. A sixth identical comparison with `HARD_ENG_GATE_STORE` set to an empty folder passed at 2,749 per side and left the folder empty. All seven CPU results were inside the control band.

A real import in a fresh pre-push copy and a literal read first failed two assertions. CPython places the cache beside the imported module and calls its atomic writer (`importlib/_bootstrap_external.py:307,999`). The writer appends the path identity and opens with a write flag (`205–207`). Its audit event has no mode string. The first fix checked that flag and the writer's code object.

Comparisons then found early imports and four pytest name patterns. Four tests failed before the fix. In pytest, `_pytest/assertion/rewrite.py:68,169,315–317` adds the process ID to rewritten bytecode. `_pytest/cacheprovider.py:39,49–50,67,76` writes README.md, .gitignore and CACHEDIR.TAG in a temporary folder starting with `pytest-cache-files-`. `_pytest/tmpdir.py:206,253–255` and `_pytest/pathlib.py:274,293,332` create the numbered test folder, its lock and the cleanup folder named with a version 4 UUID. File names below the test folder stay intact.

The command takes a Git repository path for `--case`. Without it, setup builds the standard Python case. The gate configuration recognizes Python, JavaScript, Dart, Deno, Swift and groups without a language. Each runtime ran as a real shared gate in a small local repository. The Python gate ran pytest with an import and a test that wrote and read a file under `tmp_path`. Bun ran a test. Dart, Deno and Linux Swift ran assertions. The untyped gate checked JSON. Four additional installed starters used local UI settings, simplified styling where needed and a documentation change that ran two secret scans. These runs do not cover full package suites or Xcode.

A local observer used `sys.monitoring` to read the returned path counters from the shipped command without replacing any function. It checked both directions in each counted round and again for the selected minima, since the command normally omits paths when totals match. Each comparison used one timed pass with one sample. The standard case and shared gates used five counted rounds per side and each additional starter used one. On Python, cleanup added three real opens on every side in rounds three to five. All 320 focused tests passed.

All 33 identical comparisons had equal file counts and zero path differences in either direction. Each extra read gave a negative count verdict and named only `.hooks/hard-eng.py` at 2/3/2. Counts below are strict file opens, in base/head/control order.

| Pre-push case | Opens per side in each of three comparisons | With one extra read |
| --- | ---: | --- |
| Standard | 2747 | 2747/2748/2747 |
| Python | 2937 | 2937/2938/2937 |
| JavaScript | 2593 | 2593/2594/2593 |
| Dart | 2590 | 2590/2591/2590 |
| Deno | 2602 | 2602/2603/2602 |
| Linux Swift | 2590 | 2590/2591/2590 |
| Untyped | 2636 | 2636/2637/2636 |
| Flutter starter | 1670 | 1670/1671/1670 |
| Vite starter | 1439 | 1439/1440/1439 |
| Next.js starter | 1458 | 1458/1459/1458 |
| OpenNext starter | 1486 | 1486/1487/1486 |

Call counts exceeded the measured spread on the first two Vite comparisons and the third OpenNext comparison. Those three identical comparisons gave a negative overall count verdict. CPU time exceeded its band in nine of the 44 single-sample comparisons. No comparison flagged the sampler.

The next review reproduced four failures in a fresh pre-push copy. CPython used `.opt-1.pyc` and `.opt-2.pyc` under `-O` and `-OO` (`importlib/_bootstrap_external.py:271–281`). Both runs used `.pyo` for pytest rewrites (`_pytest/assertion/rewrite.py:69`). A hidden temporary folder moved the snapshot to the visible fallback (`.hooks/project_files.py:843`). An ordinary function wrote the three cache files in the clone, the snapshot and the temporary root. Open flags now mark writes for both text and byte paths across all roots. Reads stay literal. Removing the separate probe for `tempfile._get_default_tempdir` failed two tests because its random name has no prefix.

All 260 hook-work and tool-setup tests passed. With optimization and a hidden temporary folder together, the real pytest gate on the earlier hook pair gave 3,902 opens per side with no differing paths. The extra read gave 3,902/3,903/3,902 and named only `.hooks/hard-eng.py` at 2/3/2 in both counted rounds. Both CPU results were inside the band.

E2E: N/A — no application journey.
Real service: N/A — measurement uses an offline case.
AI calls: N/A — no AI calls.
Retro: (1) The gate memory sampler read the stat file of every process at each scan, so two copies of one commit opened a different number of files and the measure gave no verdict → `tests/test_gate_memory.py::test_one_scan_reads_each_wanted_process_stat_once`. (2) The first build listed the sampler rows, but no verdict read them, so a head that reads every process again passed → `tests/test_hook_work_names.py::test_verdict_judges_sampler_reads_per_scan`. (3) The first real takes ran through a scratch wrapper that replaced the tool's own verdict and asked for zero timed passes, which the shipped tool answered with a traceback → `tests/test_hook_work_outcomes.py::test_zero_timed_passes_give_one_line_of_help`. (4) A branch in the sampler existed only for fake process folders in tests, so those tests skipped the real filter → `tests/test_gate_memory.py::test_one_scan_reads_each_wanted_process_stat_once`.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
