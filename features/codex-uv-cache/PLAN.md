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

Owners: `.hooks/tool_setup.py` starts the YAML runtime. `.hooks/sandbox_uv_cache.py` selects and prepares the Codex cache. `tests/test_storage_hygiene.py` tests cache selection.
Same cause: Searched the YAML runtime, native gate, and regression command launchers. Managed uvx scanners already use a writable tool cache.
Single source: The sandbox cache module sets the project uv cache for subprocesses. `scanner_uv_env` owns the scanner cache.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The coordinator brief authorizes implementation and local verification for issue #1355.

## Acceptance + steps

- [x] Run the installed check and its gates with PyYAML cached only in the normal uv cache and the fixture's Git folder writable. N/A — the real Codex sandbox runs before and after the fix are recorded under Verification.
- [x] Logic: Keep the caller's explicit uv cache and the existing CI cache settings. Prove the selection in `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex`.
- [x] Regression: `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` fails before the cache fix in `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`.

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
Evidence: The cache selection test failed by assertion before the fix. All 41 storage, tool environment, and Poetry gate tests passed with distinct test storage under the system temp directory. Real uv agreed on four inputs across versions 0.12.19 and 0.13.15, covering cached PyYAML and an offline cache miss for each version. Sandbox cache prune and clean left the ordinary cache unchanged. The Codex `offline-journeys` case loaded PyYAML and reached a missing JavaScript gate group. The judge failed because the agent added neither the required `REQ-OFFLINE` entry nor an end-to-end test.
E2E: Passed — The installed fixture passed locked sync, no-sync run, and offline run under real Codex Seatbelt with network off and only its Git directory added to writable roots. A fresh temp cache loaded PyYAML from the ordinary uv cache after its package index entry expired. The stock sandbox still stops at the check lock until issue #1356 lands.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call changes.
Retro: The Python suite missed the sandbox cache failure. `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` now exercises cache selection. The full sandbox run checks uv initialization. Use the system temp directory for cleanup tests so the VM does not hold their files open. The new module keeps tool setup below the file-size limit. Typed test substitutes satisfy Pyrefly.

Delivery target: Merge
Delivery: Pending — required remote proof.
