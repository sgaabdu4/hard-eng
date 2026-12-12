# Shared checks get their package installs, and a freshness hold covers a release series

Status: Complete

## Outcome + scope

(1) When no package reads a change and the full shared group runs, the install gates (role `lockfiles`) of each package run with it, so a shared gate that uses a package's tools passes on a clean checkout (#1098). A run that selects a package, and a change that keeps the secret scan alone, keep the same groups as today. (2) A freshness hold's `version` may name a release series such as `5.*`, which holds each target that starts with `5.`; the hold keys, `until` and its day limit stay, and the failure text and the gates reference say so (#1016). (3) A test proves that develop already settles a first Semgrep scan that ran out of time on every file: each rescan names only the files still left, and a file fails only when all 3 scans ran out of time on it (#1154). Non-goals: a second test run in a far time zone (#1051, declined in the Decision below); bounded output for every command (#1040).
Journeys: N/A — gate selection and a gate configuration key; no user screen.

## Sources + coverage

Sources: hard-eng issue #1098, read in full; hard-eng issue #1016 with its comment, read in full; hard-eng issues #1154, #1051 and #1040 with their comments, read in full, for the open parts named in Non-goals; the coordinator's brief of 2026-12-12 and the common builder brief, read in full.

## Repository context

Owners: `.hooks/gate_config.py` (`affected_groups`), `.hooks/dependency_graph.py` (`shared_for`, moved beside `shared_only`, the other half of the no-package choice, so `gate_config.py` stays under its line limit), `.hooks/gate_schedule.py` (`gate_order` runs every `lockfiles` gate first), `.hooks/freshness.py` (`hold_for`, `validate_holds`, `HOLD_HINT`), `.agents/skills/he/references/gates.md` (the freshness hold text).
Same cause: `affected_groups` returns `[shared_for(...)]` when `changed_packages` selects nothing, so no package gate runs; on the selected path `selected_services` keeps the install gates of each package that holds a selected one. `hold_for` compares `hold["version"] == target`, so a hold names one release. `gate_runner.run_limited_gate` already reruns a Semgrep scan on only the files that ran out of time, up to 3 scans (#1183).

Decision: no second test run in a far time zone for #1051; the tests gate keeps its one run in UTC+14 — coordinator, "do not add a second test run. CI speed wins over the far-zone run.", 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 2026-12-12: "Task: gate messages and gate cost", with issues #1016, #1098, #1154, #1051 and #1040, "each with its open part from the issue comments".
Proposal — #1098 runs the package installs, not a refusal of a shared gate that uses a package's tools: a refusal would fail projects that pass today; yes — coordinator, "Fix root causes. Do not overengineer; ignore niche edge cases."
Proposal — #1016 takes a series by a trailing `.*`, not a version-order range: a range needs a version parser for each package tool; yes — coordinator, "Do not overengineer; ignore niche edge cases."

## Acceptance + steps

- [x] Logic: with no package selected and the full shared group running, each package's install gates run before it; a change that keeps the secret scan alone and a run that selects a package keep today's groups → `tests/test_affected_selection.py::test_shared_checks_with_no_package_selected_run_each_package_install`
- [x] Logic: a hold whose `version` ends in `.*` holds each target that starts with the part before `*`; a plain version holds that release only → `tests/test_freshness_holds.py::test_a_hold_on_a_series_holds_each_release_in_it`
- [x] Logic: a hold `version` with `*` anywhere but a final `.*` after a nonblank part is refused → `tests/test_freshness_holds.py::test_a_series_hold_names_a_dotted_prefix`
- [x] Logic: a first Semgrep scan that ran out of time on every file passes once the rescans settle each file, and each rescan names only the files still left → `tests/test_semgrep_rescan.py::test_a_first_scan_that_ran_out_of_time_on_every_file_settles_in_the_rescans`
- [x] Docs: the freshness failure text and the gates reference name the series form; the gates reference stays under the 36,000 bytes that Codex reads → N/A — text; `tests/test_skill_links.py`, `tests/test_freshness_steps.py` and `biome ci .agents/skills` run

## Baseline + execution

Result: Failed
Evidence: On develop, `test_shared_checks_with_no_package_selected_run_each_package_install[True]` failed with only the shared group selected; the series-hold tests failed 7 of 10. The every-file Semgrep case passed on develop, so #1154's rescan part was already there.
Execution: One builder, this session; reviews through `challenge`.

## Risks + recovery

Install gates add time to a run that selected no package and ran the full shared group. Recovery: only that run changes; the tests pin the other paths to today's groups. A series hold could hold more releases than meant. Recovery: `until` still ends it within 14 days.

## ux_reference

N/A — no visible UI.

## Verification

Result: Passed
Evidence: Selection tests 72 passed; the tests that read the selection path 597 passed, with 3 more: two Stop tests that failed only while `freshness.py` was being edited (rerun 7 passed), and a shard test that needs pytest-xdist, which fails on develop here too; the hold, freshness, doc-reader and skill-link tests 224 passed; `biome ci .agents/skills` passed; ruff, ruff format and pyrefly passed on the changed files; Semgrep `performance.yaml` found nothing on the three changed hook files.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
