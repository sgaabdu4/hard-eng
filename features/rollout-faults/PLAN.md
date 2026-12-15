# A direct Fallow or dart-decimate gate records its findings from the native report, so the update record and the update PR judge agree

Status: Ready

## Outcome + scope

A gate that runs `fallow` directly with no `report` block now gets Fallow's native report from setup and update: `--format json --output-file coverage/fallow-<gate>.json` and a `fallow` report (#1332). Its debt record then holds only Fallow's findings, as Hard Eng's own Fallow gate already does through `PLACED_REPORTS`. Before, it recorded every stdout line. That included Fallow's cache log lines (`WARN Cache format upgraded`), its churn timing note, and advisory text about change coupling and refactoring targets, all of which change with cache state and Git history. So `adopt --update` and the update PR judge derived different records for one tree and base, and the printed `adopt --update` step could not fix it. The Dart boundary gate that setup adds runs `dart-decimate` with no report; it gets dart-decimate's native report the same way. The check, its metric and its thresholds stay the same.
Non-goals: a filter list of tool log lines; a report for tools Hard Eng has no report reader for; a project's own command for such a tool.
Journeys: N/A — Hard Eng has no app UI; only gate commands and the debt record change.

## Sources + coverage

Sources: issue #1332, read in full; the coordinator's briefs of 15 Dec 2026, read in full; the rollout dry run notes on this Mac (local only).
Reviewer: Pending — the coordinator starts a second reader at this plan's first commit.
Deliverables: None

- Recorder and judge agree: In scope — A direct fallow gate records the same lines when only its log lines change
- The record does not move between update commits: In scope — Fallow's JSON findings for one tree are the same across commits that add no finding; only advisory text moved
- Gates Hard Eng sets up with no report: In scope — the Dart boundary gate gets dart-decimate's native report; the other gates run tools with no report reader and stay
- Cache rebuild between two Fallow versions: Out of scope — measured, about 0.1 s per run; Fallow names its cache folder only through the `FALLOW_CACHE_DIR` environment variable, which a gate command cannot carry; queued for the speed plan

## Repository context

Owners: `project_setup.strict_scanner_flags` upgrades older scanner gates on every setup and update; `project_setup.adapt_boundaries` adds or removes the Dart boundary gate; `debt.fingerprints` takes a gate's record from `PLACED_REPORTS` when the gate has a `fallow` or `dart-decimate` report, and from stdout lines when it has none.
Same cause: any gate with no report records raw stdout lines, so a tool that prints log lines makes its record unstable. The gates Hard Eng sets up with no report: JavaScript `format-lint`, `focused-tests`, `typing-style` (Biome), `types` (tsc), `lockfile` (Bun); Python `format`, `lint`, `complexity`, `annotations` (Ruff), `types` (Pyrefly), `dead-code` (Vulture), `lockfile` (uv); Dart `format`, `types-lint` (dart analyze), `lockfile`, and the added `lint:boundaries` (dart-decimate); Deno `format`, `lint`, `types`, `typing-style`, `lockfile`; Swift `format-lint`; the added `shellcheck` gate. Of these tools only dart-decimate has a report reader in Hard Eng, so only the Dart boundary gate changes. A project's own command stays as it is, except a direct `fallow` gate, which is this fault.
Single source: `fallow_report.with_native_report` gives a gate its report and path from the gate name; `strict_scanner_flags` and `adapt_boundaries` both call it.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 15 Dec 2026 under the owner's standing goal: fix the faults that keep the rollout red.

## Acceptance + steps

- [ ] Regression: A direct fallow gate with no report gets Fallow's native report, and a gate with its own report or a script is left as it is → `tests/test_gate_tools.py::test_a_direct_fallow_gate_without_a_report_gets_its_native_report` fails before the fix in `.hooks/project_setup.py` and passes after
- [ ] Regression: A direct fallow gate records the same lines when only its log lines change → `tests/test_gate_tools.py::test_a_direct_fallow_gate_records_the_same_lines_when_only_its_log_lines_change` fails before the fix in `.hooks/project_setup.py` and passes after
- [ ] Regression: The Dart boundary gate that setup adds carries dart-decimate's native report, an older one gets it on update, and a redundant one is still removed → `tests/test_gate_tools.py::test_the_dart_boundary_gate_carries_its_native_report` fails before the fix in `.hooks/project_setup.py` and passes after
- [ ] On the sealed copy of an installed project, phase C runs twice with an update commit between, and the `lint:boundaries` record is identical, with no HE-DEBT-SHRINK-ONLY record mismatch → N/A — a manual proof on a local copy, recorded in Verification

## Baseline + execution

Result: Failed as expected
Evidence: On the test commit's tree with no fix, the three tests fail by assertion: the direct gate's command has no `--format`; the two records differ by the `WARN Cache format upgraded` and `note: git churn analysis took` lines; the added Dart boundary gate has no report.
Execution: The task owner, this session.

## Risks + recovery

An upgraded gate now shows its findings from the report instead of Fallow's own text, as Hard Eng's other Fallow gate does, and on a pass the report is read for skipped analyses. The first update after this release rewrites the record of such a gate from text lines to findings; `adopt --update` on the update branch derives it, as for any update. Undo: revert the commits.

## ux_reference

N/A — no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — the update path is proved on a sealed local copy of an installed project.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI call.
Retro: Pending
Delivery target: Merge
Delivery: Pending — branch `fix/rollout-faults` from develop 467d95a42; a PR into develop with `Closes #1332`, after #1330 lands.
