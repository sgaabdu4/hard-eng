# Migrate formatter pins before recording update debt

Status: Complete

## Outcome + scope

A Hard Eng update migrates the tracked Biome config and formats tracked files before recording old findings. The local recording and CI judge agree for the same tree.
Journeys: N/A — no user-facing or cross-channel journey changes.

## Sources + coverage

Sources: [Issue #1354](https://github.com/sgaabdu4/hard-eng/issues/1354) read in full.
Reviewer: N/A — one short source.
Deliverables: None.

- Formatter pin move: In scope — A verified update migrates Biome configuration and formats tracked files in the update commit before the debt scan.
- Recording parity: In scope — The CI judge accepts the same Biome debt that the local recorder derives from the same tree.

## Repository context

Owners: `setup.py` runs the incoming release's plan before `.hooks/update.py` and `.hooks/update_runner.py` write the update commit. `.hooks/tool_setup.py` owns the pin. `.hooks/debt_update.py` owns the deferred judge and uses `.hooks/debt.py` fingerprints.
Same cause: An installed project repaired the schema and five files manually. The new release's setup plan is the incoming tool's first entry point under an old updater. A search of the pinned tools and shipped configs found Biome as the only formatter with a schema tied to its CLI version. Both CI scan phases now use the update's child gate coverage.
Single source: The formatter version comes from `TOOL_VERSIONS` in `.hooks/tool_setup.py`. The update uses the existing static pin reader. The installed output is checked against a replay of the same setup plan.

The Mac record had 18 findings in the child gate. GitHub Actions changes five error glyphs and three information glyphs and adds five annotations. The deferred root gate loses the already-run child from its scan scope, so it reports the same five files again. Each CI scope produces 23 lines, and ten child lines match the record. A synthetic root and child package run with Biome 2.6.11 reproduced eight extra and 36 missing lines.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The implementation request authorizes the fix and the two separate red test commits. The coordinator controls publication.

## Acceptance + steps

- [x] Regression: A verified update migrates Biome configuration and formats tracked files in the update commit before the debt scan. `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt` checks the commit, debt and isolation from external configs and linked files in `setup.py`, `.hooks/update.py`, `.hooks/update_drops.py`, `.hooks/update_gates.py` and `.hooks/update_runner.py`.
- [x] The update stops with an exact recovery step when Biome cannot migrate or format its tracked tree. `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt[migrate]` and `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt[format]` check that either refusal leaves the branch at its base with no new debt file.
- [x] Regression: The CI judge accepts the same Biome debt that the local recorder derives from the same tree. `tests/test_update_biome.py::test_ci_records_the_same_biome_debt_when_its_scan_is_split` covers GitHub Actions diagnostics with the root or child gate running first in `.hooks/debt.py`, `.hooks/debt_update.py` and `.hooks/gate_runner.py`.

## Baseline + execution

Result: Passed
Evidence: The scoped `check --full --base origin/develop` passed both secret scans, and ten focused tests passed. Hard Eng and Canary passed on the starting commit in CI. The duplicate unscoped local baseline was stopped before editing.
Execution: One builder. Commit each focused failing test before production edits. Run the four hook work entries and the Complete gate before `challenge`.

## Risks + recovery

Generate the migration in an isolated tree. If Biome refuses it, leave the existing update state upstream of the debt scan and print the exact step.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Passed
Evidence: Both regression tests failed before the fixes. The focused tests passed afterward. Real Biome 2.6.11 reproduced the reported counts on a synthetic tree. After the fix both CI scan orders accepted the local record. Biome 2.6.10 passed on the starting tree, and 2.6.11 passed after the update committed the new schema and format. Both config extensions passed.
E2E: Passed — the update of an installed fixture committed the schema and formatted tracked source. The recorder folded its zero-debt result into that commit. The classifier returned `sole` and the CI-style judge passed.
Real service: N/A — the implementation uses the existing native tool provisioner and adds no service call.
AI calls: N/A — the update and debt judge are deterministic.
Retro: `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt` covers the pin move and the paths Biome can otherwise write through its environment or a Git link. `tests/test_update_biome.py::test_ci_records_the_same_biome_debt_when_its_scan_is_split` covers the record mismatch. The pinned type gate caught an unsupported keyword in the line-ending read. Use the pinned checker for focused proof. The plan check caught missing test references and commit order. Write the regression rows before adding the tests.

Delivery target: PR
Delivery: Pending — required remote proof.
