# Speed harness: faster Stop, CI and agent loops, and cost rules for every installed project

Status: Draft

## Outcome + scope

Hard Eng's Stop check, CI and agent repair loop get measurably faster and leaner, and installed projects get DB, API, offline and device budget rules through `update-pr` and `adopt`. Each slice is one PR with its own measured before and after multiplier. Non-goals: weaker rules, lower budgets, less coverage, fewer assertions, slower hooks, new frameworks, a warm runner image, and checks for niche cases. A 100x total is not promised: the measured end-to-end gains are about 3x for Stop, 1.3x to 1.5x for PR CI wall time and about 6x for failure text. Larger local gains (up to 50x) apply to single gates. [Baseline](baseline.md) · [Sources](sources.md) · [Decision map](wayfinder/MAP.md)
Journeys: N/A — Hard Eng has no app screens; the changes are check, hook and CI behavior and CLI output, proven by tests and measured runs.

## Sources + coverage

Sources: the owner's goal of 14 Dec 2026 (coordinator brief), read in full; baseline notes of 14 Dec 2026, read in full; CI and harness research (52 sources), read in full; DB, offline and device research (64 sources), read in full; `check --quick` pass and fail output, read in full; `check --static` fail output, read in full; the coordinator's Semgrep note, read in full
Reviewer: Pending — the coordinator starts a second reader on the sources and this plan only.
Deliverables: None

- Goal step 1, baseline: In scope — Baseline recorded
- Goal step 2, research with Adopt, Reject and Measure verdicts: In scope — Every option has a verdict and a source
- Goal step 3, deterministic auto-fix (Biome, Ruff, dart and swift format): In scope — Slice 2: Stop fixes what a tool can fix safely
- Goal step 3, `check` silent or 1 line on pass, one deduplicated line per fault on fail, banners stripped, reports kept: In scope — Slice 3: one line per fault
- Goal step 3, trim duplicate prose: In scope — Slice 3: one line per fault
- Goal step 3, promote HE-SLOWNESS-BUG to Check and register its ID: In scope — Slice 6: every test file has a measured weight
- Goal step 3, promote HE-SEND-LIMIT to Check: Proposal — HE-SEND-LIMIT stays guidance, because a static check cannot see whether code runs unattended or which call a provider bills (send-limit ticket); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Goal step 4, fix the top CI bottlenecks: In scope — Slice 5: one browser per test worker
- Goal step 4, per-gate and per-test time budgets in `hard-eng.gates.json`: Proposal — a per-gate `seconds` budget below the 600 s limit and a missing-weight failure (slice 6); no per-test wall-time limit, because wall times rose about 2x at load 100 or more (slowness ticket); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Goal step 4, sharding and shard times for Bun, Vitest, Deno and Dart/Flutter: In scope — Slice 6: every test file has a measured weight
- Goal step 4, content-hashed reuse and tool caching: In scope — Slice 1: the Stop secret scan reads only new content
- Goal step 4, fail-fast ordering: In scope — Slice 8: one impact decision before shard fan-out
- Goal step 4, no relaxed checks: In scope — No check is weakened
- Goal step 5, O(n^2) hot paths: Proposal — HE-HOT-PATH already checks loops and whole-row reads; the measured hot path in Hard Eng is the secret-scan copy (slice 1), and no new scan is added; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Goal step 5, web bundle, payload and Flutter size budgets: In scope — Slice 12: byte budgets for web and Flutter
- Goal step 5, cold start, memory, frames and the web lab vitals: Proposal — they stay out of the checks until the device ticket measures a stable spread on fixed devices; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Goal step 6, consolidate slow, redundant and mock-heavy tests with no coverage drop: In scope — Slice 5: one browser per test worker
- Goal step 7, `SELECT *` on Appwrite: In scope — Slice 9: Appwrite wildcard projection is a finding
- Goal step 7, loop calls (parallel N+1, per-record SDK calls) and Supabase nested `child(*)` reads: Proposal — no rule until the loop-call ticket measures precision against real query counts; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Goal step 7, unbounded queries and polling: In scope — Slice 10: query and request counts at two sizes
- Goal step 7, query and API-call budgets: In scope — Slice 10: query and request counts at two sizes
- Goal step 7, offline-first gate: In scope — Slice 11: declared offline features prove offline reads and replay
- Goal step 7, rollout through HE-DEBT-SHRINK-ONLY: In scope — Every new rule reaches installed projects with recorded debt
- Generic lints for `fetch` fan-out, list bounds, polling timers and browser storage: Proposal — rejected for their high false-positive rate; tests carry these cases instead; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Done, cited sources: In scope — Every option has a verdict and a source
- Done, measured before and after multipliers: In scope — Each slice reports its measured multiplier
- Done, check byte and token diffs: In scope — Slice 3: one line per fault
- Done, all gates green with nothing weakened: In scope — No check is weakened
- Done, a verified `update-pr` and `adopt` dry run on a consuming repository: In scope — Every new rule reaches installed projects with recorded debt
- Owner rule, no hook gets slower: In scope — No hook does more work
- Owner rule, merge throughput: Proposal — merges stay serial: the measured gain is at most 1.2x, and a merge queue needs an organization-owned repository (merge ticket); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `.hooks/gitleaks_scan.py` (`run_current_files`, `copy_scan_tree`, `ScanCache`), `.hooks/gate_cache.py` (per-file Semgrep records), `.hooks/gate_times.py` (`gate_store`), `.hooks/gate_runner.py` and `.hooks/reports.py` (gate output), `.hooks/gate_schedule.py` (quick roles), `.hooks/shards.py` and `hard-eng.shard-times.json`, `.github/workflows/hard-eng.yml`, `tests/measure_pages.py` and `tests/test_browser.py` (browser sessions), `.agents/skills/he/semgrep/performance.yaml`, `.hooks/performance_reports.py`, `.agents/skills/he/references/{requirements,testing,efficiency}.md`, `.hooks/debt.py`, `.hooks/requirement_registry.py`, `hook_work.py`.
Same cause: Earlier speed plans `ci-speed`, `ci-and-merge-speed`, `base-gate-cache`, `ci-shard-trim`, `ci-cache-reach` and `ci-rounds-semgrep` (all Complete) built per-file Semgrep reuse, the kept gate store, shard weights and one shared browser for capture tests. They helped in CI (`hard-eng-checks` median 66 s). They did not reach the secret scan (rebuilt from 4,497 files on each Stop), the `measure_pages` browser tests (a new browser per test; issue #915 step 2), or a local Semgrep run in a new worktree (it reused no file, cause not yet found). Each slice searches the other gates for the same cause.
Single source: Shard weights stay in `hard-eng.shard-times.json`; per-file results stay in the one gate store of `gate_times.gate_store`; rule text stays in `requirements.md`; output format stays in `gate_runner.py`. No copy is added.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Pending — plan only, from the coordinator's brief of 14 Dec 2026; no build, no PR, no push.

## Acceptance + steps

- [x] Logic: Baseline recorded → [baseline](baseline.md) holds each command and result, with the machine load.
- [x] Logic: Every option has a verdict and a source → [sources](sources.md) names a verdict and a primary source URL for each option.
- [ ] Slice 1: the Stop secret scan reads only new content. A tracked file that Git reports as unmodified, whose path, Git object ID, Gitleaks version and `.gitleaks.toml` match a clean record, is not copied or scanned. Modified, untracked and submodule files are always scanned. The listing call gains the object IDs (`git ls-files -s`), so the process count stays the same; the gitlink mode comes from the same output. Each content version of each path is still scanned once under the same rules, so HE-NO-SWITCH-OFF holds; `secrets-history` and the CI full scan do not change. Owners: `.hooks/gitleaks_scan.py`, `.hooks/gate_cache.py`. Expected: gate 17 s → under 1 s (about 20x to 50x); Stop 24 s to 26 s → about 8 s (about 3x). → `tests/test_current_files_gitleaks.py::test_a_secret_in_a_changed_file_fails_after_a_clean_record`, `::test_an_unstaged_edit_is_scanned`, `::test_a_new_gitleaks_version_scans_every_file`, `::test_a_changed_config_scans_every_file` + `hook_work.py --entry stop` verdict head <= base.
- [ ] Slice 2: Stop fixes what a tool can fix safely. In Stop only, the `format` and `lint` gates run the same tool in write mode in place of the read-only run, with safe fixes only (`ruff check --fix`, `ruff format`, `biome check --write` without unsafe fixes, `dart format`, `swift-format format`), so the process count stays the same; Stop names each file it changed; CI and pre-push stay read-only. Owners: `.hooks/gate_runner.py`, `.hooks/gate_schedule.py`, the stack templates in `.agents/skills/he/templates/`. Expected: formatter faults and safe lint faults leave the repair loop (1 of 4 faults in the baseline sample). → `tests/test_pre_push_stop.py::test_stop_writes_safe_fixes_and_names_the_files`, `::test_ci_check_never_writes` + `hook_work.py --entry stop` head <= base.
- [ ] Slice 3: one line per fault. A pass prints one line. A fail prints one `file:line rule message` line per fault, with duplicates across gates joined, ANSI codes and tool banners removed, a path to the full log and one rerun command; reports stay on disk; the Stop path adds no regex compile (hook_work counts them). Prose in always-loaded files that a check already enforces moves to the skill that owns it. Owners: `.hooks/gate_runner.py`, `.hooks/reports.py`, `AGENTS.md`. Expected: fail 3,465 → about 609 bytes (5.7x); pass 361 → about 60 bytes (6x). → `tests/test_check_output_lines.py::test_a_fail_prints_one_line_per_fault`, `::test_a_pass_prints_one_line` + byte counts of the two baseline cases before and after.
- [ ] Slice 4: Stop start-up floor. Measure the 5 s to 8 s before the first Stop gate (imports are 0.8 s), then remove the largest part. Owners: found by the measurement, under `.hooks/`. Expected: unknown until measured. → timestamped `check --quick`, 2 runs each side + `hook_work.py --entry stop` head <= base.
- [ ] Slice 5: one browser per test worker. `tests/measure_pages.py` moves onto one browser session per xdist worker, as the capture tests already do (`tests/conftest.py`), and resets viewport, page and site state between tests (issue #915 step 2). Test count, assertions and coverage stay equal; no contract or regression test is deleted; slow, duplicate or mock-heavy tests in the 20 heaviest files are merged only with zero coverage drop and zero net assertion loss. Owners: `tests/measure_pages.py`, `tests/test_browser.py`, `tests/conftest.py`. Expected: about 5.9 s → about 1.6 s per browser test (3.7x); total test weight about 1.25x. → `uv run pytest tests/test_ui_faults_browser.py -n 4 --durations=0` before and after + coverage and assertion counts equal.
- [ ] Slice 6: every test file has a measured weight. HE-SLOWNESS-BUG gets `Proof: check` with two deterministic parts: the tests gate fails when a test file has no weight in the shard-times file (64 of 499 today), and a gate may set its own `seconds` budget below the 600 s limit, which fails it and names the slowest step. Refresh `hard-eng.shard-times.json`; Bun uses native `--shard` with timings for the first slow Bun tests gate; Vitest, Deno and Dart/Flutter native shards are measured on one slow gate each and used only where the tail drops. Owners: `.hooks/shards.py`, `.hooks/shard_discovery.py`, `.hooks/gate_runner.py`, `.hooks/requirement_registry.py`, `requirements.md`, `hard-eng.shard-times.json`. Expected: slowest shard 328 s → near the 223 s mean (up to 1.47x on the test critical path). → `tests/test_shard_local.py::test_every_test_file_has_a_weight`, `tests/test_requirements.py` registry row for HE-SLOWNESS-BUG + shard medians from `ci-usage` over 10 runs.
- [ ] Slice 7: local Semgrep reuse works. Fix the cause that the Semgrep ticket finds (the shared store held an 868-file record, yet the local run reused no file). Any new keying, such as one key per rule file, waits for that ticket's evidence. Owners: `.hooks/gate_cache.py`, `.hooks/gate_times.py`. Expected: local `security` 182 s to 197 s → under 30 s on a small change (about 6x). → `tests/test_gate_cache.py::test_a_fresh_worktree_reuses_clean_files`.
- [ ] Slice 8: one impact decision before shard fan-out. When impact proves no test partition runs, no shard job starts; uv and Bun package caches are measured on cold runs and kept only when they save time. Owners: `.github/workflows/hard-eng.yml`, `.hooks/ci_setup.py`. Expected: measured first. → run count and job minutes from `ci-usage` before and after.
- [ ] Slice 9: Appwrite wildcard projection is a finding. A literal `Query.select(['*'])` or `'relation.*'` on an Appwrite SDK call fails HE-HOT-PATH. False-positive risk: low, the match needs the literal and the SDK. Not niche: Appwrite is one of the two backends Hard Eng ships a skill for. Owners: `.agents/skills/he/semgrep/performance.yaml`, `tests/semgrep/`. → `tests/test_hot_paths.py::test_appwrite_wildcard_select_is_a_finding`, `::test_appwrite_named_fields_pass`.
- [ ] Slice 10: query and request counts at two sizes. After the rule-reach ticket names the fact that marks a package as one that reads a database or calls an HTTP API, and how an installed project without the metric passes `update-pr`, HE-PERFORMANCE-SUITE requires a `queries` or `requests` metric for one real action at two fixture sizes; `testing.md` adds the page-boundary test and the poller test. False-positive risk: low with isolated fixtures and a named action. Not niche: every backend-using package. Owners: `.hooks/performance_reports.py`, `.agents/skills/he/references/testing.md`, `efficiency.md`. → `tests/test_performance_reports.py::test_a_db_package_without_a_count_metric_fails`, `::test_a_count_growing_with_size_fails`.
- [ ] Slice 11: declared offline features prove offline reads and replay. After the rule-reach ticket names where a project declares an offline feature, that project needs an E2E test that restarts with its store, cuts the network, reads the data and replays a write after a lost reply with one server effect. False-positive risk: low, the check applies only to a declared feature. Not niche: mobile Flutter apps are a main Hard Eng stack. Owners: the E2E scope check in `.hooks/`, `.agents/skills/he/references/testing.md`. → `tests/test_e2e_offline.py::test_a_declared_offline_feature_without_its_journey_fails`.
- [ ] Slice 12: byte budgets for web and Flutter. After the rule-reach ticket settles the update path, web packages record initial-route JS and the largest key API response, and Flutter packages record the release size of one fixed target; ceilings start at the measured value in each project. False-positive risk: low with a pinned build. Not niche: every web and Flutter package. Owners: `.hooks/performance_reports.py`, the web and Flutter templates in `.agents/skills/he/templates/`. → `tests/test_performance_reports.py::test_a_web_package_over_its_byte_ceiling_fails`, `::test_a_flutter_build_over_its_size_ceiling_fails`.
- [ ] Regression: the Stop secret scan copies and scans each of 4,497 files on every run → `tests/test_current_files_gitleaks.py::test_an_unchanged_file_is_not_copied_after_a_clean_record` fails before the fix in `.hooks/gitleaks_scan.py`.
- [ ] Regression: each `measure_pages` browser test starts and closes its own browser (HE-TEST-SETUP-ONCE) → `tests/test_browser.py::test_measure_pages_reuse_one_session_per_worker` fails before the fix in `tests/measure_pages.py`.
- [ ] Regression: a local security scan reuses no clean Semgrep file although the shared store holds a matching record → `tests/test_gate_cache.py::test_a_fresh_worktree_reuses_clean_files` fails before the fix in `.hooks/gate_cache.py`.
- [ ] Every new rule reaches installed projects with recorded debt → each rule slice adds its line findings to `hard-eng.debt.json` through `adopt --update`, and the metric rules use the update path that the rule-reach ticket names; the last step runs an `update-pr` and `adopt` dry run on one installed project and records the result. → `tests/test_debt_update.py` cases per new rule + the dry-run output.
- [ ] No check is weakened → HE-NO-SWITCH-OFF and HE-DEBT-SHRINK-ONLY pass on each slice; test count, assertion count and coverage are equal or higher; no budget is raised. → `python3 .hooks/hard-eng.py check --full` per slice.
- [ ] No hook does more work → each slice that changes `.hooks/*.py` runs `uv run python hook_work.py --base origin/develop --case <installed project>` for each entry: head <= base.
- [ ] Each slice reports its measured multiplier → its step plan records 2 runs each side, no cache, inside a real check, and the load average.

## Baseline + execution

Result: Pending
Evidence: Measurements in [baseline](baseline.md). `python3 .hooks/hard-eng.py check --plan-stage Draft` on develop `94476739e` plus these plan files: exit 0; `secrets-history` and `secrets-files` passed (the secret scan took 17.0 s); the first run failed only for a missing `Regression:` row, now added.
Execution: Order by measured gain for the effort: slices 1, 2, 3, 4 (Stop path; 2 and 3 both change `gate_runner.py`, so they run one after the other), then 5, 6 and 7 side by side, then 8, then rule slices 9 to 12 side by side, then the rollout dry run. Each slice is one PR to develop with its own step plan at `features/speed-harness/<slice>/PLAN.md` and a `Parent:` line. One builder per slice on the `implementation` role; one fresh verifier per slice; each code-defect review runs through `challenge`. Slice 7 starts after the Semgrep ticket; slices 10, 11 and 12 start after the rule-reach ticket; the other slices wait on no ticket.

## Risks + recovery

- A content-keyed secret record could hide a secret if the key misses an input. Recovery: the key holds path, Git object ID, Gitleaks version and config hash; `secrets-history` and the full CI scan stay unchanged; a test plants a secret in each case.
- Write-mode Stop could change a file the agent did not expect. Recovery: only safe fixes; Stop names each changed file; CI stays read-only.
- Shorter output could drop a fault. Recovery: the full log stays on disk; a test compares fault counts with the raw reports.
- Local timings ran at load 103 to 130. Recovery: each slice measures both sides under the same load.

## ux_reference

N/A — no screen changes; the changes are hooks, checks, CI and CLI text.

## Verification

Result: Pending
Evidence: Pending — plan only.
E2E: N/A — no user journey; the CLI and hook behavior is proven by the tests named in each slice and by the rollout dry run.
Real service: N/A — no outside service is called by these changes; GitHub reads for CI timings are read-only measurements.
AI calls: N/A — no AI or paid-media call is added.
Retro: Pending
