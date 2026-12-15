# Run checks inside the Codex sandbox

Status: Ready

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

- [ ] Run the installed check and its gates with PyYAML cached only in the normal uv cache and the fixture's Git folder writable. N/A — the real Codex sandbox runs before and after the fix are recorded under Verification.
- [ ] Logic: Keep the caller's explicit uv cache and the existing CI cache settings. Prove the selection in `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex`.
- [ ] Regression: `tests/test_storage_hygiene.py::test_check_selects_a_writable_uv_cache_for_codex` fails before the cache fix in `.hooks/tool_setup.py` and `.hooks/sandbox_uv_cache.py`.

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

Result: Pending
Evidence: Pending implementation.
E2E: Required — Run an installed fixture with Codex Seatbelt and network off.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call changes.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
