# Migrate formatter pins before recording update debt

Status: Complete

## Outcome + scope

A Hard Eng update migrates the tracked Biome config and formats tracked files before recording old findings. The local recording and CI judge agree for the same tree.
Journeys: Run the update for an installed project, record its old findings, and judge the resulting branch in CI.

## Sources + coverage

Sources: [Issue #1354](https://github.com/sgaabdu4/hard-eng/issues/1354) read in full.
Reviewer: N/A — one short source.
Deliverables: None.

- Formatter pin move: In scope — A verified update migrates Biome configuration and formats tracked files in the update commit before the debt scan.
- Recording parity: In scope — The CI judge accepts the same Biome debt that the local recorder derives from the same tree.

## Repository context

Owners: `setup.py` runs the incoming release's plan before `.hooks/update.py` and `.hooks/update_runner.py` write the update commit. `.hooks/tool_setup.py` owns the pin. `.hooks/debt_update.py` owns the deferred judge and uses `.hooks/debt.py` fingerprints.
Same cause: An installed project repaired the schema and five files manually. The new release's setup plan is the incoming tool's first entry point under an old updater. A search of the pinned tools and shipped configs found Biome as the only formatter with a schema tied to its CLI version. CI uses the update scan's child coverage for each root Biome gate whose output the judge uses. The updater reuses the gate's JavaScript file selection for directory targets.
Single source: The formatter version comes from `TOOL_VERSIONS` in `.hooks/tool_setup.py`. The update uses the existing static pin reader. The installed output is checked against a replay of the same setup plan.

The Mac record had 18 findings in the child gate. GitHub Actions changes five error glyphs and three information glyphs and adds five annotations. The deferred root gate loses the already-run child from its scan scope, so it reports the same five files again. Each CI scope produces 23 lines, and ten child lines match the record. A synthetic root and child package run with Biome 2.6.11 reproduced eight extra and 36 missing lines.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The implementation request authorizes the fix and the two separate red test commits. The coordinator controls publication.

## Acceptance + steps

- [x] Regression: A verified update migrates Biome configuration and formats tracked files in the update commit before the debt scan. `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt` checks the commit, debt and isolation from external configs and linked files in `setup.py`, `.hooks/update.py`, `.hooks/update_drops.py`, `.hooks/update_gates.py` and `.hooks/update_runner.py`. The proof requires every generated formatter edit and its committed mode.
- [x] The update stops with an exact recovery step when Biome cannot migrate or format its tracked tree. `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt[migrate]` and `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt[format]` check that either refusal leaves the branch at its base with no new debt file.
- [x] Regression: The CI judge accepts the same Biome debt that the local recorder derives from the same tree. `tests/test_update_biome.py::test_ci_records_the_same_biome_debt_when_its_scan_is_split` covers GitHub Actions diagnostics with the root or child gate running first in `.hooks/debt.py`, `.hooks/debt_update.py` and `.hooks/gate_runner.py`.

## Baseline + execution

Result: Passed
Evidence: The scoped `check --full --base origin/develop` passed both secret scans, and ten focused tests passed. Hard Eng and Canary passed on the starting commit in CI. The duplicate unscoped local baseline was stopped before editing.
Execution: One builder. Commit each focused failing test before production edits. Run the four hook work entries and the Complete gate before `challenge`.

## Risks + recovery

Generate the migration in an isolated tree from the shipping base. If Biome refuses it, report the failed step and leave the debt scan pending. Older updaters compare text after translating line endings. If an update needs a line-ending-only edit, setup refuses with the affected paths and the base change needed to retry.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Passed
Evidence: Both original regressions failed before the fixes. Real Biome 2.6.11 reproduced the reported counts on a synthetic tree. Native cases covered both config extensions, a Biome 1 config without a schema, the default-config gate, explicit format and lint targets, CLI indentation, a locked config dependency and an inherited child. Deno keeps ownership of its formatter. A separate Biome check with formatting disabled leaves the default scope intact. Linked configs and native migration output with a duplicate root key stop the update before debt recording. The CI fixtures exercise both scan orders, a root-only change, `env`, Bun and shell launchers, and a previously recorded timing line.
E2E: Passed — the installed fixture committed the schema and formatted tracked source, including a line-ending-only change and files with Git line-ending conversion. The recorder folded its zero-debt result into that commit. CI judges committed Git blobs and modes from the replay and ignores inherited Biome config overrides. Removing a generated edit or changing its executable mode disqualifies the branch as a sole update.
Real service: N/A — the implementation uses the existing native tool provisioner and adds no service call.
AI calls: N/A — the update and debt judge are deterministic.
Retro: `tests/test_update_biome.py::test_an_update_migrates_and_formats_before_recording_biome_debt` covers the pin move, cleared debt and complete replay. `tests/test_update_biome.py::test_ci_records_the_same_biome_debt_when_its_scan_is_split` covers the record mismatch. `tests/test_update_biome.py::test_biome_update_formats_only_files_in_the_directory_gate` covers untouched vendor and generated files and an out-of-scope parse error. Keep exact variable rules out of the general regex when a string check suffices, and keep the list in the switch-off reference in step with gate validation. `tests/test_line_counts.py::test_installed_hooks_fit_the_project_file_limit` applies the installed project's file limit to the shipped hooks.

Delivery target: Merge
Delivery: Pending — PR checks and merge on develop.
