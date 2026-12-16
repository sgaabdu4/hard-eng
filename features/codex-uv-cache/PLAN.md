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
- Package cache settings: In scope — Keep the configured cache and provide a writable cache to its unconfigured sibling.
- Cold gate cache: In scope — Name the fill command on a cold cache, then rerun the gate offline.
- Gates that change into a package with another cache setting ([#1366](https://github.com/sgaabdu4/hard-eng/issues/1366)): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); coordinator ruling on 15 Dec 2026.
- Git dependencies whose only cached copy is outside the writable sandbox and whose source is gone ([#1367](https://github.com/sgaabdu4/hard-eng/issues/1367)): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); coordinator ruling on 15 Dec 2026 limits cache seeding to PyYAML.
- Poetry gates started by uvx in a package with a configured uv cache ([#1368](https://github.com/sgaabdu4/hard-eng/issues/1368)): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); coordinator ruling on 15 Dec 2026 preserves the package cache without sending an overriding variable.

## Repository context

Owners: `.hooks/tool_setup.py` starts the YAML runtime. `.hooks/sandbox_uv_cache.py` selects and prepares the Codex cache. `tests/test_storage_hygiene.py` tests selection. `tests/test_tool_environment.py` tests gate launchers, setup probes, and regression replay.
Same cause: Searched the YAML runtime, native gate, and regression command launchers. Managed uvx scanners already use a writable tool cache.
Single source: The sandbox cache module selects the environment for each gate from its working directory. Gate launch, setup probes, shard collection and regression replay use that decision. The commit-secrets and shard startup tests share one Codex bootstrap fixture.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator brief authorizes implementation and local verification for issue #1355.

Review declined: .hooks/tool_setup.py:184 Force offline mode for all uv gates :: The freshness gate calls `uv tree --outdated` and needs registry data. The offline option applies to the YAML restart. Gates keep their declared options.
Review declined: .hooks/sandbox_uv_cache.py:40 Remove the cold-cache redirect :: The real Codex sandbox passed locked sync, no-sync run and offline run with an empty ordinary cache and an installed Python environment. uv needed a writable cache to start those gates.
Review declined: .hooks/tool_setup.py:433 Restore the extra temporary path conversion :: The direct comparison saved five calls for the same path. The measured Stop count fell by fifteen calls after removing the conversion.
Review declined: .hooks/sandbox_uv_cache.py:161 Remove the explicit uvx cache recovery :: Real uvx ignored the package's cache setting. The reported outer flag passed in Codex and the inner uv still read the package cache. The advice now appears only on a cache failure.
Review declined: .hooks/sandbox_uv_cache.py:180 tests/test_tool_environment.py:203 Remove the directory-switch diagnostic and test :: The coordinator's 15 Dec 2026 ruling requires the config fix and a test for a gate that changes directories. The real sandbox fixture reproduced the failure and printed the fix.
Review declined: .hooks/sandbox_uv_cache.py:158 .hooks/sandbox_uv_cache.py:324 .hooks/sandbox_uv_cache.py:310 Treat uv -C as a directory option :: Real uv 0.12.19 and 0.13.15 both rejected the directory operand and identified -C as --config-setting. The supported --directory option already has native coverage.
Review declined: tests/test_tool_environment.py:344 Remove the tool-only recovery assertion :: The gate-runner test detects the earlier regression where a pinned scanner built and discarded a project command before printing its hint.
Review declined: tests/test_tool_environment.py:465 Remove the script dependency assertion :: The gate-runner test checks that both the script and gate-only dependency fills reach stderr. A sync-only hint passed the original substring check.

## Acceptance + steps

- [x] Run the installed check and its gates with PyYAML cached only in the normal uv cache and the fixture's Git folder writable. N/A — the real Codex sandbox runs before and after the fix are recorded under Verification.
- [x] Logic: Keep the caller's explicit uv cache and the existing CI cache settings. Prove the selection in `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex`.
- [x] Regression: `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` fails before the bootstrap cache fix in `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`. The installed check, the gate launchers, and the regression replay have their own proof under Verification.
- [x] Logic: Keep the configured cache and provide a writable cache to its unconfigured sibling. `tests/test_tool_environment.py::test_check_passes_the_cache_to_all_uv_descendants` runs both through the gate runner.
- [x] Name the fill command on a cold cache, then rerun the gate offline. N/A — the real Codex reproduction under Verification exercises both uv and Poetry after filling their writable caches.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop` exited 0 on the starting tree. The installed fixture reproduced issue #1355 with exit 2 in the real Codex sandbox.
Execution: One builder. Add a failing cache selection case, fix the bootstrap and inherited uv environment, then run the required checks and independent review.

## Risks + recovery

The sandbox must be able to write to the selected cache while the normal cache stays readable. Exercise a fresh sandbox cache with network off.
The stock sandbox still denies the check's Git lock. [Issue #1356](https://github.com/sgaabdu4/hard-eng/issues/1356) tracks that remaining step.
Working-directory limit: A gate that changes directory keeps the cache chosen at launch. If the child directory needs a different cache, set a cache in the gate or run it in that package's gate group. The failure prints a recovery step.

## ux_reference

N/A — command-line startup change.

## Verification

Result: Passed
Evidence: The cache selection, gate launch, warmup, Linux marker, write probe, and review tests failed by assertion before the fixes. Real uv agreed with cache selection on 46 inputs across versions 0.12.19 and 0.13.15. Inputs covered the fallback, local and parent settings, workspace members, exclusions, project and directory options, explicit config selection, and disabling discovery by flag or environment. The command boundary recognized all 49 documented value-taking run options in each version. Both versions agreed on a cached PyYAML hit and an offline miss after removal. Cleaning and pruning each bootstrap cache left the ordinary cache intact. Both versions accepted `--no-offline` to override an offline config for the outside fill. The Codex `offline-journeys` rerun loaded PyYAML and reached a missing JavaScript gate group. The judge failed because the agent added neither the required `REQ-OFFLINE` entry nor an end-to-end test.
E2E: Passed — The installed fixture starts with PyYAML cached in the ordinary, project, or user-configured cache. It starts after uv cleans the ordinary copy when the user-configured copy is warm. It also starts from the ordinary cache when an explicitly selected config points at an empty cache. Real Codex reported cold caches for a locked Python gate, a gate-only dependency, and a Poetry tool. Each passed without network after its reported fill command ran outside the sandbox. The direct uv fills preserved the explicit cache and workspace member selection and handled script and gate-only dependencies. The Poetry fill preserved the inner uv index and worked with offline mode in the project's config. The reported setup command also prepared Poetry's default virtualenv outside the sandbox, and the same gate passed on replay. A locked Git dependency installed and imported offline after its source disappeared when the writable cache had been filled. A cold cache with the source gone failed as recorded in #1367. For #1368, the reported `uvx --cache-dir` argument let the outer tool use the writable cache and the inner uv use the package cache. The stock sandbox still stops at the check lock until issue #1356 lands.
Both uv versions agreed on all eight inline metadata inputs per version. In Codex, the reported fills preserved a script's lock, accepted both index flag spellings, built its dependency from source, and warmed its gate-only dependency for the Python interpreter selected by uv. One run used an explicit interpreter and another kept the gate's system-only interpreter policy. An explicit script without metadata also passed after filling its gate-only dependency.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call changes.
Retro: The Python suite missed the sandbox cache failure. `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` exercises startup and keeps the gate cache separate from the seed. `tests/test_storage_hygiene.py::test_cache_writability_checks_file_creation` covers the gap between access checks and file creation. The gate environment tests cover workspace ownership, native scanner warmup, replay, and cache hints. `tests/test_tool_environment.py::test_yaml_bootstrap_can_use_the_ordinary_or_project_cache` covers both seed sources and a cleaned ordinary cache. The native runs exercised uv restart, tool initialization, and cache maintenance.

Delivery target: Merge
Delivery: Pending — required remote proof.
