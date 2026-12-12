# Shared checks get their package installs, and a freshness hold covers a release series

Status: Complete

## Outcome + scope

(1) When no package reads a change and the full shared group runs, the install gates (role `lockfiles`) run with it for each package whose install tool a shared gate also runs, so a shared `uv run` finds what `uv sync` installs on a clean checkout (#1098); an install whose tool no shared gate runs, such as `pod install`, stays out. A run that selects a package, and a change that keeps the secret scan alone, keep the same groups as today. (2) A freshness hold's `version` may name a release series such as `5.*`, which holds each target that starts with `5.`; the hold keys, `until` and its day limit stay, and the failure text and the gates reference say so (#1016). (3) A test proves that develop already settles a first Semgrep scan that ran out of time on every file: each rescan names only the files still left, and a file fails only when all 3 scans ran out of time on it (#1154). Non-goals: a second test run in a far time zone (#1051, declined in the Decision below); bounded output for every command (#1040, open in the Decision below).
Journeys: N/A — gate selection and a gate configuration key; no user screen.

## Sources + coverage

Sources: hard-eng issue #1098, read in full; hard-eng issue #1016 with its comment, read in full; hard-eng issue #1154 with its comments, read in full, for Outcome 3; hard-eng issues #1051 and #1040 with their comments, read in full, for the open parts named in Non-goals; the coordinator's brief of 2026-12-12, its answers of 2026-12-12 and the common builder brief, read in full.
Reviewer: A second reader read only the issues, the coordinator's words and this plan. It found 8 gaps. Repaired: the hook_work proof and the counted install work; the #1154 row now cites the all-3-scans test too; the Docs row cites the hint test; the Owners line marks `gate_schedule.py` read only; Sources names #1154 as Outcome 3; the Proposals quote the coordinator's answers; Decision lines for #1154 and #1040; #1098 installs only the packages whose install tool a shared gate runs. Declined: none.
Deliverables: None
- #1098 a shared gate with no package selected finds the package tools it runs: In scope — the install gates whose first word names a tool that a shared gate starts directly come before it
- #1016 a hold covers a range of releases, not one: In scope — a hold whose `version` ends in `.*` holds each target that starts with the part before `*`
- #1016 the failure text says how to write the hold: In scope — the freshness failure text and the gates reference name the series form
- #1154 Semgrep time-outs on slow runners fail all 3 scans: In scope — a first Semgrep scan that ran out of time on every file passes once the rescans settle each file
- #1051 a second test run in a far time zone: Later — user, the coordinator's answers of 2026-12-12: "do not add a second test run. CI speed wins over the far-zone run."
- #1040 bounded output for every command: Later — user, the coordinator's answers of 2026-12-12: "report open unless the cheap owner appears"

## Repository context

Owners: `.hooks/gate_config.py` (`affected_groups`), `.hooks/dependency_graph.py` (`shared_for`, moved beside `shared_only`, the other half of the no-package choice, so `gate_config.py` stays under its line limit), `.hooks/freshness.py` (`hold_for`, `validate_holds`, `HOLD_HINT`), `.agents/skills/he/references/gates.md` (the freshness hold text). Read only: `.hooks/gate_schedule.py` (`gate_order` runs every `lockfiles` gate first).
Single source: `dependency_graph.shared_for` owns the no-package choice; `freshness.holds_release` owns hold matching for freshness and tool-pin holds.
Same cause: `affected_groups` returns `[shared_for(...)]` when `changed_packages` selects nothing, so no package gate runs; on the selected path `selected_services` keeps the install gates of each package that holds a selected one. `hold_for` compares `hold["version"] == target`, so a hold names one release. `gate_runner.run_limited_gate` already reruns a Semgrep scan on only the files that ran out of time, up to 3 scans (#1183).

Decision: no second test run in a far time zone for #1051; the tests gate keeps its one run in UTC+14 — coordinator, "do not add a second test run. CI speed wins over the far-zone run.", 2026-12-12
Decision: #1154's rescan part is fixed by #1183; this change adds the every-file test as proof — coordinator, "if develop already passes it, report #1154 as fixed by the earlier change with that test as proof", 2026-12-12
Decision: #1040 stays open; no cheap owner for bounded output of every command appeared — coordinator, "report open unless the cheap owner appears", 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 2026-12-12: "Task: gate messages and gate cost", with issues #1016, #1098, #1154, #1051 and #1040, "each with its open part from the issue comments".
Proposal — #1098 runs the package installs, not a refusal of a shared gate that uses a package's tools: a refusal would fail projects that pass today; yes — coordinator, "#1098: the install option is right. Go.", 2026-12-12
Proposal — #1016 takes a series by a trailing `.*`, not a version-order range: a range needs a version parser for each package tool; yes — coordinator, "#1016: build the hold part only if it stays small, as you say.", 2026-12-12
Review declined: `judge_settings` reads tool settings before the installs run, so `uv run --no-sync ruff` can fail (`.hooks/gate_runner.py:775`, `.hooks/resolved_settings.py:450`, `.hooks/command_words.py:83`) :: develop does the same on every path, and this change adds no new reader of settings
Review declined: an install-only group marks a package ready before its generated gate runs (`.hooks/dependency_graph.py:379`, `.hooks/process_group.py:315`, `.hooks/reports.py:104`) :: develop already does this through the install-only groups of `selected_services`; it needs a compound case that no real run reached
Review declined: `.hooks/dependency_graph.py:379` `.hooks/reports.py:95` a quick run after an AGENTS.md edit keeps a `uv sync` whose only shared reader has a role that quick mode drops :: quick mode keeps each install that has not run in the checkout, as develop does for a selected package; it runs once, then the install record skips it
Review declined: `.hooks/dependency_graph.py:370` `tests/test_affected_selection.py:609` a shared gate that starts `uv` through `sh -c` with an environment prefix gets no `uv sync` :: the match covers tools a shared gate starts directly; a wrapped start keeps develop's result, and no real shared group seen starts a package tool through a shell
Review declined: `.hooks/dependency_graph.py:365` `tests/test_typing_gate_migration.py:447` a shared `bunx` gate gets no `bun install`, while `bun x` does :: the same scope: `bunx` names no install tool, so it keeps develop's result; reading each launcher form is an open set that this change does not take on
Review declined: `.hooks/dependency_graph.py:378` `.hooks/tool_setup.py:291` an AGENTS.md edit schedules `bun install` when the only shared Bun command is an old `bun x react-doctor` gate that the runner starts as `react-doctor` :: setup writes the gate as `react-doctor` in a package, so only an old unmigrated root gate reaches it, and the cost is one install with the same result
Review declined: `.hooks/dependency_graph.py:378` `.hooks/reports.py:92` `.hooks/ci_jobs.py:168` a `uv sync` stays when a local run leaves its shared reader to CI or `--only-language` drops it :: develop runs a selected package's install the same way when its readers are left to CI; the language filter is a narrow manual path
Review declined: a series form also applies to tool-pin holds (`.hooks/freshness.py:494`, `.hooks/tool_pins.py:150`, `features/pin-every-tool/PLAN.md:37`) :: it applies only when someone writes `.*` there, and `until` still ends the hold within 14 days

## Acceptance + steps

- [x] Logic: with no package selected and the full shared group running, the install gates whose first word names a tool that a shared gate starts directly come before it; an install with another tool, or one started through `sh` or `bash`, stays out; a change that keeps the secret scan alone and a run that selects a package keep today's groups → `tests/test_affected_selection.py::test_shared_checks_with_no_package_selected_run_each_package_install`
- [x] Regression: with no package selected, a shared `uv run` gate ran before any `uv sync` install → `tests/test_affected_selection.py::test_shared_checks_with_no_package_selected_run_each_package_install`, fixing `.hooks/dependency_graph.py` and `.hooks/gate_config.py`
- [x] Logic: a hold whose `version` ends in `.*` holds each target that starts with the part before `*`; a plain version holds that release only → `tests/test_freshness_holds.py::test_a_hold_on_a_series_holds_each_release_in_it`
- [x] Logic: a hold `version` with `*` anywhere but a final `.*` after a nonblank part is refused → `tests/test_freshness_holds.py::test_a_series_hold_names_a_dotted_prefix`
- [x] Logic: a first Semgrep scan that ran out of time on every file passes once the rescans settle each file, and each rescan names only the files still left → `tests/test_semgrep_rescan.py::test_a_first_scan_that_ran_out_of_time_on_every_file_settles_in_the_rescans`, with `tests/test_semgrep_rescan.py::test_a_file_that_every_scan_ran_out_of_time_on_fails_and_the_message_counts_the_scans` for the all-3-scans case
- [x] Docs: the freshness failure text and the gates reference name the series form; the gates reference stays under the 36,000 bytes that Codex reads → `tests/test_freshness_steps.py::test_a_stale_dependency_names_the_hold_beside_the_separate_pr`; `tests/test_skill_links.py` and `biome ci .agents/skills` run

## Baseline + execution

Result: Passed
Evidence: On develop the existing selection, freshness and Semgrep rescan tests passed. The new tests show the gaps: `test_shared_checks_with_no_package_selected_run_each_package_install[True]` failed with only the shared group selected, and the series-hold tests failed 7 of 10. The every-file Semgrep case passed on develop, so #1154's rescan part was already there.
Execution: One builder, this session; reviews through `challenge`.

## Risks + recovery

Install gates add time to a run that selected no package and ran the full shared group. Recovery: only that run changes; the tests pin the other paths to today's groups. A series hold could hold more releases than meant. Recovery: `until` still ends it within 14 days.

## ux_reference

N/A — no visible UI.

## Verification

Result: Passed
Evidence: Selection tests 72 passed; the tests that read the selection path 597 passed, with 3 more: two Stop tests that failed only while `freshness.py` was being edited (rerun 7 passed), and a shard test that needs pytest-xdist, which fails on develop here too; the hold, freshness, doc-reader and skill-link tests 224 passed; `biome ci .agents/skills` passed; ruff, ruff format and pyrefly passed on the changed files; Semgrep `performance.yaml` found nothing on the three changed hook files. After review round 3 and the rebase onto develop 6e3f195a8: selection, hold, freshness, tool-pin, Semgrep rescan and skill-link tests 264 passed. `hook_work.py --base origin/develop` on an installed case project at 1bd1f9198: pre-push 566,984 calls and 1,683 regex compiles on both sides; session 258,902 calls against 258,780, inside its 400-call noise, with equal imports, file opens, process starts and regex compiles; guard equal; each says "counts head <= base: yes" and the CPU difference is inside the control band; Stop found nothing to check.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: (1) Gap on develop: a shared `uv run` with no package selected ran before any `uv sync` → `tests/test_affected_selection.py::test_shared_checks_with_no_package_selected_run_each_package_install`. (2) The first #1098 fix installed every package, so one AGENTS.md edit could start a CocoaPods job; the review caught it and the same test now keeps that install out.

Delivery target: Merge
Delivery: Pending — required remote proof.
