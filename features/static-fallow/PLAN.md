# `check --static` runs the Fallow gate without its coverage option

Status: Complete

## Outcome + scope

In `check --static`, a Fallow gate run by a native command runs without its coverage option, also when its folder's tests gate writes the coverage file that Fallow finds by default. Fallow then reads a coverage file it finds, or estimates coverage from what the tests reach, and coverage changes only the CRAP score, so complexity, dead code and duplicates run. Before, `--static` left out every such gate, so a complexity or duplicate failure showed only at the full check (#1168). A Fallow gate whose settings or package script name a coverage file stays left out, and the printed line names it. Non-goals: the full check, which keeps the coverage-based scores; Dart Decimate, which exits 2 with "coverage data not found" when its CRAP limit is set, as Hard Eng requires (measured with 0.0.82, also with `--max-crap 0`).
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: issue #1168, read in full
Reviewer: N/A — one issue, read in full
Deliverables: None
Review declined: .hooks/gate_schedule.py:274 .hooks/resolved_settings.py:327 .hooks/fallow_resolved.py:191 a committed coverage map that `--static` lets Fallow find by itself escapes the provenance rule :: 0 of 33 projects track a `coverage-final.json`, and the full check that CI runs keeps the provenance rule, so no merge depends on the static result; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10)
Review declined: .hooks/reports.py:100 .hooks/fallow_report.py:681 .hooks/debt.py:526 an estimated CRAP line in `--static` does not match a recorded measured line, so it shows as new debt :: no project's recorded debt holds a Fallow complexity line (the one base record, 6,375 lines, holds none; the other bases hold no debt file), and recorded debt only shrinks; same goal quote

- #1168, `--static` runs no complexity, dead code or duplicate check in a JavaScript project whose Fallow gate reads coverage: In scope — In `--static`, a native Fallow gate that names a coverage file runs without that option

## Repository context

Owners: `.hooks/gate_schedule.py` (`needs_coverage`, which decides what `--static` leaves out) and `.hooks/reports.py` (`quick_groups`, which builds the `--static` gate list).
Same cause: `needs_coverage` treated every coverage read as a need, but Fallow needs a coverage file only when one is named, and Dart Decimate needs one whenever its CRAP limit is set.
Single source: `needs_coverage` stays the one place that decides what `--static` leaves out; `without_coverage` sits beside it.
Facts: Fallow 3.55 help says coverage "Affects CRAP scores only". On a fixture, Fallow with no coverage file exits 0 with `coverage_model: static_estimated`, and fails a function with 25 branches (exit 1). A named coverage file that is missing exits 2. A stale coverage file that lacks a new function gives that function no false CRAP finding.
Projects: 25 Fallow gates in 29 projects with a coverage reader are native commands; 9 name a coverage file, 16 read the default file. 55 Dart Decimate gates stay left out.
Removed: `writes_default_map` and `FALLOW_DEFAULT_MAP` lose their only caller, since a default coverage file no longer keeps a Fallow gate out of `--static`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's standing goal says "fix all the issues and ensure everything works" (owner, 2026-12-11)

## Acceptance + steps

- [x] In `--static`, a native Fallow gate that names a coverage file runs without that option, and one whose folder's tests gate writes the default coverage file runs as it is; a Dart Decimate gate stays left out → `tests/test_quick_check.py::test_a_static_check_leaves_out_the_gates_that_need_the_tests_coverage`
- [x] A Fallow gate whose settings or package script name a coverage file stays left out → `tests/test_quick_check.py::test_a_static_check_keeps_a_fallow_gate_only_when_it_names_no_coverage_file`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on the starting code (branch head `49743edda` on develop `be5259211`, with this plan): exit 0; performance, tests and security are left to CI.
Execution: the task owner builds it on the #1166 branch, one PR for both; a red test commit, then the fix commit; `challenge --local` and `check --plan-stage Complete` run once at the end.

## Risks + recovery

A function that the tests reach only through paths the module graph cannot see gets a lower estimated coverage in `--static` than the full check measures, so `--static` can report a CRAP finding that the full check does not. The full check stays the judge. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_quick_check.py` 37 passed and the callers' tests with the React Doctor hook test 470 passed; the red test failed first; Fallow 3.55 and Dart Decimate 0.0.82 runs on fixtures as listed in Repository context; pyrefly 1.5.2 0 diagnostics; Semgrep performance rules 0 findings; `check --base origin/develop --plan-stage Complete` at the branch head, with performance, tests and security left to CI.
Retro: (1) Escaped bug: `--static` left out every Fallow gate that reads coverage, though Fallow needs a coverage file only when one is named; a project's agent found it twice in one task (#1168) → `tests/test_quick_check.py::test_a_static_check_leaves_out_the_gates_that_need_the_tests_coverage` → step: before a mode leaves out a gate for a missing input, run the tool once without that input.
E2E: N/A — a Hard Eng command with no user journey; the tests run `quick_groups` on fixture gate lists.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
