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

## Repository context

Owners: `.hooks/tool_setup.py` starts the YAML runtime. `.hooks/sandbox_uv_cache.py` selects and prepares the Codex cache. `tests/test_storage_hygiene.py` tests selection. `tests/test_tool_environment.py` tests gate launchers, setup probes, and regression replay.
Same cause: Searched the YAML runtime, native gate, and regression command launchers. Managed uvx scanners already use a writable tool cache.
Single source: The sandbox cache module sets the project uv cache for subprocesses. `scanner_uv_env` owns the scanner cache.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator brief authorizes implementation and local verification for issue #1355.

Review declined: .hooks/tool_setup.py:184 Force offline mode for all uv gates :: The freshness gate calls `uv tree --outdated` and needs registry data. The offline option applies to the YAML restart. Gates keep their declared options.
Review declined: .hooks/sandbox_uv_cache.py:40 Remove the cold-cache redirect :: The real Codex sandbox passed locked sync, no-sync run and offline run with an empty ordinary cache and an installed Python environment. uv needed a writable cache to start those gates.
Review declined: .hooks/tool_setup.py:433 Restore the extra temporary path conversion :: The direct comparison saved five calls for the same path. The measured Stop count fell by fifteen calls after removing the conversion.
Review declined: .hooks/sandbox_uv_cache.py:186 .hooks/sandbox_uv_cache.py:193 tests/test_tool_environment.py:70 Remove the Poetry launcher support :: The generated gate starts with Poetry, which `managed_command` converts to `uvx poetry@<pin>` before launch. The real offline fixture requires the scanner cache for the outer command and the package cache for the inner uv.
Review declined: .hooks/python_setup.py:27 .hooks/gate_runner.py:755 tests/test_tool_environment.py:232 Inline the provisioning wrapper :: Putting the sandbox branch in `check` makes Ruff report complexity 11 against the limit of 10. The wrapper runs ordinary provisioning before selecting the sandbox cache.

## Acceptance + steps

- [x] Run the installed check and its gates with PyYAML cached only in the normal uv cache and the fixture's Git folder writable. N/A — the real Codex sandbox runs before and after the fix are recorded under Verification.
- [x] Logic: Keep the caller's explicit uv cache and the existing CI cache settings. Prove the selection in `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex`.
- [x] Regression: `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` fails before the bootstrap cache fix in `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`. The installed check, the gate launchers, and the regression replay have their own proof under Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop` exited 0 on the starting tree. The installed fixture reproduced issue #1355 with exit 2 in the real Codex sandbox.
Execution: One builder. Add a failing cache selection case, fix the bootstrap and inherited uv environment, then run the required checks and independent review.

## Risks + recovery

The sandbox must be able to write to the selected cache while the normal cache stays readable. Exercise a fresh sandbox cache with network off.
The stock sandbox still denies the check's Git lock. [Issue #1356](https://github.com/sgaabdu4/hard-eng/issues/1356) tracks that remaining step.

## ux_reference

N/A — command-line startup change.

## Verification

Result: Passed
Evidence: The cache selection test failed by assertion before the fix. All 73 storage, tool environment, Poetry, and gate entry tests passed with Codex markers set. Real uv agreed on eight inputs across versions 0.12.19 and 0.13.15, covering a cache hit, a cache miss, and two cache path inputs per version. Cache prune and clean left the ordinary cache unchanged. The Codex `offline-journeys` case loaded PyYAML and reached a missing JavaScript gate group. The judge failed because the agent added neither the required `REQ-OFFLINE` entry nor an end-to-end test.
E2E: Passed — The installed fixtures passed locked sync, no-sync run and offline run under real Codex Seatbelt with only the fixture Git directory added to writable roots. Cached PyYAML started after its index entry expired. A cached Git dependency built after its source disappeared, both from the ordinary cache and from a package's own configured cache. The stock sandbox still stops at the check lock until issue #1356 lands.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call changes.
Retro: The Python suite missed the sandbox cache failure. `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` now exercises cache selection. The full sandbox run checks uv initialization. Use the system temp directory for cleanup tests so the VM does not hold their files open. The new module keeps tool setup below the file-size limit. Typed test substitutes satisfy Pyrefly.

Delivery target: Merge
Delivery: Pending — required remote proof.
