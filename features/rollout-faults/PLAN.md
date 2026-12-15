# A direct Fallow or dart-decimate gate records its findings from the native report, so the update record and the update PR judge agree

Status: Complete

## Outcome + scope

A gate that runs `fallow` directly with no `report` block now gets Fallow's native report from setup and update: `--format json --output-file coverage/fallow-<gate>.json` and a `fallow` report (#1332). Its debt record then holds only Fallow's findings, as Hard Eng's own Fallow gate already does through `PLACED_REPORTS`. Before, it recorded every stdout line. That included Fallow's cache log lines (`WARN Cache format upgraded`), its churn timing note, and advisory text about change coupling and refactoring targets, all of which change with cache state and Git history. So `adopt --update` and the update PR judge derived different records for one tree and base, and the printed `adopt --update` step could not fix it. On the sealed copy, the earlier record held two `WARN Cache format upgraded`/`Graph cache` lines, and the fresh judge added the first-run `note: git churn analysis took` line. The Dart boundary gate that setup generates runs `dart-decimate` with no report; it gets dart-decimate's native report the same way. Its text holds summary counts (`Files: 3 | Edges: 1`) that change with any new file. The check, its metric and its thresholds stay the same.
How the adapter treats a gate:
- Only the combined scan (`fallow` with no subcommand) gets the report. `fallow dead-code`, `health`, `dupes` and `audit` write other report forms, so they stay as they are.
- A command that already names a JSON format keeps it. Another format (`-fcompact`, `--format human`) is replaced by `--format json`, so Fallow never sees two format options. A command that names `--output-file` keeps that file as its report path. A gate whose own report file lies outside its package stays as it is, as the report runner reads only files inside the package.
- Setup and update apply it to the shared gate group too, as the check loads that group like a package.
- A project's own `dart-decimate` gate stays as it is; only the generated `lint:boundaries` and `import-boundaries` forms change. The boundary gate checks imports alone, so the scheduler does not treat it as a coverage reader: it does not wait for the tests gate.
The report reader changes with it:
- A combined scan whose command selects no `dupes` analysis writes no clone section. An extra gate is now judged only on the analyses its command selects, so a clean `--only dead-code,health` scan passes. The reader takes the selection from the command that ran, so a package script's `--only` counts too. A gate that selects `dupes` still needs the section. The config refuses a package's required `dead-code-duplicates` gate whose `--only` leaves out dead code or clones, also behind a `uv run` or `bunx` launcher, as it already refuses `fallow audit` there. The reader still holds that gate's report to both sections, so a script that changes after the config check cannot drop one.
- The record keeps every finding of a combined scan, including a command from an SDK the repository requires; that scan fails on it. An audit report still leaves such a command out, as its gate takes it as provided.
- An analysis note that the gate refuses, such as `node-modules-missing`, no longer hides the findings. The record shows the findings, one line for the note, and `unreadable report`, so `adopt` refuses that gate until the scan is complete.
Non-goals: a filter list of tool log lines; a report for tools Hard Eng has no report reader for; a project's own command for such a tool. A tool whose text is one stable line per finding with no log or advisory lines, such as Ruff, keeps its text record; a tool joins this fix only if its text carries changing log or advisory lines (coordinator ruling, 15 Dec 2026).
Rollout notes: the two `HE-ENV-CONFIG` findings and the one `HE-NO-SWITCH-OFF` finding of the dry run go to the project's base branch; the ten Biome format files go to the speed plan.
Journeys: N/A — Hard Eng has no app UI; only gate commands and the debt record change.

## Sources + coverage

Sources: issue #1332, read in full; the coordinator's briefs of 15 Dec 2026, read in full; the rollout dry run notes and logs on this Mac (local only), read in full.
Reviewer: Passed — a second reader (round 1, the branch's first plan commit) found 10 gaps. Gaps 1 to 6 and 8 to 10 are fixed in this plan and its tests. Gap 7 (Ruff) is declined by the coordinator's cutoff above.
Deliverables: None

- Recorder and judge agree: In scope — A direct fallow gate records the same lines when only its log lines change
- The record does not move between update commits: In scope — an update moves a committed raw-line record to the report's finding
- Gates Hard Eng sets up with no report: In scope — The generated Dart boundary gate carries dart-decimate's native report
- Fallow's suppression advice recorded as debt: In scope — record holds no suppression advice from Fallow's text
- Cache rebuild between two Fallow versions: Proposal — leave a cache folder per Fallow version to the speed plan: it costs about 0.1 s per run, and Fallow names its cache folder only through the `FALLOW_CACHE_DIR` environment variable, which a gate command cannot carry; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `project_setup.strict_scanner_flags` upgrades older scanner gates on every setup and update, for each package and the shared group; `project_setup.adapt_boundaries` adds, upgrades or removes the generated Dart boundary gate; `fallow_report.validate_fallow` judges a Fallow report; `fallow_report.finding_lines` reads its findings; `debt.fingerprints` takes a gate's record from `PLACED_REPORTS` when the gate has a `fallow` or `dart-decimate` report, and from stdout lines when it has none.
Same cause: any gate with no report records raw stdout lines, so a tool that prints log lines makes its record unstable. The gates Hard Eng sets up with no report: JavaScript `format-lint`, `focused-tests`, `typing-style` (Biome), `types` (tsc), `lockfile` (Bun); Python `format`, `lint`, `complexity`, `annotations` (Ruff), `types` (Pyrefly), `dead-code` (Vulture), `lockfile` (uv); Dart `format`, `types-lint` (dart analyze), `lockfile`, and the added `lint:boundaries` (dart-decimate); Deno `format`, `lint`, `types`, `typing-style`, `lockfile`; Swift `format-lint`; the added `shellcheck` gate. Of these tools only dart-decimate has a report reader in Hard Eng, so only the Dart boundary gate changes. A project's own command stays as it is, except a direct `fallow` gate, which is this fault.
Single source: `fallow_report.add_fallow_report` gives a direct Fallow gate its report and path from the gate name; `dart_boundaries.boundary_gate` builds the generated Dart boundary gate with its report; `fallow_report.partial_required_scan` names what a required scan leaves out.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 15 Dec 2026 under the owner's standing goal: fix the faults that keep the rollout red.

## Acceptance + steps

- [x] Regression: A direct fallow gate with no report gets Fallow's native report, and a gate with its own report or a script is left as it is → `tests/test_gate_tools.py::test_a_direct_fallow_gate_without_a_report_gets_its_native_report` fails before the fix in `.hooks/project_setup.py` and passes after
- [x] Regression: A direct fallow gate records the same lines when only its log lines change → `tests/test_gate_tools.py::test_a_direct_fallow_gate_records_the_same_lines_when_only_its_log_lines_change` fails before the fix in `.hooks/project_setup.py` and passes after
- [x] Regression: A direct fallow gate's record holds no suppression advice from Fallow's text, so HE-NO-SWITCH-OFF has nothing to refuse in the debt file → `tests/test_gate_tools.py::test_a_direct_fallow_gate_records_no_suppression_advice` fails before the fix in `.hooks/project_setup.py` and passes after
- [x] Regression: The generated Dart boundary gate carries dart-decimate's native report, an older one gets it on update, a project's own one stays, and a covered one is still removed → `tests/test_gate_tools.py::test_the_dart_boundary_gate_carries_its_native_report` fails before the fix in `.hooks/project_setup.py` and passes after
- [x] Regression: A direct fallow gate that already names a format or an output file gets one JSON format option and keeps its output file → `tests/test_gate_tools.py::test_a_direct_fallow_gate_keeps_its_output_file_and_names_one_format` fails before the fix in `.hooks/fallow_report.py` and passes after
- [x] Regression: A clean `--only dead-code,health` scan passes through the gate runner, as a direct command and from a `bun run` package script, and the same scan with one function over the cyclomatic limit fails and records that finding → `tests/test_native_reports.py::test_a_clean_boundary_scan_passes_and_the_same_scan_over_a_limit_fails` fails before the fix in `.hooks/fallow_report.py` and passes after
- [x] Regression: The record keeps the unused dependency of a scan with no install and the SDK command of a combined scan, as many as Fallow's own text counts for the same scan → `tests/test_native_reports.py::test_the_record_keeps_every_finding_fallow_counts_in_its_text` fails before the fix in `.hooks/fallow_report.py` and passes after
- [x] Regression: A scan with an analysis note the gate refuses keeps its findings, and `adopt` refuses to record that gate → `tests/test_fallow_sdk.py::test_dead_code_debt_with_an_analysis_failure_is_never_read_as_old_findings` fails before the fix in `.hooks/debt.py` and passes after
- [x] Regression: The generated Dart boundary gate keeps `--boundary-violations` and records the violation by rule, importing file and forbidden file through the gate runner → `tests/test_native_reports.py::test_the_dart_boundary_gate_records_the_violation_by_rule_and_both_files` fails before the fix in `.hooks/project_setup.py` and passes after
- [x] Regression: For a Fallow and a Dart boundary gate, an update moves a committed raw-line record to the report's finding, `adopt --update` starts a schedule for it, and the update PR check passes → `tests/test_native_reports.py::test_an_update_moves_a_raw_line_record_to_the_report_lines_and_ci_accepts_it` fails before the fix in `.hooks/project_setup.py` and passes after
- [x] Regression: An update gives a direct fallow gate in the shared group its native report → `tests/test_native_reports.py::test_update_gives_a_shared_direct_fallow_gate_its_native_report` fails before the fix in `setup.py` and passes after
- [x] A Fallow subcommand gate keeps its command and gets no report → `tests/test_gate_tools.py::test_a_fallow_subcommand_gate_keeps_its_command`
- [x] The config refuses a required dead-code scan whose `--only` leaves out an analysis, with or without a launcher, the reader refuses its report without that section, and an extra scan passes on the analyses its command selects → `tests/test_native_reports.py::test_only_an_extra_scan_may_leave_out_an_analysis`
- [x] A scan that selects dead code still needs an entry-point count in its report → `tests/test_native_reports.py::test_a_scan_that_selects_dead_code_needs_an_entry_point_count`
- [x] Hook work at the final head: `session`, `stop`, `pre-push` and `guard` each have head counts at most the base counts, with the raw counts kept → N/A — a measurement, recorded in Verification
- [x] Before the PR: `challenge` is clean, the Complete check passes, and `pr-text` passes → N/A — release steps, recorded in Verification

Review declined: .hooks/project_setup.py:709 .hooks/command_words.py:181 a `uv run --no-sync fallow` gate keeps its text record :: Fallow is a Node tool and no Hard Eng setup writes that form; the adapter leaves such a gate as it was before this change, and the config check still reads its `--only`
Review declined: .hooks/fallow_report.py:169 .hooks/gate_config.py:327 a root package gate and a shared gate whose names differ only in punctuation get one report path :: two gates in one folder named `lint:boundaries` and `lint-boundaries` with different configs is not a form any setup writes or any installed project has; the check refuses the duplicate path loudly, so it cannot pass unseen
Review declined: .hooks/debt.py:677 .hooks/debt.py:714 .hooks/debt_update.py:280 .tests/test_fallow_sdk.py:158 `adopt --update` keeps a refused gate's old lines and succeeds :: this branch does not change that path; an update has always kept the old lines of a gate it cannot record, and an unreadable Fallow report already took it before this change
Review declined: .setup.py:795 the shared-group call also adds the required flags to other shared scanner gates :: the check already refuses a scanner gate without those flags in any group, so adding them to an older shared gate is the same repair that packages get; narrowing it would leave such a shared gate failing
Review declined: .hooks/fallow_report.py:166 .hooks/process_group.py:288 .hooks/debt.py:210 a relative output path through a symlinked `reports` folder leaves the package :: no setup writes such a folder or gate; the next check refuses the resolved path by name before Fallow runs, so the gate cannot pass unseen, and resolving links would need the project root in the adapter
Review declined: .hooks/gate_schedule.py:276 .hooks/gate_schedule.py:307 .tests/test_native_reports.py:183 a direct Fallow boundaries gate waits for the tests gate locally :: the combined scan runs `health`, which scores CRAP from a coverage file it finds, as Hard Eng's own Fallow gate does; starting it before the tests gate would score it from an old file or an estimate
Review declined: .hooks/reports.py:785 .hooks/gate_runner.py:340 .hooks/debt.py:544 tests/test_native_reports.py:220 a test setup script that rewrites the required Fallow script mid-run, and a known finding that fails the scan, keep a scan without clones :: it needs a project script that rewrites its own package file during the check; the failing-scan path reads findings as develop always did, and the config check refuses the incomplete script at load
Review declined: .hooks/fallow_settings.py:127 .hooks/tool_setup.py:214 a shared Fallow gate labelled with the package role `dead-code-duplicates` and `--only dead-code,health` fails as incomplete :: no setup writes that role on a shared gate, shared gates have their own roles, and develop already held every Fallow report to every section, so the change makes no such gate fail that passed before

## Baseline + execution

Result: Passed
Evidence: 2026-12-15, `python3 .hooks/hard-eng.py check --plan-stage Draft --base 467d95a42` on the starting code plus the branch's first plan commit: only the plan changed, so the secret scans ran; `secrets-history` and `secrets-files` passed. The run then refused that first plan's own structure (pending baseline, source and coverage rows, reviewer), which this plan repairs. On the test commit's tree with no fix, the first three regression tests failed by assertion: the direct gate's command has no `--format`; the two records differ by the `WARN Cache format upgraded` and `note: git churn analysis took` lines; the added Dart boundary gate has no report.
Execution: The task owner, this session.

## Risks + recovery

An upgraded gate now shows its findings from the report instead of Fallow's own text, as Hard Eng's other Fallow gate does, and on a pass the report is read for skipped analyses. The first update after this release rewrites the record of such a gate from text lines to findings; `adopt --update` on the update branch derives it, as for any update, and starts a schedule for the new lines beside the old one. Hard Eng's own Fallow gate now records a refused analysis note as `unreadable report`, so `adopt` refuses it until the install is complete; before, the whole record was that one line. Undo: revert the commits.

## ux_reference

N/A — no visible UI.

## Verification

Result: Passed
Evidence: 15 Dec 2026, on develop e5ee75758. The 11 Regression tests (17 cases) failed by assertion on the branch's test commit with no fix (17 of 17 `AssertionError`), and pass at the final code; the `bun run` script case added after the last review also fails by assertion there. At 9110b527c: the 47 test files that reach the changed code, 2,118 passed; Semgrep `performance.yaml` (12 rules) and `python.yaml` (1 rule) on the 9 changed hook files, 0 findings. `challenge`: 7 rounds with findings, each fixed or declined above; clean at a23fbc44d; the review of the Complete plan then moved the `bun run` script proof onto the gate runner. `pr-text --body-file` passed.
E2E: N/A — the update tests run the real update, `adopt --update` and check commands on a committed fixture project; the two-run sealed-copy proof is the required remote proof under Delivery.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call.
Retro: #1332 escaped to develop because no update test used a tool that prints log lines, so the recorder and the judge never differed in a test; the tests gate should have caught it → `tests/test_gate_tools.py::test_a_direct_fallow_gate_records_the_same_lines_when_only_its_log_lines_change` and `tests/test_native_reports.py::test_an_update_moves_a_raw_line_record_to_the_report_lines_and_ci_accepts_it`, which fail by assertion on the test commit before the fix; the second reader's 9 accepted gaps → the Regression rows above; review findings on an incomplete required scan, a script's or launcher's `--only`, an `--only` inside a file name and a `null` entry count → `tests/test_native_reports.py::test_only_an_extra_scan_may_leave_out_an_analysis` and `tests/test_native_reports.py::test_a_scan_that_selects_dead_code_needs_an_entry_point_count`; file length and type errors while building → the file-length and types gates, caught before each commit; `validate_fallow` over the complexity limit → the complexity gate, caught by the Complete check; more stop work from a top-level import → hook work, caught before the push; the order-dependent native tools test → develop fixed it in its own commit; a full disk during a test run → None — temp data of other live sessions; the push hook refused a Ready plan → None — the sealed-copy proof is the required remote proof under Delivery.
Delivery target: Merge
Delivery: Pending — required remote proof: on the sealed copy of an installed project, phase C runs on two pushed revisions of this branch with an update commit between, and the `lint:boundaries` record is identical, with no HE-DEBT-SHRINK-ONLY record mismatch; the update proof reads only published revisions. Then a PR into develop with `Closes #1332`, merged by the coordinator. Branch `fix/rollout-faults`, rebased on develop e5ee75758.
