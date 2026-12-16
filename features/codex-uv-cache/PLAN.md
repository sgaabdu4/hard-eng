# Run checks inside the Codex sandbox

Status: Complete

## Outcome + scope

Hard Eng can use cached PyYAML and run its configured gates offline in the Codex workspace sandbox when the checkout's Git state is writable.
Journeys: N/A — command-line verification has no screen or cross-channel journey.

## Sources + coverage

Sources: [Issue #1355](https://github.com/sgaabdu4/hard-eng/issues/1355) read in full.
Reviewer: N/A — the source is one short issue.
Deliverables: None.

- Sandbox startup and offline cache reuse: In scope — Run the installed check and its gates with PyYAML cached only in the normal uv cache and the fixture's Git folder writable.
- Explicit and CI cache settings: In scope — Keep the caller's explicit uv cache and the existing CI cache settings.
- Package and user cache settings: In scope — Keep the configured cache and provide a writable cache where uv selects its default.
- Cold gate cache: In scope — Print the gate's command with uv's offline switch removed, then rerun the gate offline after the fill.
- Regression replay: In scope — Use the original cache when replaying a test from the pre-fix checkout.
- Gates that change into a package with another cache setting ([#1366](https://github.com/sgaabdu4/hard-eng/issues/1366)): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); coordinator ruling on 15 Dec 2026.
- Git dependencies whose only cached copy is outside the writable sandbox and whose source is gone ([#1367](https://github.com/sgaabdu4/hard-eng/issues/1367)): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); coordinator ruling on 15 Dec 2026 limits cache seeding to PyYAML.
- Poetry gates started by uvx in a package with a configured uv cache ([#1368](https://github.com/sgaabdu4/hard-eng/issues/1368)): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); coordinator ruling on 15 Dec 2026 preserves the package cache without sending an overriding variable.

## Repository context

Owners: `.hooks/tool_setup.py` starts the YAML runtime. `.hooks/sandbox_uv_cache.py` selects and prepares the Codex cache. `tests/test_storage_hygiene.py` tests selection. `tests/test_tool_environment.py` tests gate launchers, setup probes, and regression replay.
Same cause: Searched the YAML runtime, native gate, and regression command launchers. Managed uvx scanners already use a writable tool cache.
Single source: Bootstrap and gate launch use `uv cache dir` for cache selection. Gate launch, setup probes, shard collection and regression replay use the same sandbox cache module. The commit-secrets entry only bootstraps YAML when needed.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator brief authorizes implementation and local verification for issue #1355.

Review declined: .hooks/tool_setup.py:184 Force offline mode for all uv gates :: The freshness gate calls `uv tree --outdated` and needs registry data. The offline option applies to the YAML restart. Gates keep their declared options.
Review declined: .hooks/sandbox_uv_cache.py:40 Remove the cold-cache redirect :: The real Codex sandbox passed locked sync, no-sync run and offline run with an empty ordinary cache and an installed Python environment. uv needed a writable cache to start those gates.
Review declined: .hooks/tool_setup.py:433 Restore the extra temporary path conversion :: The direct comparison saved five calls for the same path. The measured Stop count fell by fifteen calls after removing the conversion.
Review declined: .hooks/sandbox_uv_cache.py:180 tests/test_tool_environment.py:203 Remove the directory-switch diagnostic and test :: The coordinator's 15 Dec 2026 ruling requires the config fix and a test for a gate that changes directories. The real sandbox fixture reproduced the failure and printed the fix.
Review declined: .hooks/sandbox_uv_cache.py:158 .hooks/sandbox_uv_cache.py:324 .hooks/sandbox_uv_cache.py:310 Treat uv -C as a directory option :: Real uv 0.12.19 and 0.13.15 both rejected the directory operand and identified -C as --config-setting. The supported --directory option already has native coverage.

## Acceptance + steps

- [x] Run the installed check and its gates with PyYAML cached only in the normal uv cache and the fixture's Git folder writable. N/A — the real Codex sandbox runs before and after the fix are recorded under Verification.
- [x] Logic: Keep the caller's explicit uv cache and the existing CI cache settings. Prove the selection in `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex`.
- [x] Regression: `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` fails before the bootstrap cache fix in `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`. The installed check, the gate launchers, and the regression replay have their own proof under Verification.
- [x] Logic: Keep the configured cache and provide a writable cache where uv selects its default. `tests/test_tool_environment.py::test_check_passes_the_cache_to_all_uv_descendants` runs both through the gate runner. `tests/test_git_env.py::test_sandbox_gate_uses_the_uv_user_cache` checks user configuration with real uv.
- [x] Print the gate's command with uv's offline switch removed, then rerun the gate offline after the fill. N/A — the real Codex reproduction under Verification exercises both uv and Poetry after filling their writable caches.
- [x] Use the original cache when replaying a test from the pre-fix checkout. `tests/test_tool_setup.py::test_the_pre_fix_regression_uses_the_workspace_cache` covers project config, a relative environment value, both flag forms and a shell-local assignment.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop` exited 0 on the starting tree. The installed fixture reproduced issue #1355 with exit 2 in the real Codex sandbox.
Execution: One builder. Add a failing cache selection case, fix the bootstrap and inherited uv environment, then run the required checks and independent review.

## Risks + recovery

The sandbox must be able to write to the selected cache while the normal cache stays readable. Exercise a fresh sandbox cache with network off.
The stock sandbox still denies the check's Git lock. [Issue #1356](https://github.com/sgaabdu4/hard-eng/issues/1356) tracks that remaining step.
Working-directory limit: A gate that changes directory keeps the cache chosen at launch. If the child directory needs a different cache, set a cache in the gate or run it in that package's gate group. The failure prints a recovery step.
Shell commands with expansion or multiple steps keep their original text in the fill advice. Remove the uv offline switch in that command before running it outside the sandbox. If uv's config sets `offline = true`, use uv's `--no-offline` option.

## ux_reference

N/A — command-line startup change.

## Verification

Result: Passed
Evidence: The cache selection, gate launch, warmup, Linux marker, write probe, and review tests failed by assertion before the fixes. Focused tests exercised the default cache, both project settings formats, workspace membership, the project flag, explicit config, and disabled discovery. Both previously tested uv versions agreed on a cached PyYAML hit and an offline miss after removal. Cleaning and pruning each bootstrap cache left the ordinary cache intact. The Codex `offline-journeys` rerun loaded PyYAML and reached a missing JavaScript gate group. The judge failed because the agent added neither the required `REQ-OFFLINE` entry nor an end-to-end test.
E2E: Passed — The installed fixture starts with PyYAML cached in the ordinary, project, or user-configured cache. It starts after uv cleans the ordinary copy when the user-configured copy is warm. It also starts from the ordinary cache when an explicitly selected config points at an empty cache. On uv 0.12.19 and 0.13.15, native uv and the real Codex gate selected the same user-configured cache. On each version, five gates with warm ordinary caches and empty writable caches failed offline, passed their printed fill outside the sandbox, and then passed offline. The inputs selected a docs group, a workspace member, a shell gate with an extra dependency, and two tool gates with an extra dependency using `uvx` and `uv tool run`. A locked Poetry gate also ran offline after its printed `poetry sync` command prepared the default virtualenv. A locked Git dependency installed and imported offline after its source disappeared when the writable cache had been filled. A cold cache with the source gone failed as recorded in #1367. The stock sandbox still stops at the check lock until issue #1356 lands.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call changes.
Retro: The Python suite missed the sandbox cache failure. `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` calls the check entry point on both the pre-fix tree and head. The pre-fix replay fails by assertion and the passing run keeps the gate cache separate from the seed. `tests/test_storage_hygiene.py::test_cache_writability_checks_file_creation` covers the gap between access checks and file creation. The gate environment tests cover workspace ownership, native scanner warmup, replay, and cache hints. `tests/test_tool_environment.py::test_yaml_bootstrap_can_use_the_ordinary_or_project_cache` covers both seed sources and a cleaned ordinary cache. The native runs exercised uv restart, tool initialization, and cache maintenance.

Delivery target: Merge
Delivery: Pending — required remote proof.
