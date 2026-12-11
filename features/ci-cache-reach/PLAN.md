# The Semgrep gate store cuts CI time on pull requests in big projects, and the CI mutation report leaves CI

Status: Ready

## Outcome + scope

A CI check of a pull request leaves out the files that passed before under the same rules, tool and bytes, also in a fresh tool environment, also when the exclude list would pass its byte limit, and also on the first run of a new pull request when the runner names a kept store folder. The report-only mutation run leaves CI. Nothing that blocks a PR changes: the same findings and the same pass or fail. Non-goals: the GitLab cache step, the local `mutation` command and the local pre-push mutation report.
Journeys: N/A — no user-facing journey; CI time and a CI log line change.

## Sources + coverage

Sources: the coordinator's task brief in this session (goal, evidence from 6 PR CI jobs of one big private project, parts 1 to 4), read in full
Reviewer: N/A — one source, read in full by the builder.
Deliverables: None

- Per-file cut in a second run in a fresh tool environment: In scope — A second check in fresh tool environments leaves out the files that passed in the first
- Why some CI jobs wrote no store folder: In scope — A check that ends before a cached gate passes writes no store folder
- Scan only the files not yet passed when the exclude list passes its byte limit: In scope — Past the exclude byte limit, the scan names only the files not yet passed, with the same findings as a whole scan
- Reach for a new PR through a runner-named kept folder: In scope — A runner-named kept folder holds the store per repository, and the workflow skips the cache steps
- Remove the CI mutation report: In scope — The CI job runs no mutation report; the local command and pre-push keep theirs
- Nothing that blocks a PR changes: In scope — Past the exclude byte limit, the scan names only the files not yet passed, with the same findings as a whole scan

## Repository context

Owners: `.hooks/gate_cache.py` (keys, store folder, the left-out scan); `.hooks/hot_paths.py` (`semgrep_options`, `rules_skipping`, `semgrep_retry_command`); `.github/hard-eng.yml` with `.hooks/ci_setup.py` and `.hooks/shards.py` (the shipped workflow and its generators); `.hooks/mutation.py` and `.hooks/process_group.py` (the CI mutation report).
Same cause: Part 1 cause and every other key part searched: see Verification. The retry scan (`semgrep_retry_command`) already names files with anchored `--include`; part 2 reuses its spelling.
Single source: the anchored include spelling has one owner in `hot_paths`; the store folder has one owner, `gate_cache.store`; the restore and save steps have one owner, the template `.github/hard-eng.yml`, which `ci_setup.migrate_gate_record` and `shards` copy.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder (this session): parts 1 to 4, one commit per fix, failing test first; no push and no PR.

## Acceptance + steps

- [ ] A second check in fresh tool environments leaves out the files that passed in the first → `tests/test_gate_cache.py::test_a_second_run_in_a_fresh_tool_environment_leaves_out_files_that_passed` fails before the fix and passes after it; a Docker Linux run (uv 0.13.13, Python 3.12, CI=true) of two real checks prints the `Semgrep cache:` line in the second.
- [ ] A check that ends before a cached gate passes writes no store folder → N/A — a CI log fact, not a code fault; the Docker run and the reason are recorded in Verification.
- [ ] Past the exclude byte limit, the scan names only the files not yet passed, with the same findings as a whole scan → `tests/test_gate_cache.py::test_past_the_exclude_limit_the_scan_names_only_files_not_yet_passed` fails before the fix; `tests/test_semgrep_cache_scan.py::test_a_named_file_scan_finds_what_a_whole_scan_finds` runs real Semgrep on a fixture with an ignored file, a finding in a changed file and a finding in an unchanged file after a rules change.
- [ ] A runner-named kept folder holds the store per repository, and the workflow skips the cache steps → `tests/test_gate_cache.py::test_a_kept_store_folder_holds_one_folder_per_repository` and `tests/test_ci_setup.py::test_the_record_steps_skip_when_the_runner_names_a_kept_store` fail before the fix and pass after it.
- [ ] The CI job runs no mutation report; the local command and pre-push keep theirs → `tests/test_mutation.py::test_the_ci_job_runs_no_mutation_report` fails before the change and passes after it; the local mutation tests still pass.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop 39dba84f0: the branch point of this builder; its last develop CI run passed (coordinator's brief).
Execution: One builder (this session), parts in order 1, 2, 3, 4, one commit per fix; the parent runs `hook_work.py` and the Complete check on the joined branch; each code-defect review runs through `challenge`.

## Risks + recovery

A key that names less than the scan reads would pass a file the rules would now flag; each key change keeps every input the scan reads, and the tests compare findings with a whole scan. A kept folder shared by two repositories would mix stores; the store takes one subfolder per repository. Undo: revert the commits.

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
