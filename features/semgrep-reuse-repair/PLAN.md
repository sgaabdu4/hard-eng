# Baseline repair (speed-harness slice 7): Semgrep reuses clean files when its rules did not change

Status: Draft

## Outcome + scope

The `security` gate reuses the clean per-file Semgrep results of earlier runs when the rules, the tool and the file bytes are the same, so a small change scans only its changed files. Non-goals: no new cache, no new key design beyond the input that is proven to change, no change to which files or rules a full scan covers, and no change to the CI gate store.
Journeys: N/A — no app screens; the change is how a check keys its stored results.

## Sources + coverage

Sources: the coordinator's Part B result of 14 Dec 2026, read in full; slice 7 rows of the [speed-harness plan](../speed-harness/PLAN.md), read in full
Reviewer: A second reader (Codex) read only the sources and this plan at `a969d768e` and found 6 gaps, all fixed here: the repro captures the live key, file hashes and files offered, and compares Python, package records, the prepared command and built rules; invalidation also covers a scanner dependency change at a fixed Semgrep version and changed built pack rules; the findings proof uses real Semgrep with a seeded and an empty store; timing runs on base and head with isolated stores; the hook proof names a project whose pre-push runs `security`; a passing `--full` rerun comes before Ready.
Deliverables: None

- Part B: the rules key changes several times a day, so nothing is reused: In scope — Reproduce the miss
- Part B: failing test first: In scope — Regression: the rules key changes
- Part B: the key fix: In scope — The key holds across runs
- Part B: cold and seeded-warm gate time on the same small change: In scope — Cold and seeded-warm security gate time
- Part B: findings equal to a full scan, including a changed file with a finding: In scope — Findings equal a full scan
- Speed-harness plan: a base-branch bug runs HE Learn's escaped-bug step: In scope — Escaped-bug step

## Repository context

Owners: `.hooks/gate_cache.py` (`semgrep_plan` builds the rules key from the group path, the ignore-file hashes, `rule_material` (local rule-file hashes and registry pack hashes), the scan options, `semgrep_tool` (the Python version and each installed package's name and version in the `uvx semgrep@<pin>` environment; before this repair, a hash over each package's RECORD file) and the `SEMGREP_*` variables; `left_out` turns stored clean files into excludes), `.hooks/gate_times.py` (`gate_store`), `tests/test_gate_cache.py` (stand-in Semgrep), `tests/test_semgrep_cache_scan.py` (real Semgrep), `tests/test_freshness_cutoff.py` (the uv freshness answer for each day, now also its cache tests).
Same cause: `ci-cache-reach` and `ci-rounds-semgrep` (Complete) fixed earlier key misses: a fresh tool environment, and registry packs read from a pinned commit. Both helped in CI. This miss is local and repeats several times a day. The step checks the freshness, dependency and Biome caches in `gate_cache.py` for the same changing input. Result: `gate_cache.py` holds two caches, Semgrep and uv freshness. The freshness key reads the uv binary, a pinned download with fixed bytes, and the UTC day on purpose; it hashes no file that a local build writes. No dependency or Biome cache is in `gate_cache.py`.
Single source: the key stays built in `semgrep_plan` only.

## Decisions + authorization

Blockers: The baseline repair is not done: the `security` gate reused no file in a local run (1,088 s, 834 targets, no store entry for the rules key). This step is that repair.
Handoff: Clarification
Authority: Build authorized by the owner's goal of 14 Dec 2026 and the coordinator review of the same day: slice 7 is the baseline repair step and goes first; builder `dabb3e8d` starts after the pin PR. Per the baseline-repair rule, the plan stays Draft during the build (the builder runs `check --plan-stage Draft --full` after each fix) and goes Ready only after the passing rerun.

## Acceptance + steps

- [x] Logic: Reproduce the miss → on one checkout, two live gate runs a few hours apart with no rule-file change between them (the build forced the change instead: the coordinator asked for a fast diagnosis); each records the live rules key, each key input's hash (group path, ignore files, local rule files, registry packs, scan options, tool identity, `SEMGREP_*` variables), the stored file hashes that match and the files offered; also compare the prepared command and the built rule files, which can change with the files in scope. Name the input that changes. If the tool identity moves, compare the Python version and each package's RECORD hash to find the package.
- [x] Regression: the rules key changes between two runs with the same rules → `tests/test_gate_cache.py::test_the_rules_key_holds_when_only_the_changing_input_moves` fails before the fix in `.hooks/gate_cache.py`.
- [x] Logic: The key holds across runs → the input that changed is pinned or keyed by what decides the findings, not by a value that moves on its own; a real rule-file edit, a new Semgrep version, a changed scanner dependency at the same Semgrep version and changed built pack rules still change the key. → `tests/test_gate_cache.py::test_a_changed_rule_set_scans_every_file`, `::test_a_new_semgrep_version_changes_the_rules_key`, `::test_a_changed_scanner_dependency_changes_the_rules_key`, `::test_changed_built_pack_rules_change_the_rules_key`.
- [x] Logic: Findings equal a full scan → with real Semgrep, not the test double: seed the store from a passing scan before an edit, then scan the same changed tree with an empty store and with the seeded store; finding IDs, paths, locations and the gate verdict are equal; the warm run scans the changed file, reports its finding and reuses at least one clean file. → `tests/test_semgrep_cache_scan.py::test_a_warm_scan_reports_the_finding_in_a_changed_file` (the file that holds the real-Semgrep cache tests).
- [x] Logic: Cold and seeded-warm security gate time → on base and on head, the same small change (one edited hook file) and the same tool-cache state: 2 cold runs, each with a fresh isolated gate store, and 2 warm runs, each with a restored pre-edit seed, with the diagnosed key input changed between seed and scan; record gate time, targets scanned, the load average, the spread and the base-to-head multiplier for warm runs. The 1,088 s run is history, not the base figure. Projection: under 60 s warm on head. Result (14 Dec 2026, Semgrep 1.187.0 and uv 0.13.14 on both sides; base = develop `ad4623b81` code, head = the same tree plus the fixed `gate_cache.py`; edit = one line added to `.hooks/gate_times.py`; seeds built in one new uv cache, every scan in a second new uv cache with the same package versions and another `ruamel_yaml_clib` build; each run with its own gate store; base and head run side by side): cold base 975 s and 1,280 s, head 974 s and 1,273 s, 857 targets each, load 188 to 129 (cold multiplier 1.00); warm base 474 s and 740 s with all 857 targets scanned, head 87 s and 179 s with 12 targets scanned and 851 files reused, load 121 to 256; warm multiplier base to head 5.4 and 4.1; spread head 87 to 179 s, base 474 to 740 s. The 60 s projection was not met at this load: the head warm time is Semgrep start-up and rule parsing for 12 files under load 121 to 256.
- [x] Logic: Escaped-bug step → HE Learn's escaped-bug step records why the earlier cache tests missed a key that moves on its own. Gate that should have caught it: the test gate, in `tests/test_gate_cache.py`. Its stand-in replaced `semgrep_tool` with a fixed string, so no test built a second environment. The one unit test of `environment_identity` asserted that any RECORD change changes the identity, so it held the fault as intended behavior. Case added at that gate: the Regression test fakes only the uvx answer, with two site folders from the observed rebuild, and fails by assertion (2 scans, 1 expected) on the revision before the fix. The unit test is replaced by the key-level version and dependency tests.
- [x] No hook does more work → before the first code review, `uv run python hook_work.py --base origin/develop --case <installed project> --entry pre-push` on a non-idle installed project whose pre-push runs `security` locally (this repository's pre-push leaves it to CI, and Stop skips it); confirm the scan reaches the changed code; save the raw counts and the CPU verdict, head <= base. Result: pre-push on an installed Python project whose pre-push runs `security` locally, with a one-file change over its base (base `2e6460e`, head `736b957`): calls 558,431, imports 428, file opens 649, process starts 27 and regex compiles 1,683 on base, head and control; CPU base 1,962.9 and 1,850.2 ms, head 1,916.7 and 1,783.8 ms, control 1,875.3 and 1,780.9 ms; `pre-push: counts head <= base: yes; CPU difference inside the control band: yes`. Limit: the scan did not reach the changed code. Hook work cuts the network and gives each run an empty temp folder, and that project's pre-push stops at its gate configuration check before any gate; a second such project stops at its screen-proof check. Direct measure of the changed code on the real Semgrep environment instead: `environment_identity` opens 67 files in 6.1 ms on base and none in 0.4 ms on head (best of 20).
- [ ] Logic: Passing baseline rerun → `python3 .hooks/hard-eng.py check --plan-stage Draft --full` on the unseeded repair tree passes every gate, `security` included, and its result is recorded here before the plan is set Ready.

## Baseline + execution

Result: Pending
Evidence: Part B on develop `774782127` (repair builder): 1,088 s at load 79 to 130, failed on the seeded `shell=True`, all 834 targets scanned, no store entry for the rules key; 83 keys in the main store, several new each day.
Diagnosis (14 Dec 2026): two key-only probes 4 minutes apart, and one from a second worktree, gave the same rules key; every input but the tool identity is read from the tree. The scanner uv cache held 11 `semgrep@1.187.0` environments built over 3 days, all with 67 packages. Two inputs moved the RECORD hash: (1) `ruamel_yaml_clib` 0.2.15 has no wheel for this Python, so uv builds it from source, and each build gives other `.so` bytes at the same version (6 of 11 environments); (2) uv took newer releases of `sse_starlette` (3.7.1 to 3.8.0) and `uvicorn` (0.56.0 to 0.57.0). Forced rebuilds, each in its own new uv cache: three builds at the same versions gave three `ruamel_yaml_clib` RECORD hashes and three old tool identities (`cf4eb12e`, `a26d903a`, `f517d505`), and one new identity (`19c63dc2`); a build with `UV_EXCLUDE_NEWER=2026-12-12` took `sse_starlette` 3.7.1 and `uvicorn` 0.56.0 and changed both identities (new `1241d5a5`). An import trace of a real scan loads 60 of the 67 packages, `mcp`, `uvicorn` and `sse_starlette` included, so a version change in them stays in the key.
Execution: builder `dabb3e8d` or a fresh builder on the `implementation` role, in its own worktree from develop; failing test first; `challenge` reviews the code; then `check --plan-stage Complete`, `pr-text --body-file`, PR into develop.

## Risks + recovery

- A key that holds too well could reuse a result after a real rule change. Recovery: tests show that rule-file, Semgrep-version and pack changes still change the key.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — plan only.
E2E: N/A — no user journey; the gate behavior is proven by the tests above and by the timed runs.
Real service: N/A — no outside service is called by this change; the Semgrep registry read is unchanged.
AI calls: N/A — no AI call is added.
Retro: Pending
