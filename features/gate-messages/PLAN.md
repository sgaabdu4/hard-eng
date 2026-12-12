# Shared checks get their package installs, and a freshness hold covers a release series

Status: Ready

## Outcome + scope

(1) When no package reads a change and the full shared group runs, the install gates (role `lockfiles`) of each package run with it, so a shared gate that uses a package's tools passes on a clean checkout (#1098). A run that selects a package, and a change that keeps the secret scan alone, keep the same groups as today. (2) A freshness hold's `version` may name a release series such as `5.*`, which holds each target that starts with `5.`; the hold keys, `until` and its day limit stay, and the failure text and the gates reference say so (#1016). Non-goals: a second test run in a far time zone (#1051, waits for the coordinator's ruling on its CI time); Semgrep time-outs on self-hosted VM runners (#1154, no reproduction); bounded output for every command (#1040).
Journeys: N/A — gate selection and a gate configuration key; no user screen.

## Sources + coverage

Sources: hard-eng issue #1098, read in full; hard-eng issue #1016 with its comment, read in full; hard-eng issues #1154, #1051 and #1040 with their comments, read in full, for the open parts named in Non-goals; the coordinator's brief of 2026-12-12 and the common builder brief, read in full.

## Repository context

Owners: `.hooks/gate_config.py` (`affected_groups`, `shared_for`), `.hooks/gate_schedule.py` (`gate_order` runs every `lockfiles` gate first), `.hooks/freshness.py` (`hold_for`, `validate_holds`, `HOLD_HINT`), `.agents/skills/he/references/gates.md` (the freshness hold text).
Same cause: `affected_groups` returns `[shared_for(...)]` when `changed_packages` selects nothing, so no package gate runs; on the selected path `selected_services` keeps the install gates of each package that holds a selected one. `hold_for` compares `hold["version"] == target`, so a hold names one release.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 2026-12-12: "Task: gate messages and gate cost", with issues #1016, #1098, #1154, #1051 and #1040, "each with its open part from the issue comments".
Proposal — #1098 runs the package installs, not a refusal of a shared gate that uses a package's tools: a refusal would fail projects that pass today; yes — coordinator, "Fix root causes. Do not overengineer; ignore niche edge cases."
Proposal — #1016 takes a series by a trailing `.*`, not a version-order range: a range needs a version parser for each package tool; yes — coordinator, "Do not overengineer; ignore niche edge cases."

## Acceptance + steps

- [ ] Logic: with no package selected and the full shared group running, each package's install gates run before it; a change that keeps the secret scan alone and a run that selects a package keep today's groups → `tests/test_affected_selection.py::test_shared_checks_with_no_package_selected_run_each_package_install`
- [ ] Logic: a hold whose `version` ends in `.*` holds each target that starts with the part before `*`; a plain version holds that release only → `tests/test_freshness_holds.py::test_a_hold_on_a_series_holds_each_release_in_it`
- [ ] Logic: a hold `version` with `*` anywhere but a final `.*` after a nonblank part is refused → `tests/test_freshness_holds.py::test_a_series_hold_names_a_dotted_prefix`
- [ ] Docs: the freshness failure text and the gates reference name the series form → N/A — text; `tests/test_skill_links.py` and `biome ci .agents/skills` run

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, this session; reviews through `challenge`.

## Risks + recovery

Install gates add time to a run that selected no package and ran the full shared group. Recovery: only that run changes; the tests pin the other paths to today's groups. A series hold could hold more releases than meant. Recovery: `until` still ends it within 14 days.

## ux_reference

N/A — no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
