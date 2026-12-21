# Run regression proofs when CI owns tests (#1634)

Status: Ready

## Outcome + scope

Run each available regression test before a push in the default check. Keep full suites in CI.
Journeys: N/A — command-line check with no app or cross-channel journey.

## Sources + coverage

Sources: Issue #1634 including its comment, batch 24 builder brief, all three reviews and repair briefs, read in full.
Reviewer: The second reader found the rebuild row belonged to another branch, the batch 16 rows needed preservation proof, and coverage lacked cost by language, both refusals, local comparison, S2 boundaries, hook and edit limits, verification and handover details. Repaired those rows. No invented rule found. Confirmed the authority in AGENTS.md.
Deliverables: None

- Final repair: In scope — The working directory of the built command is kept
- Final repair: In scope — when a machine-readable result exists but the code cannot find the selected test in it, the proof is owed with its own line (the gate, the stage, and the words "its result does not name this test")
- Final repair: In scope — A report gives ownership only by an exact path
- Final repair: In scope — the `--rootdir` layout gives owed
- Final repair: In scope — a Dart run that hits the time limit after a failed event gives owed

- Second repair 1: In scope — two Bun gates in one package with one unambiguous exact file match in a report from this check
- Second repair 1: In scope — two Bun gates in one package, no report: owed, the line names both
- Second repair 1: In scope — a Python file with only Deno and Bun gates in the project: no owner, failure, today's line
- Second repair 1: In scope — the reviewer's mixed project: a root Deno gate, a Python package `api` with one pytest gate, a new file `api/tests/integration/test_tax.py`: the pytest gate owns it
- Second repair 1: In scope — The file's suffix gives its language through one closed map.
- Second repair 1: In scope — Among tests gates of that language, the gate of the nearest package that holds the file is a candidate.
- Second repair 1: In scope — One candidate: it owns the file.
- Second repair 1: In scope — Several candidates in the same package need unambiguous evidence of the exact path from this check.
- Second repair 1: In scope — With no such report, Hard Eng does not choose. The proof is owed with a reason that names the candidate gates.
- Second repair 1: In scope — one Bun gate whose command holds `"$SUITE"`: it owns the file (one candidate)
- Second repair 1: In scope — a Deno test file under a Deno gate: owed for "no replay runner", as now.
- Second repair 2: In scope — a finished run that names the selected test as failed at the head keeps today's FAIL line
- Second repair 2: In scope — a Bun script with the pinned Bun absent: owed
- Second repair 2: In scope — `sh -c 'PYTHONPATH="$PWD/src" python -m pytest'` with pytest absent: owed
- Second repair 2: In scope — `uv run python -m pytest` where the environment has no pytest: owed
- Second repair 2: In scope — `sh -c 'mkdir -p coverage && pytest tests'` with pytest absent: owed
- Second repair 2: In scope — A finished run must name the selected test to establish its outcome.
- Second repair 2: In scope — No machine-readable result exists at all: the runner did not give a result on this machine. Owed, with one line that gives the gate, the exit code and the last line of output, so a person sees why.
- Second repair 2: In scope — A result that does not name the selected test is owed, not a failure.
- Second repair 2: In scope — a run that passes at the head and has no result on the pre-fix tree: owed, not "proved".
- Second repair 2: In scope — a syntax error with a result entry for the selected test stays a failure

- Repair 1: In scope — The head run of the new path must use the same resolved selector, parameter ID included.
- Repair 2: In scope — A test keeps the preload and the settings of its own gate on both trees.
- Repair 2: In scope — a parent gate of another language is never chosen for it.
- Repair 3: In scope — the same tools and the same network rights as the configured gate.
- Repair 3: In scope — Only the run on the tree before the fix is detached and offline, as today.
- Repair 4: In scope — the language has no replay runner
- Repair 4: In scope — the runner program is absent as the outer program
- Repair 4: In scope — a shell launcher ends with "command not found" for the runner (exit 127)
- Repair 4: In scope — the interpreter is present and the runner module is absent (`python -m pytest`)
- Repair 4: In scope — an Xcode test off macOS
- Repair 4: In scope — A result that does not name the selected test is owed, not a failure.
- Repair 5: In scope — Remove the missing-config fallback and change the old deferral test to a configured project with an absent runner.

- Issue 1634 item 1: In scope — Every candidate ends in one of three states that the run prints: proved, failed, or owed with its reason and the place that will run it. No candidate drops with no line.
- Issue 1634 item 4, default check: In scope — A proof whose inputs changed runs before the push, also when tests are left to CI
- Issue 1634 comment 1: In scope — the end of a failed check lists every failure of the run, and the final line counts the failures that are not gates.
- Issue #1634, "The rebuild branch has no regression proof yet; its plan needs a row for it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S1 of the prevention design)".
- Issue #1634, "Swift measurement": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "seconds and process starts per proof for Bun and for pytest, head run and pre-fix run.".
- Brief end 1: In scope — Under CI ownership the default `check` attempts each available proof at the head and replays it before the fix after a confirmed pass.
- Brief tests, weak test: In scope — A CI-owned Bun project with one `Regression:` row whose test passes before its fix: today the owed line and exit 0; after, the FAIL line and exit 1.
- Brief tests, load failure: In scope — A load error that names only the file leaves the selected test owed.
- Brief end 2: In scope — A finished result naming the test as failed at the head prints ``FAIL `<path>::<test>` fails at the head, so it cannot prove the fix; make it pass at the head first.`` and fails the check.
- Brief tests, count: In scope — A good row: proved, counted in batch 16's count line, exit 0.
- Brief end 3: In scope — A candidate that cannot run here (no runner for the language on this machine, an Xcode test off macOS) stays owed with batch 16's line.
- Brief end 3, reasons: In scope — List each owed reason of batch 16 and say for each whether this slice still gives it under CI ownership and why.
- Brief end 4: In scope — Bun proofs use the pinned Bun of the tool store (`bun_reach.pinned_bun`), not the `bun` on PATH.
- Brief end 5: In scope — With local test ownership nothing changes: same output, same process starts.
- Issue 1634 limits: In scope — No new option turns any of this off. A real red proof stays required. No hook gets slower.
- Brief closed rules, owner: In scope — The owner of "which proofs this check runs" is one new module, `.hooks/proof_owner.py` (the design's name).
- Brief closed rules, move: In scope — `check_regressions` and `_full_order_candidates` move there whole in their own commit before any behaviour change.
- Brief commands, imports: In scope — A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings.
- Brief closed rules, hook: In scope — No hook reaches this code (a quick, static, single-gate or push check does not run proofs).
- Brief closed rules, settings: In scope — No new option, setting or dependency.
- Brief closed rules, timing: In scope — Cost stated in the plan and the report, measured on a scratch project: seconds and process starts per proof for Bun and for pytest, head run and pre-fix run.
- Brief shared limits: In scope — No check becomes weaker. Name the tests that prove the old stops still stop. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- Brief output: In scope — Every line that a fix prints has a test of its words.
- Brief privacy: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- Brief verification: In scope — Never run the whole test suite. Never run `check --full` on the Hard Eng checkout.
- Brief handoff: In scope — Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`.
- Issue #1634, "A deferred plan fault does not stop the skipped-test report or the proofs of other rows.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "Slice S2 (another builder, branch `fix/independent-failures-1634`) changes `.hooks/process_group.py` near the call of `check_regressions`, `.hooks/plan_order_full.py` and the failed lockfile gate lines of `check_regressions`: do not change those lines".
- Issue #1634, "One bad row does not hide the other rows of its plan.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "Slice S2 (another builder, branch `fix/independent-failures-1634`) changes `.hooks/process_group.py` near the call of `check_regressions`, `.hooks/plan_order_full.py` and the failed lockfile gate lines of `check_regressions`: do not change those lines".
- Issue #1634, "or the push names it as missing.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "No hook reaches this code (a quick, static, single-gate or push check does not run proofs).".
- Issue #1634, "A proof result is stored by its real inputs and used again when none changed.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "No proof result is stored in this slice (that is S3).".
- Issue #1634, "Row faults that need no test run are reported at the first run after the row or its fix commit exists, at no added cost for a hook run with nothing to judge.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "No hook reaches this code (a quick, static, single-gate or push check does not run proofs).".
- Issue #1634, "A duplicate-code finding does not wait for CI when the tool can find it with no coverage file.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S1 of the prevention design)".
- Issue #1634, "One run reports every failure that does not depend on another.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md), Coordinator ruling, 20 Dec 2026, brief: "You build one slice (S1 of the prevention design)".

- Issue #1634 comment, design section 2: In scope — It needs the cost measured for Dart and Bun first.
- Brief end 1: In scope — A test that passes before its fix fails the check with today's words. A runner error entry without the selected test leaves the proof owed.
- Brief tests: In scope — Local ownership: output and process starts equal `origin/develop`.
- Brief S2: In scope — do not change those lines
- Brief closed rules: In scope — add no line to either; a move makes room.
- Brief closed rules: In scope — No proof result is stored in this slice (that is S3).
- Brief closed rules: In scope — no added import, process or file read on any hook path.
- Brief shared limits: In scope — Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same.
- Brief shared limits: In scope — No new check, no new option, no new dependency.
- Brief forms: In scope — list the forms and give each a test row or a row that says it is open.
- Brief edits: In scope — No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.
- Brief removal: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief flow 3: In scope — the regression test is the prevention.
- Brief flow 4: In scope — a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green.
- Brief flow 4: In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Brief flow 5: In scope — After each fix run only its focused tests
- Brief flow 6: In scope — Repair every finding in its own commit, also one that is not from your change.
- Repair size: In scope — At most 6 more commits (33 in all).
- Brief size: In scope — check the size of each file you change
- Brief handover: In scope — Keep it current after each part.
- Brief report: In scope — The functions moved and the line counts before and after; each owed reason and its state now; the printed lines word for word; the measured cost; the hook counts; which commands reach the new code.
- Brief final: In scope — The branch head and the commit count.
- Brief final: In scope — For each issue: the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path.
- Brief final: In scope — For each issue: which stated faults are now gone and which stay open, in words that I can post on the issue.
- Brief final: In scope — What the second reader found and what you changed for it.
- Brief final: In scope — The static and quick results with exit codes and log paths, and the commit order line.
- Brief final: In scope — Anything you dropped, with the reason. What you did not check.

## Repository context

Owners: `.hooks/process_group.py` calls the proof check after gates. `.hooks/reports.py` drops tests gates when CI owns them. `.hooks/regression_red.py` needs a passing head report.
Same cause: Batch 16 helped by naming owed proofs but never ran the omitted tests. Searched all calls of check_regressions and regression_red_problems. Only finish_check selects this path, shared by all four languages.
Single source: Searched .hooks and tests for proof owners, runner commands and verdicts. proof_owner selects proofs, regression_commands builds commands, bun_reach owns the pin, regression_reports judges and run_recap counts. No second copy.

## Decisions + authorization

Blockers: None
The final repair limits the CI proof path to five owed reasons. These are no replay runner for the language, Xcode off macOS, several gates without an unambiguous exact report match, no result, or a result that does not name the selected test. Only a named pass at the head and a named failure before the fix prove a row.
The second repair supersedes the first repair's folder and launcher rules for CI-owned suites. JavaScript and Deno share script suffixes, so use the nearest compatible package. A crash without a result is owed because CI owns the full check and runs the proof.
Pytest writes a JUnit XML report for the selected node.
Bun writes a JUnit XML report for the selected title.
Swift Package Manager writes an xUnit XML report for the selected method.
Dart and Flutter emit JSON test reporter events on standard output.
Xcode writes an xcresult bundle whose test nodes and summary identify the outcome.
Handoff: Approval
Authority: Batch 24 brief authorizes local commits for S1 only. The coordinator owns review and delivery.

## Acceptance + steps

- [ ] Logic: The working directory of the built command is kept (Final repair) → `tests/test_proof_owner.py::test_pytest_subdirectory`
- [ ] Logic: when a machine-readable result exists but the code cannot find the selected test in it, the proof is owed with its own line (the gate, the stage, and the words "its result does not name this test") (Final repair) → `tests/test_proof_owner.py::test_wrong_result`
- [ ] Logic: A report gives ownership only by an exact path (Final repair) → `tests/test_proof_owner.py::test_bun_suffix`
- [ ] Logic: the `--rootdir` layout gives owed (Final repair) → `tests/test_proof_owner.py::test_pytest_rootdir`
- [ ] Logic: a Dart run that hits the time limit after a failed event gives owed (Final repair) → `tests/test_proof_owner.py::test_dart_timeout`

- [ ] Logic: two Bun gates in one package with one unambiguous exact file match in a report from this check (Second repair 1) → `tests/test_proof_owner.py::test_bun_gate_by_report`
- [ ] Logic: two Bun gates in one package, no report: owed, the line names both (Second repair 1) → `tests/test_proof_owner.py::test_bun_gate_by_report`
- [ ] Logic: a Python file with only Deno and Bun gates in the project: no owner, failure, today's line (Second repair 1) → `tests/test_proof_owner.py::test_no_ci_owner`
- [ ] Logic: the reviewer's mixed project: a root Deno gate, a Python package `api` with one pytest gate, a new file `api/tests/integration/test_tax.py`: the pytest gate owns it (Second repair 1) → `tests/test_proof_owner.py::test_python_package`
- [ ] Logic: The file's suffix gives its language through one closed map. (Second repair 1) → `tests/test_proof_owner.py::test_no_ci_owner`
- [ ] Logic: Among tests gates of that language, the gate of the nearest package that holds the file is a candidate. (Second repair 1) → `tests/test_proof_owner.py::test_python_package`
- [ ] Logic: One candidate: it owns the file. (Second repair 1) → `tests/test_proof_owner.py::test_python_package`
- [ ] Logic: Several candidates in the same package need unambiguous evidence of the exact path from this check. (Second repair 1) → `tests/test_proof_owner.py::test_bun_gate_by_report`
- [ ] Logic: With no such report, Hard Eng does not choose. The proof is owed with a reason that names the candidate gates. (Second repair 1) → `tests/test_proof_owner.py::test_bun_gate_by_report`
- [ ] Logic: one Bun gate whose command holds `"$SUITE"`: it owns the file (one candidate) (Second repair 1) → `tests/test_proof_owner.py::test_bun_gate_by_report`
- [ ] Logic: a Deno test file under a Deno gate: owed for "no replay runner", as now. (Second repair 1) → `tests/test_proof_owner.py::test_deno_package`
- [ ] Logic: a finished run that names the selected test as failed at the head keeps today's FAIL line (Second repair 2) → `tests/test_regression_owed.py::test_ci_rejects_a_failure_at_the_head`
- [ ] Logic: a Bun script with the pinned Bun absent: owed (Second repair 2) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: `sh -c 'PYTHONPATH="$PWD/src" python -m pytest'` with pytest absent: owed (Second repair 2) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: `uv run python -m pytest` where the environment has no pytest: owed (Second repair 2) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: `sh -c 'mkdir -p coverage && pytest tests'` with pytest absent: owed (Second repair 2) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: A finished run must name the selected test to establish its outcome. (Second repair 2) → `tests/test_proof_owner.py::test_wrong_result`
- [ ] Logic: No machine-readable result exists at all: the runner did not give a result on this machine. Owed, with one line that gives the gate, the exit code and the last line of output, so a person sees why. (Second repair 2) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: A result that does not name the selected test is owed, not a failure. (Second repair 2) → `tests/test_proof_owner.py::test_wrong_result`
- [ ] Logic: a run that passes at the head and has no result on the pre-fix tree: owed, not "proved". (Second repair 2) → `tests/test_proof_owner.py::test_pre_fix_without_report`
- [ ] Logic: a syntax error with a result entry for the selected test stays a failure (Second repair 2) → `tests/test_proof_owner.py::test_selected_syntax_error`

- [ ] Logic: The head run of the new path must use the same resolved selector, parameter ID included. (Repair 1) → `tests/test_proof_owner.py::test_pytest_selector`
- [ ] Logic: A test keeps the preload and the settings of its own gate on both trees. (Repair 2) → `tests/test_proof_owner.py::test_bun_gate_by_report`
- [ ] Logic: a parent gate of another language is never chosen for it. (Repair 2) → `tests/test_proof_owner.py::test_deno_package`
- [ ] Logic: the same tools and the same network rights as the configured gate. (Repair 3) → `tests/test_proof_owner.py::test_uv_rights`
- [ ] Logic: Only the run on the tree before the fix is detached and offline, as today. (Repair 3) → `tests/test_proof_owner.py::test_uv_rights`
- [ ] Logic: the language has no replay runner (Repair 4) → `tests/test_proof_owner.py::test_deno_package`
- [ ] Logic: the runner program is absent as the outer program (Repair 4) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: a shell launcher ends with "command not found" for the runner (exit 127) (Repair 4) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: the interpreter is present and the runner module is absent (`python -m pytest`) (Repair 4) → `tests/test_proof_owner.py::test_missing_runner`
- [ ] Logic: an Xcode test off macOS (Repair 4) → `tests/test_regression_owed.py::test_ci_owes_an_unavailable_runner`
- [ ] Logic: A result that does not name the selected test is owed, not a failure. (Repair 4) → `tests/test_proof_owner.py::test_wrong_result`
- [ ] Logic: Remove the missing-config fallback and change the old deferral test to a configured project with an absent runner. (Repair 5) → `tests/test_regression_owed.py::test_a_check_that_left_tests_to_ci_owes_each_proof_to_the_ci_run`
- [ ] Logic: Keep the repair cases in `tests/test_proof_owner.py` because adding both launch stages and their controls to the 829-line owed tests would exceed 1,000 lines. → N/A — check line counts.

- [ ] Logic: Every candidate ends in one of three states that the run prints: proved, failed, or owed with its reason and the place that will run it. No candidate drops with no line. (Issue 1634 item 1) → `tests/test_regression_owed.py::test_ci_proves_a_good_row` and `tests/test_regression_owed.py::test_the_count_line_counts_proved_failed_and_owed_once` preserve batch 16.
- [ ] Regression: A proof whose inputs changed runs before the push, also when tests are left to CI (Issue 1634 item 4, default check) → `tests/test_regression_owed.py::test_ci_rejects_a_test_that_passes_before_the_fix` Fixed files `.hooks/proof_owner.py`, `.hooks/regression_red.py`, `.hooks/regression_commands.py` and `.hooks/regression_js_dart.py`.
- [ ] Logic: the end of a failed check lists every failure of the run, and the final line counts the failures that are not gates. (Issue 1634 comment 1) → `tests/test_regression_owed.py::test_ci_rejects_a_test_that_passes_before_the_fix` preserves the batch 16 recap.
- [ ] Logic: Under CI ownership the default `check` attempts each available proof at the head and replays it before the fix after a confirmed pass. (Brief end 1) → `tests/test_regression_owed.py::test_ci_proves_a_good_row`
- [ ] Logic: A CI-owned Bun project with one `Regression:` row whose test passes before its fix: today the owed line and exit 0; after, the FAIL line and exit 1. (Brief tests, weak test) → `tests/test_regression_owed.py::test_ci_rejects_a_test_that_passes_before_the_fix`
- [ ] Regression: A load error that names only the file leaves the selected test owed. (Brief tests, load failure) → `tests/test_regression_owed.py::test_ci_rejects_a_missing_import_before_the_fix` Fixed files `.hooks/proof_owner.py`, `.hooks/regression_red.py`, `.hooks/regression_commands.py` and `.hooks/regression_js_dart.py`.
- [ ] Regression: A finished result naming the test as failed at the head prints ``FAIL `<path>::<test>` fails at the head, so it cannot prove the fix; make it pass at the head first.`` and fails the check. (Brief end 2) → `tests/test_regression_owed.py::test_ci_rejects_a_failure_at_the_head` Fixed files `.hooks/proof_owner.py`, `.hooks/regression_red.py`, `.hooks/regression_commands.py` and `.hooks/regression_js_dart.py`.
- [ ] Regression: A good row: proved, counted in batch 16's count line, exit 0. (Brief tests, count) → `tests/test_regression_owed.py::test_ci_proves_a_good_row` Fixed files `.hooks/proof_owner.py`, `.hooks/regression_red.py`, `.hooks/regression_commands.py` and `.hooks/regression_js_dart.py`.
- [ ] Logic: A candidate that cannot run here (no runner for the language on this machine, an Xcode test off macOS) stays owed with batch 16's line. (Brief end 3) → `tests/test_regression_owed.py::test_ci_owes_an_unavailable_runner`
- [ ] Logic: List each owed reason of batch 16 and say for each whether this slice still gives it under CI ownership and why. (Brief end 3, reasons) → `tests/test_regression_owed.py::test_ci_rejects_an_unprovable_row`
- [ ] Logic: Bun proofs use the pinned Bun of the tool store (`bun_reach.pinned_bun`), not the `bun` on PATH. (Brief end 4) → `tests/test_regression_owed.py::test_ci_proves_a_good_row`
- [ ] Logic: With local test ownership nothing changes: same output, same process starts. (Brief end 5) → `tests/test_regression_owed.py::test_local_proof_keeps_its_output_and_starts`
- [ ] Logic: No new option turns any of this off. A real red proof stays required. No hook gets slower. (Issue 1634 limits) → `tests/test_regression_owed.py::test_ci_rejects_a_test_that_passes_before_the_fix`
- [ ] Logic: The owner of "which proofs this check runs" is one new module, `.hooks/proof_owner.py` (the design's name). (Brief closed rules, owner) → N/A — The two owners have 996 and 999 lines. Inspect the move and sizes.
- [ ] Logic: `check_regressions` and `_full_order_candidates` move there whole in their own commit before any behaviour change. (Brief closed rules, move) → N/A — Compare function text and check history.
- [ ] Logic: A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings. (Brief commands, imports) → N/A — Check import settings and run the gates.
- [ ] Logic: No hook reaches this code (a quick, static, single-gate or push check does not run proofs). (Brief closed rules, hook) → N/A — Run hook_work.py against develop and compare imports, opens, starts, regex compiles, calls and CPU.
- [ ] Logic: No new option, setting or dependency. (Brief closed rules, settings) → N/A — Inspect the diff.
- [ ] Logic: Cost stated in the plan and the report, measured on a scratch project: seconds and process starts per proof for Bun and for pytest, head run and pre-fix run. (Brief closed rules, timing) → N/A — Time the real runs and count process starts.
- [ ] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. (Brief shared limits) → N/A — Inspect the diff and report the focused results.
- [ ] Logic: Every line that a fix prints has a test of its words. (Brief output) → `tests/test_regression_owed.py::test_ci_rejects_a_failure_at_the_head`
- [ ] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. (Brief privacy) → N/A — Scan additions and commit subjects.
- [ ] Logic: Never run the whole test suite. Never run `check --full` on the Hard Eng checkout. (Brief verification) → N/A — Run focused files, static, quick and order checks.
- [ ] Logic: Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`. (Brief handoff) → N/A — Check history and report locally.

- [ ] Logic: It needs the cost measured for Dart and Bun first. (Issue #1634 comment, design section 2) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: A test that passes before its fix fails the check with today's words. A runner error entry without the selected test leaves the proof owed. (Brief end 1) → `tests/test_regression_owed.py::test_ci_rejects_a_test_that_passes_before_the_fix` and `tests/test_regression_owed.py::test_ci_rejects_a_missing_import_before_the_fix`
- [ ] Logic: Local ownership: output and process starts equal `origin/develop`. (Brief tests) → `tests/test_regression_owed.py::test_local_proof_keeps_its_output_and_starts`
- [ ] Logic: do not change those lines (Brief S2) → N/A — inspect the unchanged S2 condition, plan ordering and lockfile branch.
- [ ] Logic: add no line to either; a move makes room. (Brief closed rules) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: No proof result is stored in this slice (that is S3). (Brief closed rules) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: no added import, process or file read on any hook path. (Brief closed rules) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same. (Brief shared limits) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: No new check, no new option, no new dependency. (Brief shared limits) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: list the forms and give each a test row or a row that says it is open. (Brief forms) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. (Brief edits) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (Brief removal) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: the regression test is the prevention. (Brief flow 3) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. (Brief flow 4) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: A failing assertion must not print a mapping built from the process environment: assert on the one value. (Brief flow 4) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: After each fix run only its focused tests (Brief flow 5) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: Repair every finding in its own commit, also one that is not from your change. (Brief flow 6) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: At most 6 more commits (33 in all). (Repair size) → N/A — check history.
- [ ] Logic: check the size of each file you change (Brief size) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: Keep it current after each part. (Brief handover) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: The functions moved and the line counts before and after; each owed reason and its state now; the printed lines word for word; the measured cost; the hook counts; which commands reach the new code. (Brief report) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: The branch head and the commit count. (Brief final) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: For each issue: the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. (Brief final) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: For each issue: which stated faults are now gone and which stay open, in words that I can post on the issue. (Brief final) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: What the second reader found and what you changed for it. (Brief final) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: The static and quick results with exit codes and log paths, and the commit order line. (Brief final) → N/A — check the diff, history, logs and handover against the brief.
- [ ] Logic: Anything you dropped, with the reason. What you did not check. (Brief final) → N/A — check the diff, history, logs and handover against the brief.

## Baseline + execution

Result: Passed
Evidence: On develop at `76821cd44`, uv run pytest on the five files that name check_regressions or _full_order_candidates passed all 60 cases. Draft plan validation passed. Design section 2 measured Bun at 0.005 to 0.007 s at head and 0.053 s before the fix, Flutter at 1.04 to 1.09 s and 5.11 to 5.87 s. Swift unmeasured.
Execution: One builder. One second reader before the plan commit. Commit failing tests before the move, move the functions unchanged, then fix. Check focused files, static, quick, hook work and commit order. The coordinator runs the rest shard and review.

## Risks + recovery

A pytest gate that sets its own root (`--rootdir`) gives a report that names the module from that root and has no file attribute. The owner lookup does not follow it, so with several pytest gates in one package the proof is owed.
A run that ends at the time limit is owed, also when its output already holds a failed result for the selected test, because the result is read only from a finished run.

One extra head run and a pre-fix run per candidate can take time. Keep reports in temporary storage. Revert the fix and its tests together to return to owed lines.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: On two scratch projects with one row each, median of five runs, counting direct process starts. Pinned Bun 1.5.0 took 0.0039 s and one start at head, 0.0100 s and six starts before the fix. Pytest via uv took 0.2198 s and one start at head, 0.2312 s and six starts before the fix. Each pre-fix figure includes one Git parent lookup, four Git calls for the tree and one runner. Candidate discovery excluded. After the final repair, the 18 focused files passed 364 tests. The subdirectory gate proved its row on both trees. Both Bun suffix collisions stayed owed. A fresh uv cache with no pytest packages reached the selected method with the configured tools, then proved it offline. The second review reproduced eight ownership failures and 23 result failures. Two more cases caught unrelated Dart and Xcode failures counted as proof. File ownership and runner reports now decide these cases. All four plan proofs passed after the second repair. Local Bun and pytest matched develop in output and all six process starts each. A Dart scratch project proved a good row and rejected one that passed before the fix. The existing lockfile stop belongs to S2.
E2E: N/A — no user journey.
Real service: N/A — no outside service called.
AI calls: N/A — no model calls.
Retro: Escaped bug #1634, tests gate. Reproduce with `tests/test_regression_owed.py::test_ci_rejects_a_test_that_passes_before_the_fix` and verify a valid row. The order check counts the move as the first fix. Put the red commit before the move. Focused lint caught test imports, a split message and complexity. The final gates check the repairs. The mixed-language fixture needs explicit dependencies. Semgrep timed out in the scope test. Remove its unused column and move the eight cases out of the function. First review found differences in method selection, package and gate choice, uv rights and launcher errors. Test both trees and compare local starts again. The static check caught a test name used by the earlier plan. Keep the name on the configured fixture. The last review found a lost working directory and ambiguous report paths. Use the built directory on both trees and leave uncertain identities to CI. Keep the missing-import test name to preserve its test-first history. The build stays Ready until coordinator verification.

Delivery target: Merge
Delivery: Pending — the coordinator owns the PR, CI and merge.
