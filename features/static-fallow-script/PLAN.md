# `check --static` runs a Bun script's Fallow command without its coverage option

Status: Complete

## Outcome + scope

In `check --static`, a Fallow gate that runs `bun run <script>`, whose script runs one Fallow command, runs that command as a native Fallow command without its coverage option, as Hard Eng runs its own Fallow for every Fallow gate. Complexity, dead code and duplicates are checked, and Fallow estimates coverage or reads a coverage file it finds. Before, the release of 12 Dec covered only a native `fallow ...` gate, so a gate run through a package script that names `--coverage` stayed left out, and the project that reported #1168 runs its gate that way. A Fallow gate that is not one native Fallow command after this stays left out, as does one whose Fallow settings name a coverage file. In `--static`, a Fallow finding over the CRAP limit alone, scored from estimated coverage, is left to the full check with a printed count; all other findings fail as before. Non-goals: the full check; Dart Decimate.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: issue #1168 with its reopen comment, read in full
Reviewer: N/A — one issue, read in full
Deliverables: None

- #1168, the reporter's gate runs `bun run check:fallow`, whose script names `--coverage`, so `--static` still left it out: In scope — In `--static`, a Bun script gate that runs one Fallow command runs it as a native Fallow command without its coverage option
Review declined: .hooks/gate_runner.py:751 .hooks/gate_config.py:700 .hooks/project_setup.py:212 tests/test_quick_check.py:347 the original gate is validated before the static choice, so a script that chains tests and Fallow, or a missing script, fails gate loading :: loading refuses those gates in every mode, before any static choice, and 0 of the 26 Fallow gates in the 34 harness projects use one; the static choice only sees gates that load
Review declined: .hooks/reports.py:752 .hooks/reports.py:796 a static report with an estimated CRAP finding and a blocking finding prints the estimated one beside the blocking one :: the gate still fails on the blocking finding; the extra line is a real Fallow finding that the full check also judges, so only the output differs
Review declined: .hooks/fallow_report.py:377 .hooks/fallow_report.py:640 a native `fallow audit` gate keeps its estimated CRAP findings under `complexity`, which the static filter does not read :: 0 of the 26 Fallow gates in the 34 harness projects run a native audit that `--static` keeps; the 3 audit gates run through `sh -c` or a script with an environment prefix, which `--static` leaves out
Review declined: .hooks/reports.py:116 a static check builds the chosen gate lists, then rewrites their Fallow commands in a second pass :: the second pass touches each chosen gate once in memory, microseconds beside gates that run for seconds; one pass needs the Fallow settings import before the static choice, so every quick run would load it
Review declined: .hooks/gate_schedule.py:61 .hooks/reports.py:90 tests/conftest.py:168 a process-wide static flag instead of passing the mode with the run :: the flag follows `CI_LEAVES`, set in the same function that picks the run's gates, and one check runs per process; passing the mode needs new parameters through `run_gates` and the gate runner in `gate_runner.py`, which is at the 1000-line limit

## Repository context

Owners: `.hooks/fallow_settings.py` (`without_coverage`, which rewrites a Fallow gate for `--static`, moved here from `gate_schedule.py`; `names_coverage`, which leaves out any Fallow gate that is not one native command after the rewrite, so one rule decides both; `static_pass`, the static exit 1 decision), `.hooks/fallow_report.py` (the Fallow report check), `.hooks/gate_schedule.py` (`STATIC_RUN`, beside `CI_LEAVES`) and `.hooks/reports.py` (`quick_groups`, which passes the package folder, and which loads the Fallow settings module only for a static run or a Fallow scan, so the pre-push hook loads no extra module).
Same cause: `without_coverage` read only a native Fallow command, though the gate check's `command_words.expanded` already reads the words of a package script and `native_fallow_command` the Fallow command in them.
Single source: `expanded` reads the script for the gate check and for `without_coverage`, and `native_fallow_command` accepts only the launchers the Fallow argument check reads; the own script parser `script_fallow` is removed, as it followed nested steps that the gate check does not judge. Only the plain `bun run <script>` form is rewritten, so a `--cwd` form keeps its package folder by being left out.
Facts: in one installed project, the script's Fallow command without coverage estimates coverage and reports 11 functions over the CRAP limit, all CRAP only; the full check, with measured coverage, passes them. So an estimated CRAP score cannot be judged against the limit. Plain `fallow` (Fallow 3.54.0) exits 2 on `--max-crap`, which only `fallow health` takes, so the limit cannot be raised on the command line; each finding names what it exceeded and its coverage source.
Projects: 1 of the 5 harness projects with a Fallow gate runs it through a Bun script whose Fallow command names `--coverage`; the 4 others run native commands.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's standing goal says "fix all the issues and ensure everything works" (owner, 2026-12-11)

## Acceptance + steps

- [x] In `--static`, a Bun script gate that runs one Fallow command runs it as a native Fallow command without its coverage option, so the settings check before the run reads it; a script whose Fallow settings name a coverage file, a chained script, a missing script, a `bun --cwd` gate, an implicit `bun <script>` gate and a script that runs Fallow through `uv run` stay left out, and so does any Fallow gate that is not one native command after the rewrite; the printed line names both reasons → `tests/test_quick_check.py::test_a_static_check_keeps_a_fallow_gate_only_when_it_names_no_coverage_file`

- [x] In `--static`, a Fallow gate passes when its only findings are over the CRAP limit and scored from estimated coverage, and prints how many it left to the full check; the decision whether a static exit 1 passes lists no git files, while a failing report's printed findings still drop SDK binaries; a CRAP finding from measured coverage, a cyclomatic finding, the same report outside `--static`, a static exit 1 that left nothing to the full check, and one that also found a clone group in generated files still fail; the Fallow command keeps its words apart from the coverage option, as plain `fallow` refuses `--max-crap` → `tests/test_report_findings.py::test_a_static_fallow_run_leaves_only_crap_scores_from_estimated_coverage_to_the_full_check`, `tests/test_report_findings.py::test_a_static_fallow_run_that_exits_1_and_left_nothing_to_the_full_check_fails`, `tests/test_report_findings.py::test_a_static_fallow_run_that_also_found_a_generated_clone_fails`, `tests/test_quick_check.py::test_a_static_check_leaves_out_the_gates_that_need_the_tests_coverage`

## Baseline + execution

Result: Passed
Evidence: develop `b73cf2daa` is the branch point; CI passed all 31 checks on its PR head `141501b5d` (same tree), and `ship --stage delivered` passed at `b73cf2daa`; this plan adds no code.
Execution: the task owner builds it; a red test commit, then the fix commit; `challenge --local`, the Complete check and hook work run together at the end.

## Risks + recovery

The static run uses Hard Eng's pinned Fallow, as the full check does for a script gate, so a newer project pin is not used in either mode. Recovery: revert the fix commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: 20 focused test files picked by the callers of `quick_groups`, `scanner_result` and the Fallow report check, with the React Doctor hook test: 1075 passed, then 446 for the 8 files that the type, complexity and two review rounds of repairs reach, then 270 for the 4 files of round 3, and `check --quick` passed; each new test failed first (the estimated case did not pass; the script gate kept `bun x`; an exit 1 with nothing left to the full check passed; a chained script was kept; an exit 1 with a generated clone passed; the `--cwd`, implicit and `uv run` forms were kept; the left-out line named one reason; the static exit 1 decision listed git files for SDK binaries); the static exit 1 decision reads the report once, as a second read of the real 634 KB report cost about 58 ms; the gate's `pyrefly@latest`, `ruff@latest` complexity rules and `vulture@latest` pass; a static run records no check pass, as `clean_start` skips a partial run; Semgrep performance rules on the 4 changed hook files 0 findings; a plain copy of one installed project with these hooks: `check --static` exit 0, its script gate ran as the native `fallow` command without coverage (exit 1, 11 findings, all CRAP only from estimated coverage) and passed with the printed count; Fallow 3.53.0, which Hard Eng installs for native gates, gives the same finding fields; the gate pass store covers only security and freshness gates, so no full run reuses a static Fallow pass.
Retro: (1) Escaped bug: the 12 Dec release judged estimated CRAP scores against the limit in `--static`, so one installed project's static check failed on 11 false findings; the fixture had no function near the limit → `tests/test_report_findings.py::test_a_static_fallow_run_leaves_only_crap_scores_from_estimated_coverage_to_the_full_check` → step: prove a mode change on a plain copy of a real project before push, not only on a fixture. (2) The first fix passed `--max-crap`, which plain `fallow` refuses; the same real run caught it before push.
E2E: N/A — a Hard Eng command with no user journey; the tests run `quick_groups` on fixture gate lists.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
