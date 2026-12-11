# The Semgrep gate store cuts CI time on pull requests in big projects, and the CI mutation report leaves CI

Status: Ready

## Outcome + scope

A CI check of a pull request leaves out the files that passed before under the same rules, tool and bytes, also in a fresh tool environment, also when the exclude list would pass its byte limit, and also on the first run of a new pull request when the runner names a kept store folder. The report-only mutation run leaves CI. Nothing that blocks a PR changes: the same findings and the same pass or fail. Non-goals: the GitLab cache step, the local `mutation` command and the local pre-push mutation report.
Journeys: N/A — no user-facing journey; CI time and a CI log line change.

## Sources + coverage

Sources: the coordinator's task brief in this session (goal, evidence from 6 PR CI jobs of one big private project, parts 1 to 4), read in full
Reviewer: N/A — one source, read in full by the builder.
Deliverables: None

- Per-file cut in a second run in a fresh tool environment: In scope — A second check leaves out the files that passed in the first, also when the registry serves a rule pack in its other form
- Why some CI jobs wrote no store folder: In scope — A check that ends before a cached gate passes writes no store folder
- Scan only the files not yet passed when the exclude list passes its byte limit: In scope — Past the exclude byte limit, the scan names only the files not yet passed, with the same findings as a whole scan
- Reach for a new PR through a runner-named kept folder: In scope — A runner-named kept folder holds the store per repository, and the workflow skips the cache steps
- Remove the CI mutation report: In scope — The CI job runs no mutation report; the local command and pre-push keep theirs
- Nothing that blocks a PR changes: In scope — Past the exclude byte limit, the scan names only the files not yet passed, with the same findings as a whole scan

## Repository context

Owners: `.hooks/gate_cache.py` (keys, store folder, the left-out scan); `.hooks/hot_paths.py` (`semgrep_options`, `rules_skipping`, `semgrep_retry_command`); `.github/hard-eng.yml` with `.hooks/ci_setup.py` and `.hooks/shards.py` (the shipped workflow and its generators); `.hooks/mutation.py` and `.hooks/process_group.py` (the CI mutation report).
Same cause: the rules key hashed a registry pack's raw bytes, and the registry's CDN serves one pack as YAML or as JSON; `rule_material` is the only place that hashes a fetched pack. The other key parts were checked in Docker runs (Verification) and did not change. The retry scan (`semgrep_retry_command`) already names files with anchored `--include`; part 2 reuses its spelling.
Single source: the literal path spelling for a Semgrep pattern has one owner, `hot_paths.glob_literal`, which replaced three copies (child excludes, retry includes, generated-file excludes); the store folder has one owner, `gate_cache.store`; the restore and save steps have one owner, the template `.github/hard-eng.yml`, which `ci_setup.migrate_gate_record` and `shards` copy.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder (this session): parts 1 to 4, one commit per fix, failing test first; no push and no PR.

Review declined: .hooks/gate_cache.py:425 a gate with its own `--include` still hashes the files it did not scan and writes their record, which its include cut never reads :: it costs one hash per unscanned file on a passing run of a rare gate form, and the record is correct.

## Acceptance + steps

- [x] A second check leaves out the files that passed in the first, also when the registry serves a rule pack in its other form → `tests/test_gate_cache.py::test_one_pack_served_as_yaml_or_as_json_gives_one_key` failed before the fix (the YAML and the JSON form of one pack gave two keys) and passes after it, and a pack with other rules still gives another key; on the real responses saved this session, p/python and p/default came back as YAML (`text/yaml`, a CDN cache hit) and about 90 minutes later as JSON with a `missed` count, with equal rules: their bytes differ and their rule hashes are now equal. The tool key is not the cause: two fresh uv caches on Linux with Python 3.12 gave the same 67 RECORD hashes, as uv writes a shebang with no path.
- [x] A check that ends before a cached gate passes writes no store folder → N/A — a fact of develop, not a fault: two Docker checks that stopped before their gates (no PRODUCT.md, no Bun) left no store folder; `tests/test_gate_cache.py::test_a_failed_run_records_nothing_so_the_next_run_scans_every_file` already proves a failed gate records nothing.
- [x] Past the exclude byte limit, the scan names only the files not yet passed, with the same findings as a whole scan → `tests/test_gate_cache.py::test_past_the_exclude_limit_the_scan_names_only_files_not_yet_passed` failed before the fix (the scan named no file) and passes after it; `tests/test_gate_cache.py::test_past_the_exclude_limit_a_listed_name_that_is_no_file_scans_every_file` and `tests/test_gate_cache.py::test_past_the_exclude_limit_a_scan_with_its_own_include_scans_every_file` hold the whole scan for a listed name that is no file and for a scan with its own include; a file that an earlier scan was offered and did not scan, with the same bytes, rules and ignore files, is left out of the include list: the same test failed again before that step (40 listed notes that Semgrep never scans pushed the include list past the limit, so the gate scanned every file) and passes after it, and `tests/test_gate_cache.py::test_past_the_exclude_limit_a_changed_ignore_file_scans_every_file` holds that a changed ignore file drops that record; `tests/test_semgrep_cache_scan.py::test_a_cut_scan_finds_what_a_whole_scan_finds`, for a root package and for a sub-folder package, runs real Semgrep 1.187.0 on a fixture with a gitignored file and a `.semgrepignore`d file that both hold a finding, then a finding in a changed file, then the ignore line removed and a new file with a finding, then a rules change that adds a finding in an unchanged file: at each step the cut scan and the whole scan give the same pass or fail and the same findings.
- [x] A changed ignore file in the package, or a changed file that one of its `:include` lines names, scans every file, so a newly ignored file is never the only scanned source → `tests/test_gate_cache.py::test_a_changed_ignore_file_in_the_package_scans_every_file` (both cases) failed before the fix (the scan left the other files out) and passes after it.
- [x] Past the byte limit, a scan that reads files Git does not list (`--no-git-ignore`, a target outside the folder, an unlisted target) keeps the whole scan → `tests/test_gate_cache.py::test_past_the_exclude_limit_a_scan_with_its_own_include_or_unlisted_reach_scans_every_file[--no-git-ignore]` failed before the fix and passes after it.
- [x] Round 1 review fix: a Semgrep gate whose scan may read files Git does not list (`--no-git-ignore`, no `scan` word, a target outside the folder) is never cached, as its key cannot name those files → `tests/test_gate_cache.py::test_a_scan_that_reads_files_git_does_not_list_is_never_skipped` (3 cases) failed before the fix (the second run skipped the gate) and passes after it.
- [x] Round 1 review fix: `-f` names a rule source, not a target → `tests/test_gate_cache.py::test_a_config_given_with_its_short_flag_is_a_rule_source_not_a_target` failed before the fix and passes after it.
- [x] Round 1 review fix: the include list limit counts encoded bytes, so a path with non-ASCII letters cannot pass the argument size limit → `tests/test_gate_cache.py::test_past_the_exclude_limit_the_include_list_counts_bytes_not_characters` failed before the fix and passes after it.
- [x] Round 1 review fix: only a `.semgrepignore` reads `:include` lines; in a `.gitignore` the same line is a pattern → `tests/test_gate_cache.py::test_an_include_line_in_a_git_ignore_file_is_a_pattern_not_a_named_file` failed before the fix and passes after it.
- [x] Round 1 review fix: the retry's uncut command is a required argument with no fallback, as its one caller always gives it → N/A — removes an unused default, no behaviour change; `tests/test_gate_cache.py` and the gate runner tests passed (110).
- [x] Round 1 review fix: an update adds the kept-store skip to every record step (also a second job's), joined to the step's whole condition before any comment, and a step with no condition gets the skip as its condition → `tests/test_shard_workflow.py::test_every_record_step_gains_the_skip_inside_its_own_condition` failed before the fix (only the first step gained it, appended after `||` and after a comment) and passes after it.
- [x] Round 1 review fix: the next-wave plan marks its CI mutation report rows superseded by this plan → N/A — plan text, no code.
- [x] Round 2 review fix: a Semgrep call with no `scan` word that reads only listed files reuses its pass → `tests/test_gate_cache.py::test_a_scan_with_no_scan_word_that_reads_only_listed_files_reuses_its_pass` failed before the fix (two scans) and passes after it; the same form with `--no-git-ignore` still scans each time.
- [x] Round 2 review fix: the non-ASCII include test spreads its name over two folders, so no name part passes the 255-byte Linux limit → `tests/test_gate_cache.py::test_past_the_exclude_limit_the_include_list_counts_bytes_not_characters` failed with the old character count and passes with the byte count.
- [x] Round 2 review fix: `impact` names a kept gate store also when it reuses a proven check → `tests/test_ci_setup.py::test_impact_names_a_kept_gate_store_so_the_workflow_skips_the_cache_steps` failed before the fix (no `gate_store=kept` after `proven=true`) and passes after it.
- [x] Round 2 review fix: the kept-store skip reads a quoted or block condition whole and writes it as one quoted line, and a blank line inside a step no longer ends the step → `tests/test_shard_workflow.py::test_every_record_step_gains_the_skip_inside_its_own_condition` failed before the fix and passes after it.
- [x] A time-out retry after a cut scans only the late files → `tests/test_gate_cache.py::test_a_time_out_retry_after_an_include_cut_names_only_the_late_file` failed before the fix (the retry also named the kept file and the other changed file) and passes after it.
- [x] The cut's log line counts only files with a stored pass → `tests/test_gate_cache.py::test_past_the_exclude_limit_the_scan_names_only_files_not_yet_passed` failed before the fix (85 of 88, which counted files Semgrep never scanned) and passes after it (41 of 88, and 44 more not scanned).
- [x] A runner-named kept folder holds the store per repository, and the workflow skips the cache steps → `tests/test_gate_cache.py::test_a_kept_store_folder_holds_one_folder_per_repository`, `tests/test_ci_setup.py::test_impact_names_a_kept_gate_store_so_the_workflow_skips_the_cache_steps` and `tests/test_shard_workflow.py::test_installed_record_steps_gain_the_skip_for_a_kept_store_once` failed before the fix and pass after it; `tests/test_shard_workflow.py::test_only_the_job_that_runs_the_cached_gates_keeps_their_record_and_saves_it_after_a_failure` holds the new step conditions. An update keeps installed record steps as the project set them and adds only the skip: `tests/test_shard_workflow.py::test_customised_record_steps_keep_their_settings_and_gain_the_skip` failed before the fix (a custom cache key went back to the template's) and passes after it. The README states that every job that can write to the kept folder must be trusted to give gate verdicts.
- [x] The CI job runs no mutation report; the local command and pre-push keep theirs → `tests/test_mutation.py::test_the_ci_job_runs_no_mutation_report` failed before the change (the report ran once) and passes after it; the other 107 tests in `tests/test_mutation.py`, `tests/test_push_check.py` and `tests/test_skill_links.py` pass.
- [x] The workflow reference states that no push or CI job prints the mutation report under `"ci"` → N/A — an agent judge run, not a test: agent question case `ci-mutation-report` with `--judge`: PASS on Claude and on Codex; the Writing Great Skills Reader's points were fixed first (the `It` with no clear subject, `locally`, the pre-push word order in he-ship `checks.md`, and the README sentences on the runner variable and the `"ci"` mutation case).

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop 39dba84f0, the branch point: its `Hard Eng`, `Canary`, `PR text` and `Release source` runs on develop concluded success (`gh run list --branch develop`).
Execution: One builder (this session), parts in order 1, 2, 3, 4, one commit per fix; the parent runs `hook_work.py` and the Complete check on the joined branch; each code-defect review runs through `challenge`.

## Risks + recovery

A cut scan that names less than a whole scan reads would miss a finding: the include route names every listed file not yet passed, keeps the whole scan for a listed name that is no file, for a scan with its own include and for an include list past the byte limit, and leaves ignore handling to Semgrep; the real-Semgrep test compares findings with a whole scan. A file that a parallel gate writes after the cache plan, in a folder that Git does not ignore, is not named, as it was not listed. A kept folder is written by every job on that runner, so a job can plant a pass record for a later job, as it can already change the runner's kept tool caches; set it only on a runner whose jobs are trusted to that level. Concurrent jobs of one repository may each write the per-file record, and the last write wins; a lost entry means a file is scanned again. The GitLab template keeps its cache step: with the variable set, that cache only saves an empty path. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a CI log line and CI time change.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — a CI gate's speed and log, proved by the Docker two-run reproduction and the tests above.
Real service: N/A — no outside service is called by the change; the real Semgrep registry is read only by the Docker reproduction.
AI calls: N/A — no AI call.
Retro: Pending.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
