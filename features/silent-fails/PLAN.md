# No silent fails in the static check and the bump job

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #1072 and #1073
Follow-up: Pending — the same-cause search is in Repository context; the red tests are the prevention.

## Outcome + scope

`check --static` no longer runs a gate that cannot run without the coverage the tests gate writes; one line names each such gate and says to run `check --full` for it. A failed gate that writes its stdout to a report prints the tool's own error, or the report path, and never stays silent (#1072). The dependency bump job runs every package-manager command with lifecycle scripts off, so no project hook is installed in the job and the bot commit goes through; a failed git or gh call in the publish step prints the command's output (#1073). Non-goals: #1074 (slice 3, after the speed PR); the default check and `--full` gate choice.
Journeys: N/A — no product user journey; these are agent and CI commands.

## Sources + coverage

Sources: hard-eng issue #1072, read in full; hard-eng issue #1073 and its comment, read in full; hard-eng issue #887 (the model for #1072), read in full; the task owner's brief for batch 27, read in full
Reviewer: Pending
Deliverables: None

- #1072 `--static` keeps the Dart `dead-code-duplicates` gate, which needs `coverage/lcov.info` from the tests gate, and fails with exit 2: In scope — `--static` leaves out a gate that cannot run without the tests gate's coverage and prints one line naming it
- #1072 the gate writes its stdout to a report, so the FAIL prints no reason: In scope — A failed report gate prints the tool's error message, or only the report path
- #1072 suggestion 1, `--static` leaves out gates `reads_coverage` matches: Proposal — leave out only the readers that cannot run without coverage: Fallow with no coverage file passed a real `check --static` (Verification), so it stays; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #1072 suggestion 2, print the report's error message or its last lines: Proposal — the error message of a JSON error report, else one line with the report path; never report lines, because a secrets report can hold secret values (task owner's brief); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #1072 suggestion 3, red tests for the static choice and the printed reason: In scope — `--static` leaves out a gate that cannot run without the tests gate's coverage and prints one line naming it; A failed report gate prints the tool's error message, or only the report path
- #1073 the bump runs package-manager updates with lifecycle scripts on, a `prepare` script installs the project's hooks, and a `pre-commit` hook refuses the bot commit: In scope — The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook
- #1073 `dependency_bump.run` hides the failed command's stdout and stderr: In scope — A failed command in the publish step prints its output
- #1073 suggestion 1, `--ignore-scripts` for Bun, npm and pnpm: In scope — The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook
- #1073 suggestion 3, red tests for the refusing hook and the printed git message: In scope — The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook; A failed command in the publish step prints its output
- #1073 comment, a CI checkout has no local email, so the hook exits before it prints its reason: In scope — The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook
- Task owner's brief, the repair hint and the job use the same command form: In scope — The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook
- Task owner's brief, no `--no-verify` and no hooks-path override: In scope — The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook
- Task owner's brief, near misses (default and `--full` choice, a passing report gate, nothing due): In scope — Near misses keep their old result
- Task owner's brief, `check` and the bump job are not hooks; show no hook gets slower: In scope — Logic: no hook gets slower
- Task owner's brief, real-project rows (`check --static` on a sealed Dart project, a bump replay on a sealed project whose prepare script installs hooks): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); run before release, the release comparison does not run them
- Task owner's brief, #1074 rule findings hide the gates: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); slice 3, after the speed PR merges

## Repository context

Owners: `.hooks/gate_schedule.py` (`COVERAGE_READERS`, `reads_coverage`, `left_to_ci`: which gates read the tests gate's coverage); `.hooks/reports.py` (`quick_groups`, `leave_out`, `leave_to_ci`, `scanner_result`: gate choice and the failed-scan output); `.hooks/scan_findings.py` (`tool_error`, beside the other readers of report text; moved there so `reports.py` stays under 1000 lines); `.hooks/freshness.py` (`UPGRADES`: the Bun, pub and Deno repair commands that the hint prints and the bump runs; `bun_waiting`: the Bun dry run that the bump's freshness check runs first); `.hooks/dependency_bump.py` (`run`).
Same cause: Coverage: `COVERAGE_READERS` lists the two coverage readers, Fallow and dart-decimate. dart-decimate reads `coverage/lcov.info` in every form (#887). Fallow estimates coverage when no file is named; it needs the file only when its command names `--coverage`. A Fallow config with `health.coverage` and no file fails with exit 2 and prints its error to the log, so it is not silent. Silent report: a gate writes stdout to its report only when its type is a scanner and `report.stdout` is true (`gate_runner.run_limited_gate`): performance-dart, dart-decimate, import-linter and deno-audit in the templates. A failed scan prints the reader's finding lines; the new line prints only when the reader printed none. Lifecycle scripts: the bump runs the repair commands of the freshness message. Bun 1.4.3 runs the project's `prepare` script in `bun update` and also in `bun update --dry-run` (the freshness wait check); `--ignore-scripts` turns it off in both; `bun outdated` runs no script. Deno 2.9.8 `deno update` skips the project's own `prepare` and `postinstall` scripts by default ("Ignored build scripts"), so it needs no flag. Dart and Flutter pub, uv, Poetry and git have no lifecycle scripts. npm and pnpm have no freshness gate, so the bump never runs them.
Single source: one table, `COVERAGE_READERS`, answers both "reads coverage" and "cannot run without it".

## Decisions + authorization

Blockers: the second reader has not run; the task owner starts it (Reviewer: Pending)
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] `--static` leaves out a gate that cannot run without the tests gate's coverage and prints one line naming it → `tests/test_quick_check.py::test_a_static_check_leaves_out_the_gates_that_need_the_tests_coverage`: a Dart decimate gate and a Fallow gate with `--coverage` are left out with one line naming both and `check --full`; a plain Fallow gate still runs. Before the fix the Dart gate was kept; after it, both are left out with the line.
- [x] A failed report gate prints the tool's error message, or only the report path → `tests/test_report_findings.py::test_a_failed_report_gate_prints_the_tools_error_and_never_other_report_text`: a decimate error report prints its message on one line (before the fix: nothing); a Gitleaks report holding a token, and error reports with a non-text message, a false flag, a list or plain text, print only the report path and no token. `tests/test_report_findings.py::test_a_report_gate_that_printed_findings_or_passed_prints_nothing_new`: a report with findings prints only the finding lines; a passing report prints nothing.
- [x] The bump's package-manager commands run with lifecycle scripts off, and the bump commits in a project whose install would add a refusing hook → `tests/test_dependency_bump.py::test_a_bump_whose_install_scripts_would_add_a_refusing_hook_still_commits`: a stub Bun that installs a refusing `pre-commit` hook in any `update` call without `--ignore-scripts`, the dry run too, as real Bun does; before the fix the bot commit exited 1, after it the bump commits and pushes. Real Bun 1.4.3 by hand on a fixture whose `prepare` script writes a refusing hook, with a clean home folder (this Mac sets `ignoreScripts` in its own Bun config): the develop form ran `$ node install-hook.js` and the bot commit exited 1 with the hook's message; `--ignore-scripts` installed no hook and the commit exited 0; the dry run without the flag also installed the hook, with it none.
- [x] A failed command in the publish step prints its output → `tests/test_dependency_bump.py::test_a_failed_command_in_the_publish_step_prints_its_output`: a refusing hook makes `git commit` fail; before the fix stderr was empty, after it holds the hook's message.
- [x] Near misses keep their old result → `tests/test_quick_check.py::test_quick_check_runs_only_the_fast_roles_and_plain_check_runs_all`, `tests/test_gate_runner_ci_owned.py::test_full_runs_every_gate_under_a_ci_owned_base`, `tests/test_dependency_bump.py::test_nothing_due_bumps_nothing` and `tests/test_dependency_bump.py::test_publish_opens_one_pr_only_when_a_bump_changed_files` (nothing due opens nothing), unchanged and passing; the new static test also checks that a quick check and a static check with no such gate print nothing new.
- [x] Logic: no hook gets slower → N/A — timed, not a test: the Stop hook's quick check imports `reports` and `gate_schedule`. Importing `reports`, `freshness`, `dependency_bump` and `scan_findings`, compiled, 150 runs each side in turns: develop median 56.8 ms, this branch 56.4 ms.

## Baseline + execution

Result: Passed
Evidence: Base develop `56d49ad07`. The failing tests came first in their own commits and failed on it for the reasons above.
Execution: one builder; failing tests first in their own commit, then one fix commit per fault.

## Risks + recovery

A Fallow config with `health.coverage` and no coverage file still fails `--static` with exit 2; its error shows in the log. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Tests: the 74 test files that name a changed module (`ci_jobs`, `dependency_bump`, `freshness`, `gate_schedule`, `reports`, `scan_findings`), 3,226 passed. `ruff format` and `ruff check` passed on the 10 changed Python files; Semgrep `performance.yaml` and `python.yaml` on the 6 changed hook files passed. Fallow 3.53.0 with no coverage file, before any change: a scratch clone of develop `56d49ad07` with a JavaScript package from the template gates, packages installed, a commit, and a tested function of cyclomatic complexity 8; `check --static --only-language javascript` ran `dead-code-duplicates` and passed (exit 0). In a bare folder with no packages and no commit, the same function got a CRAP 72 finding, because Fallow did not see the test file. A Fallow config naming a missing coverage file exits 2 with the error on stdout.
E2E: N/A — agent and CI commands with no user journey.
Real service: N/A — no deployed service.
AI calls: N/A — the change adds no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
