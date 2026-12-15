# A gate whose exact inputs already passed does not run again

Status: Complete

## Outcome + scope

The security gate (Semgrep) and the uv freshness gate keep a content-addressed record of their passes. A whole-gate hit skips the gate and prints the gate and its key. A Semgrep miss scans only the files that have no pass for the same rules, tool and bytes. CI keeps the record in the platform cache, so a PR reads its base branch's passes. No check is skipped, sampled or weakened: any input that the key cannot name means the gate runs. Non-goals: caching any other role, a new queue, any change to the gate order or to what a gate reports.

## Sources + coverage

Sources: the builder brief for this task, read in full. It quotes research item 1 (Semgrep 36 to 146 s and Freshness 20 to 85 s per PR, measured).
Deliverables: None
Reviewer: N/A — one small source, the builder brief.

- Content key over the command, config, tool bytes, input files and environment: In scope — A changed rule pack or rules file forces a full scan
- Only a pass is cached (since `features/semgrep-reuse`, also the clean files of a Semgrep run that failed only on named time-outs): In scope — A failed earlier run records nothing, so the next run scans every file; since `features/semgrep-reuse` this holds for a run with a finding, an error or a time-out that names no file
- Per-file cache where results and rules are per file, proven on real runs: In scope — A real cached merge gives the same findings as a fresh scan, including a file that changes a finding
- Local store under the git common dir, atomic writes, corrupt or foreign entries ignored: In scope — A corrupt or foreign entry is ignored
- CI platform cache keyed so a PR reuses its base branch's results: In scope — Only the CI job that runs the cached gates keeps their record; shard jobs do not
- One printed line per cached skip, naming the gate and the key: In scope — An unchanged tree skips the scan and prints the gate and its key
- Security and secret-history gates keep their strength: In scope — Changed tool bytes force a full scan
- Secret scans and lint cached per file: In scope — A role outside the cached set always runs, secret scans included
- No hook pays when no gate runs: In scope — A hook that runs no cached gate never loads the cache
- Replay proof on this repository and one installed project: In scope — Replays on this repository and one installed project: first run, unchanged run, run after one file change
- Tests for a changed input file, tool bytes, config, environment and a failed run: In scope — A changed environment forces a full scan

## Repository context

Owners: `run_gate` and `run_limited_gate` in `.hooks/gate_runner.py` (the gate run and its verdict); `semgrep_report.py` (the report checks); `freshness.py` (the day-floored verdict); `.github/hard-eng.yml` and `ci_setup.py` (the shipped workflow); `gitlab_ci.py` (the GitLab file). New owner: `.hooks/gate_cache.py` (the key, the store and the Semgrep file plan). `gate_runner.py` is near the 1000-line limit, so it gets only short calls.
Same cause: N/A — a new cache for speed, not a bug fix: every PR scanned every file again because nothing recorded a pass by content. `compiler_twin.py` already reuses a result within one run by byte identity; this change reuses it across runs.
Single source: one store in the git common folder (`hard-eng/gate-cache`), shared by worktrees; in CI the same folder is the platform cache path.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The owner asked for the fastest CI with no check weakened, in the brief for this task.
Decisions:

1. Cached roles: `security` when it runs Semgrep through the managed `uvx semgrep@<pin>`, and `freshness` when its tool is uv. Bun and Poetry use a live clock, Dart can ask a live resolver, and the Deno inputs are not named here, so those run each time. Every other role runs as before. Secret scans are not cached: the file scan took 1.0 s and the history scan 0.8 s on the installed project, so a cache there has no measured gain, and the history scan reads commits, not files. Ruff lint and format take about 1 s, so a cache there has no measured gain.
2. Semgrep key K = SHA-256 over: the format number; the final command, with each local `--config` path replaced by the SHA-256 of its bytes and the `--jobs` value left out; the bytes of each registry pack, fetched from the URL Semgrep uses (`SEMGREP_URL` or `https://semgrep.dev`, `/c/<pack>`) with Semgrep's own User-Agent (a proxy capture showed the same bytes as Semgrep's own fetch); the SHA-256 of every `RECORD` file in the uvx environment that the command resolves to (each `RECORD` lists the SHA-256 of every file of its package, `semgrep-core` included); the bytes of every hook module in `.hooks`, since the verdict runs through many of them (`reports.py`, `gate_runner.py`, `source_scan.py` and more), so a Hard Eng update scans once in full (about 14 ms to hash, once per check); every `SEMGREP_` variable. Not cached when: a Semgrep login token is set, a config is neither a local file nor a registry pack, `--pro`, `--project-root` or `--baseline-commit` is given, the gate has a debt record, the run is related-only, a shard or a recording, or a fetch fails.
3. Whole-gate key W = K plus the name and content SHA-256 of every file that Git lists in the package folder. A hit is one file read. A hit prints `PASS <gate> (inputs unchanged since a passing run, cache key <W>; elapsed 0.000s)` after the usual `CHECK` line, and skips the time record, the memory record and the debt judge.
4. A Semgrep miss passes Semgrep one anchored `--exclude` for each listed file whose recorded SHA-256 matches. A file the record does not know is scanned. Semgrep ignores excludes for files named as targets, so those always scan. The smallest recorded file with content stays in the scan, so every report still holds a scan of source and its checks; with no such file the scan runs in full. When the excludes would pass 200 KB of arguments, the scan runs in full.
5. A record is written only when the gate passes after the debt judge and the time limit. A file is recorded when the report scanned it with no partial-parse line and no timeout, its bytes are the same after the scan as before, and the registry packs fetched again after the scan match the key. W is written only when every scanned file is a listed file and no file was partly parsed, so a skip never hides a printed gap. A scan that left files out records no time and no memory peak, so the limits and memory bookings stay those of full scans.
6. Freshness key = the gate entry (command and holds), the bytes of every `pyproject.toml`, `uv.lock`, `uv.toml` and `.python-version` that Git lists in the package folder or that sits in a parent folder up to the repository root (uv reads a workspace above the package), the cutoff day, the tool binary bytes, the registry variables and every hook module. A yank inside the same day is not seen until the next day: a stated limit, the same one the day floor already has.
7. Store: `<git common dir>/hard-eng/gate-cache/`, one JSON file per whole-gate key and one per Semgrep key. Writes go to a temporary file and `os.replace`. An entry whose format or key does not match is ignored. A write removes entries older than 14 days.
8. CI: the job that runs the cached gates (the one job, or `checks` when tests are sharded) restores and saves the store with `actions/cache` v6.1.0, keyed by OS and commit, with the OS prefix as restore key, so a PR reads the newest record of its own branch, then of its base branch. GitHub saves a cache only when the job passes. Shard jobs run no cached gate, so the split leaves the step out of them. An installed workflow gains the step on update, before its first `Run required checks` step; a customised workflow without that step is left as it is. GitLab keeps the same folder in the job cache, keyed by branch with the default branch as fallback key. GitLab keeps protected-branch caches apart by default, so a merge request may not read the default branch's record there: a stated limit.

## Acceptance + steps

- [x] An unchanged tree skips the scan and prints the gate and its key → `tests/test_gate_cache.py::test_an_unchanged_tree_skips_the_scan_and_prints_the_gate_and_its_key`
- [x] A changed input file is scanned; each unchanged file but the smallest is left out → `tests/test_gate_cache.py::test_a_changed_file_is_scanned_and_each_unchanged_file_but_the_smallest_is_left_out`
- [x] A scan that leaves files out keeps the time and memory record of full scans → `tests/test_gate_cache.py::test_a_scan_that_leaves_files_out_keeps_the_time_and_memory_record_of_full_scans`
- [x] A file that changes a finding fails after a cached pass → `tests/test_gate_cache.py::test_a_file_that_changes_a_finding_fails_after_a_cached_pass`
- [x] A changed hook module, not only the Semgrep report module, runs the gate again; since `features/semgrep-reuse`, files that passed with the same rules, tool and bytes stay out of that scan → `tests/test_gate_cache.py::test_a_changed_hook_module_runs_the_gate_but_leaves_out_files_that_passed`
- [x] Changed tool bytes force a full scan → `tests/test_gate_cache.py::test_changed_tool_bytes_scan_every_file` and `tests/test_gate_cache.py::test_a_changed_scanner_dependency_changes_the_rules_key` (since `features/semgrep-reuse-repair`, the tool is keyed by each package's name and version)
- [x] A changed rule pack or rules file forces a full scan → `tests/test_gate_cache.py::test_a_changed_rule_set_scans_every_file`
- [x] A changed environment forces a full scan → `tests/test_gate_cache.py::test_a_changed_semgrep_variable_scans_every_file`
- [x] A failed earlier run records nothing, so the next run scans every file; since `features/semgrep-reuse` this holds for a run with a finding, an error or a time-out that names no file → `tests/test_gate_cache.py::test_a_failed_run_records_nothing_so_the_next_run_scans_every_file`
- [x] A corrupt or foreign entry is ignored → `tests/test_gate_cache.py::test_a_corrupt_or_foreign_entry_is_ignored`
- [x] Rules that change during the scan record nothing → `tests/test_gate_cache.py::test_rules_that_change_during_the_scan_record_nothing`
- [x] A partly parsed file is never left out and never skips the gate → `tests/test_gate_cache.py::test_a_partly_parsed_file_is_never_left_out_and_never_skips_the_gate`
- [x] A debt record or a login token runs the whole scan → `tests/test_gate_cache.py::test_a_debt_record_or_a_login_token_runs_the_whole_scan`
- [x] A scan whose result reads more than the named inputs (`--baseline-commit`, `--pro`, `--project-root`) is not cached → `tests/test_gate_cache.py::test_a_scan_whose_result_reads_more_than_the_named_inputs_is_not_cached`
- [x] Freshness runs again on a new day, a changed lockfile or a changed index → `tests/test_freshness_cutoff.py::test_freshness_runs_again_on_a_new_day_or_a_changed_lockfile_or_index`
- [x] Freshness of a workspace member runs again when the workspace lockfile above it changes → `tests/test_freshness_cutoff.py::test_freshness_of_a_workspace_member_runs_again_when_the_workspace_lockfile_changes`
- [x] A role outside the cached set always runs, secret scans included → `tests/test_gate_cache.py::test_a_role_outside_the_cached_set_always_runs`
- [x] A skip belongs to the gate run that decided it, since two gates may share a path and name → `tests/test_gate_cache.py::test_a_skip_belongs_to_the_gate_run_that_decided_it`
- [x] A hook that runs no cached gate never loads the cache → `tests/test_gate_cache.py::test_a_hook_that_runs_no_cached_gate_never_loads_the_cache`
- [x] A change behind a listed link runs the gate → `tests/test_gate_cache.py::test_a_change_behind_a_listed_link_runs_the_gate`
- [x] A docs-only change keeps a file with content in the scan, so the report still holds source → `tests/test_gate_cache.py::test_a_docs_change_keeps_a_file_with_content_in_the_scan`
- [x] Only the CI job that runs the cached gates keeps their record; shard jobs do not; since `features/semgrep-reuse` it saves the record after a failure too → `tests/test_shard_workflow.py::test_only_the_job_that_runs_the_cached_gates_keeps_their_record_and_saves_it_after_a_failure`
- [x] An installed workflow without the record gains it once on update → `tests/test_shard_workflow.py::test_an_installed_workflow_without_the_record_gains_it_once`
- [x] The GitLab job that runs the cached gates keeps their record → `tests/test_gitlab_ci.py::test_the_gitlab_job_that_runs_the_cached_gates_keeps_their_record`
- [x] A real cached merge gives the same findings as a fresh scan, including a file that changes a finding → N/A — a real-tool comparison outside the suite, recorded in Verification (tests never call the registry)
- [x] Replays on this repository and one installed project: first run, unchanged run, run after one file change → N/A — replays outside the suite, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: on `feat/gate-cache` at 2e0e6d85b, before the first edit, 301 of 305 focused tests passed (`tests/test_semgrep_rescan.py`, `tests/test_runner.py`, `tests/test_freshness.py`, `tests/test_debt.py`, `tests/test_check_signals.py`, `tests/test_compiler_twin.py`). The 4 failures do not touch this change: 3 in `tests/test_runner.py` fail with `KeyError: 'checks'` in `.hooks/perf_split.py`, which is new on the base branch and not on `develop`; `tests/test_check_signals.py::test_a_stopped_check_says_that_it_was_stopped` fails with "gate did not start", also outside the sandbox at the base commit; cause not known. CI runs these 4 tests on this branch, so the tests gate fails there until the base branch fixes them. The new test file failed at import before the new module existed.
Execution: one builder; store and key first, then the Semgrep file plan, then freshness, then CI, then the replays.

## Risks + recovery

- The registry could change between the key fetch and Semgrep's fetch. The fetch after the scan must match, or nothing is written.
- Many excludes could slow Semgrep. Measured on this repository: 549 excludes, 5.9 s against 24.2 s for the full scan.
- Recovery: revert the commits; delete `.git/hard-eng/gate-cache`. An old record is ignored by a new format number.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Real Semgrep, this repository: a scan that leaves recorded files out gave the same findings and coverage as a fresh full scan in 5 of 5 steps, with 2 real findings. Real Semgrep, a sub-package of an installed project: 5 of 5 steps agree, the prefixed excludes left the files out, and a real finding showed in a new file and in a recorded file. Replays of this repository: first run 41 s (Semgrep 23.0 s); unchanged 19 s (Semgrep skipped in 1.3 s, freshness skipped); one test file changed 25 s (551 of 3478 files left out, Semgrep 7.2 s); one hook file changed 43 s (Semgrep in full, 24.4 s). Replays of an installed project: after one source change Semgrep fell from 33.4 s to 7.0 s, and the sub-package gate from 10.9 s to 0.6 s (skipped). The project replays ran hooks from before 9c5045f01, which widened the key to every hook module; the replays of this repository ran the final hook code. The tool key was the same from two fresh uv caches on x86_64 Linux with Python 3.12, so CI can reuse a recorded pass. Hook timing against the base hooks, compiled, order swapped each pair, 2 rounds, medians base then new: `import gate_times` 16.71 and 16.74 ms, 14.65 and 14.40 ms; `import gate_config` 12.52 and 12.22 ms, 11.30 and 11.37 ms; `import gate_runner` 44.01 and 43.98 ms, 43.91 and 43.98 ms (40 runs each); the Stop hook on a clean tree 89.54 and 89.67 ms, 93.98 and 93.98 ms (40 runs); the pre-push hook with its secret history gate 2274 and 2169 ms, 2300 and 2258 ms (30 runs; an earlier pair of rounds was not valid, as other work loaded the Mac). Both hooks load the same modules as the base (110 for Stop, 238 for pre-push), and neither loads the cache. A run of the Semgrep gate pays for its key: on this repository the registry packs took 230 to 309 ms, the tool identity 49 to 302 ms, the hook modules 7 to 31 ms and the 3478 listed files 219 to 292 ms. A miss fetches the packs again after the scan. So a full scan after a Hard Eng update or a rule change takes about 1 s more than before. The brief asks that a hook that runs gates pays at most one stat per cached gate; this change does not meet that, and the coordinator decides. The Stop hook runs a quick check, which runs no cached role, so it never loads the cache. A check that runs freshness loads the cache module (0.6 ms, compiled) and hashes the hook modules and uv files; the freshness skip took 0.21 s locally, against 0.19 to 0.42 s for a real run, so the local gain is none and the gain is in CI. Complete check against `origin/develop`, two runs: both passed 18 of 18 local gates; performance, tests and security are left to CI. The second run skipped freshness with `PASS freshness (inputs unchanged since a passing run, cache key 1ebf3019…; elapsed 0.179s)`, against 0.305 s when it ran. Focused tests (133 files naming the touched modules): 5273 passed, 4 failed; the same 4 fail on the base branch (3 with `KeyError: 'checks'` in `perf_split.py`; `test_a_stopped_check_says_that_it_was_stopped` also fails outside the sandbox at the base commit). Static gates: 16 of 16 pass. Hot paths: 0. Semgrep performance rules on the 7 touched hooks: 0.
E2E: N/A — no user journey changes; the proof is the replay of real check runs.
Real service: Passed — Semgrep registry: a logging proxy behind `SEMGREP_URL` showed Semgrep 1.187.0 asks `/c/p/python` and `/c/p/javascript` with the User-Agent `Semgrep/1.187.0 (command/scan)`; a plain fetch of `/c/p/python` returned the same bytes (SHA-256 e3c25cf9…). Tests fake the registry at `registry_pack`.
Retro: No repeated failure. Two faults reached the replays: a test file passed 1000 lines and a test stand-in failed the types gate. Both were fixed in their own commits; run the types gate on new tests before a replay.

Delivery target: Merge
Delivery: Pending — the builder does not push; the coordinator ships it.
