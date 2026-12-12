# `check --static` runs a Bun script's Fallow command without its coverage option

Status: Ready

## Outcome + scope

In `check --static`, a Fallow gate that runs `bun run <script>`, whose script runs one Fallow command, runs that Fallow command through `bun x` without its coverage option. The project's own Fallow runs, complexity, dead code and duplicates are checked, and Fallow estimates coverage or reads a coverage file it finds. Before, the release of 12 Dec covered only a native `fallow ...` gate, so a gate run through a package script that names `--coverage` stayed left out, and the project that reported #1168 runs its gate that way. A script gate stays left out when its script cannot be read, runs more than one Fallow command, runs with another package manager, or when Fallow settings name a coverage file. Non-goals: the full check; Dart Decimate.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: issue #1168 with its reopen comment, read in full
Reviewer: N/A — one issue, read in full
Deliverables: None

- #1168, the reporter's gate runs `bun run check:fallow`, whose script names `--coverage`, so `--static` still left it out: In scope — In `--static`, a Bun script gate that runs one Fallow command runs it through `bun x` without its coverage option

## Repository context

Owners: `.hooks/fallow_settings.py` (`without_coverage`, which rewrites a Fallow gate for `--static`, moved here from `gate_schedule.py` beside `script_fallow`), `.hooks/fallow_report.py` (the Fallow report check) and `.hooks/reports.py` (`quick_groups`, which passes the package folder).
Same cause: `without_coverage` read only a native Fallow command, though `fallow_settings.script_fallow` already reads the Fallow command of a package script.
Single source: `script_fallow` stays the one reader of a script's Fallow command; `without_coverage` reuses it.
Facts: in one installed project, the script's Fallow command without coverage estimates coverage and reports 11 functions over the CRAP limit, all CRAP only; the full check, with measured coverage, passes them. So an estimated CRAP score cannot be judged against the limit. Plain `fallow` (Fallow 3.54.0) exits 2 on `--max-crap`, which only `fallow health` takes, so the limit cannot be raised on the command line; each finding names what it exceeded and its coverage source.
Projects: 1 of the 5 harness projects with a Fallow gate runs it through a Bun script whose Fallow command names `--coverage`; the 4 others run native commands.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's standing goal says "fix all the issues and ensure everything works" (owner, 2026-12-11)

## Acceptance + steps

- [ ] In `--static`, a Bun script gate that runs one Fallow command runs it through `bun x` without its coverage option, also when the script runs the tests first; a script whose Fallow settings name a coverage file, an unreadable script and a missing script stay left out → `tests/test_quick_check.py::test_a_static_check_keeps_a_fallow_gate_only_when_it_names_no_coverage_file`

- [ ] In `--static`, a Fallow gate passes when its only findings are over the CRAP limit and scored from estimated coverage, and prints how many it left to the full check; a CRAP finding from measured coverage, a cyclomatic finding, and the same report outside `--static` still fail; the Fallow command keeps its words apart from the coverage option, as plain `fallow` refuses `--max-crap` → `tests/test_report_findings.py::test_a_static_fallow_run_leaves_only_crap_scores_from_estimated_coverage_to_the_full_check`, `tests/test_quick_check.py::test_a_static_check_leaves_out_the_gates_that_need_the_tests_coverage`

## Baseline + execution

Result: Passed
Evidence: develop `b73cf2daa` is the branch point; CI passed all 31 checks on its PR head `141501b5d` (same tree), and `ship --stage delivered` passed at `b73cf2daa`; this plan adds no code.
Execution: the task owner builds it; a red test commit, then the fix commit; `challenge --local`, the Complete check and hook work run together at the end.

## Risks + recovery

`bun x fallow` runs the project's installed Fallow; a project with no local Fallow would fetch it, as `bunx` does. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
Retro: Pending
E2E: N/A — a Hard Eng command with no user journey; the tests run `quick_groups` on fixture gate lists.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
