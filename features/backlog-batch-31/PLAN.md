# Backlog batch 31: one local run reports three unrelated faults before a push (#1634, #1611, #1466)

Status: Ready

## Outcome + scope

One default local `check` in a project that leaves its suites to CI reports a regression row whose test passes before the fix, names the coverage reader that CI owes with its reason and place, and reports a plan error of another plan, in one run. A `Regression:` row word that no commit of the branch changes is a plan problem in the order check of `check`, Stop and CI. A plan that is not Draft reports its unresolved Blockers and the coverage rows that wait on them in one run. Non-goals: a stored proof result, the quick-check row faults, Bun gates through a shell or `npx`, a change to which suites a project leaves to CI, any new option, mode, check, module or dependency.
Journeys: N/A — no person uses a screen here; an agent reads the lines that a check prints.

## Sources + coverage

Sources: issue #1634 (`1634.md`), read in full; issue #1611 (`1611.md`), read in full; issue #1466 (`1466.md`), read in full; issue #1616 (`1616.md`), read in full; the coordinator's builder brief of 21 Dec 2026 for this batch (`builder-brief.md`), read in full.
Reviewer: One second reader read only the five sources and this plan. It found: missing rows (#1634 Wanted 1 and 2, the forms of code item 5, the end block and its last line, "A real red proof stays required", part 4's "First find out why", its "already ran" limit and its stop limit, the handover note, S2's prior work, flow 6's repair rule, the skill note of flow 3, the rule sentence of #1466); wrong statuses (#1466 paths 1, 3 and 4 and the fresh-coverage row put off with quotes that do not fit, Wanted 4 to 8 under one quote, #1616 "all asks", "refused, not read" and the byte count and next-step rows with no proof, #1466 path 2 only partly done); lines that no source states (the word rule's limit to tests that the branch adds, the Draft-only Blockers rule, "a hook may not read the other plans", the Fallow-run lines). Each is repaired below: new rows, split rows, new quotes, acceptance words that prove them, and Decision lines that cite the source words.
Deliverables: None

- Brief, acceptance case, "One scratch project that leaves its test suites to CI. One change in it holds three planted faults that have no link to each other": In scope — one default check reports three unrelated faults
- Brief, acceptance case, "The default local command (`check` with no narrowing option) must report all three in one run, before a push. Coverage data from an earlier run must be refused, not read.": In scope — one default check reports three unrelated faults
- #1634, last note, "The default local command, in a project that leaves its suites to CI, must report all three before a push. Old coverage data must be refused, not read.": In scope — one default check reports three unrelated faults
- #1634, last note, open gap "The combined fixture does not exist yet.": In scope — one default check reports three unrelated faults
- Brief, part 1, "Reuse the fixtures of `tests/test_independent_failures.py`, `tests/test_regression_owed.py` and `tests/test_proof_owner.py`; add no second fixture builder. Record which of the three reports appear on the unchanged code and which do not, with the log.": In scope — one default check reports three unrelated faults
- Brief, part 1, "Send it to the coordinator in your first handover note before you plan parts 2 to 4."; where, "Keep it current after each part.": In scope — the builder works only as the brief allows and reports
- #1634, Wanted 1, "Every candidate ends in one of three states that the run prints: proved, failed, or owed with its reason and the place that will run it. No candidate drops with no line.": In scope — the count line of the regression proofs
- #1634, Wanted 2 and code item 3, "A deferred plan fault does not stop the skipped-test report or the proofs of other rows.": In scope — one default check reports three unrelated faults
- #1634, comments, "the end of a failed check lists every failure of the run, and the final line counts the failures that are not gates.": In scope — the end block of the run and its last line
- #1634, "A real red proof stays required.": In scope — one default check reports three unrelated faults
- #1634, code item 5, the forms "a failed lockfile gate, a failed owning tests gate, a failed install, a test outside the runner's paths, a missing fix parent, a missing or stale head report": In scope — each issue form has a test row or an open row
- #1634, Wanted 8, "One run reports every failure that does not depend on another.": In scope — one default check reports three unrelated faults
- Brief, part 2 and #1611, "Each word in backticks of a `Regression:` row that is taken as a fixed file must be a path that a commit of the branch changes. A word that is no such path is a plan problem that names the row and the word.": In scope — a word of a Regression row that no commit of the branch changes is a plan problem
- Brief, part 2, "One bad row does not hide the verdicts of the other rows of its plan.": In scope — a word of a Regression row that no commit of the branch changes is a plan problem
- Brief, part 2, "Check first what slice S2 already did here; change only what is still open.": In scope — the old stops still stop
- #1634, code item 4 and Wanted 3, "One bad row does not hide the other rows of its plan.": In scope — the old stops still stop
- #1611, suggestion, "No new process is needed: the branch commits and their files are already read for the order check.": In scope — no hook gets slower
- #1611, reproduction, "`plan_order.order_problem` returns `None`" with the push variable set (the pre-push order path, `.hooks/plan_order.py`): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "No file passes 1,000 lines. Check `wc -l` of each file before you add to it; say in the plan where text or code moves if a file is near the limit."
- Brief, part 3 and #1466, "One run of the plan check prints the problems of every rule group that does not depend on another. State in the plan which groups depend on which, with the code line, and keep those dependencies.": In scope — a plan that is not Draft reports its Blockers and the rows that wait on them in one run
- Brief, part 3, "Take the reproduction of the issue as the red test: text under Blockers and bad coverage rows give both reports in one run.": In scope — a plan that is not Draft reports its Blockers and the rows that wait on them in one run
- #1466, comment, "Rule for the fix: collect every problem that can be judged on the sections that exist, and print all of them in one run.": In scope — a plan that is not Draft reports its Blockers and the rows that wait on them in one run
- #1466, comment path 1, "`check --plan-stage Draft` accepts a Draft plan with exit 0 and prints none of its problems.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "list the forms and give each a test row or a row that says it is open."
- #1466, comment path 2, "When two plans fail, `validate_plans` stops at the first and hides the problems of the second.", in `check`: In scope — each issue form has a test row or an open row
- #1466, comment path 2, in a hook process (Stop, pre-push), where `each_stage` stops at the first faulty plan: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "list the forms and give each a test row or a row that says it is open."
- #1466, comment path 3, "A draft with a missing required section (or a missing Handoff) reports only that section; the coverage problems are not shown.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "list the forms and give each a test row or a row that says it is open."
- #1466, comment path 4, "With the list form of Blockers (a sentence and then numbered items), the Stop notice prints only the first sentence and loses the decisions.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "list the forms and give each a test row or a row that says it is open."
- #1466, comment, "Paths 1 and 2 turn a pass into a fail for some plans, so count the affected plans in real projects first.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "list the forms and give each a test row or a row that says it is open."
- #1466, comment, "The Stop cost must not grow": In scope — no hook gets slower
- Brief, part 4, "First find out why: the duplicate gate is left to CI, or an old coverage file is read, or no coverage file is made.": In scope — one default check reports three unrelated faults
- Brief, part 4, "or print one line that names the gate as owed with its reason and the place that runs it. A line that says "owed" for a fault that the machine could judge now is not enough when the tests of that group already ran in this run.": In scope — one default check reports three unrelated faults
- Brief, part 4, "If the fix needs a new process start in a hook, a new option, or more than about 150 changed lines of hook code, stop and report with your measured cost; do not build it.": In scope — one default check reports three unrelated faults
- #1634, last note, open gap "The default local command does not yet produce fresh coverage by itself.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "Fresh coverage for the local default run, only if part 1 shows that fault 2 is not reported."
- #1634, last note, open gap "A quick, static, single-gate or push-hook run does not yet name each outstanding proof and where it runs.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This batch builds the case first and then closes only what the case shows."
- #1634, Wanted 4, "A proof whose inputs changed runs before the push, also when tests are left to CI; or the push names it as missing.", and Wanted 7, "A duplicate-code finding does not wait for CI when the tool can find it with no coverage file.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This batch builds the case first and then closes only what the case shows."
- #1634, Wanted 5 and 6 (a stored proof result, row faults at the first run): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "Not in this batch: a stored proof result (#1634 item 5), the quick-check row faults (item 6)"
- #1634, "The rebuild branch has no regression proof yet; its plan needs a row for it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This batch builds the case first and then closes only what the case shows."
- #1616, "A tests gate that starts Bun only through a shell or `npx`.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "Not in this batch: ... Bun gates through a shell or `npx` (#1616)"
- #1616, open item "An old coverage file": In scope — one default check reports three unrelated faults
- #1616, open items "one explicit coverage input for each run" and "An arrow function or a decorated method with no test still gets one hit line on the pinned Bun.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This batch builds the case first and then closes only what the case shows."
- Brief, limits, "No hook gets slower. The plan check and the order check run in hooks: count their process starts and file reads before and after, on a branch with nothing to judge and on a branch with one plan.": In scope — no hook gets slower
- Brief, limits, "Every result for an input with no fault stays exactly as on the base. Prove it with one generated table per changed rule": In scope — each input with no fault keeps its base result
- Brief, limits, "No file passes 1,000 lines.": In scope — the diff stays at the owner
- Brief, limits, "Give the byte count of each new or changed printed text. A report line appears only when its fault exists.": In scope — the report gives each item of the brief's report list
- Brief, limits, "Each new report line has a test of its words, and names the file or row, the reason and one next step.": In scope — a word of a Regression row that no commit of the branch changes is a plan problem
- Brief, limits, "A part with no red test gets no code change; record the proof.": In scope — one default check reports three unrelated faults
- Brief, ends, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines; if you add one, the plan has a row that says why. No new check, no new option, no new dependency.": In scope — the diff stays at the owner
- Brief, ends, "No check becomes weaker. Name the tests that prove the old stops still stop. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — the old stops still stop
- Brief, ends, "Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard).": In scope — no hook gets slower
- Brief, ends, "The coordinator times them.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."
- Brief, ends, "Every line that a fix prints has a test of its words.": In scope — a word of a Regression row that no commit of the branch changes is a plan problem
- Brief, ends, "Where an issue names more than one form ... list the forms and give each a test row or a row that says it is open.": In scope — each issue form has a test row or an open row
- Brief, ends, "No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.": In scope — the diff stays at the owner
- Brief, ends, "No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Use plain made-up names.": In scope — the diff, this plan and the commit messages hold no project, client or person name and no local path
- Brief, ends, "Remove dead old code only in the functions you touch, and only with proof that nothing calls it.": In scope — the diff stays at the owner
- Brief, flow 1, "One coverage row for each thing that a source asks for ... The plan holds the line `Delivery target: Merge`.": In scope — the `Reviewer:` line says what the second reader found
- Brief, flow 2, "Second reader, before the first code commit.": In scope — the `Reviewer:` line says what the second reader found
- Brief, flow 3, "Run the plan check, then commit the plan alone as the first commit."; "the escaped-bug step of `.agents/skills/he-learn/SKILL.md` applies to each. Keep it at the smallest scope: the regression test is the prevention."; "If the skill asks for more than a test, name what it asks in your report and do not build it.": In scope — the Retro line says what the escaped-bug step did
- Brief, flow 4, "For each issue: a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. ... assert on the one value.": In scope — the commits come in the order of the brief
- Brief, flow 5, "After each fix run only its focused tests ... Guard an empty list: never run `pytest` with no file argument.": In scope — the commits come in the order of the brief
- Brief, flow 6, "When every issue is done, once: static, then quick ... Repair every finding in its own commit, also one that is not from your change. Then check the commit order. Then run the rest shard one time ... Also run each changed test file one time with `CI=true`": In scope — static, quick and the rest shard pass, and the commit order is clean
- Brief, flow 7, "Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`.": In scope — the builder works only as the brief allows and reports
- Brief, "Commit count: at most 30 commits on the branch. ... check the size of each file you change, and move a test to a file with room before you squeeze one.": In scope — the diff stays at the owner
- Brief, report, "The branch head and the commit count."; "the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path"; "which stated faults are now gone and which stay open"; "What the second reader found"; "The static and quick results"; "Anything you dropped": In scope — the report gives each item of the brief's report list
- Brief, commands, "Stop only your own processes, by PID."; "Ask the person nothing. Call no secret tool."; "Git: commit with the repo's set identity. No co-author line.": In scope — the builder works only as the brief allows and reports

## Repository context

Owners: `.hooks/plan_order_full.py` (`row_order_problems`, the order check of `check`, Stop and CI; 394 lines); `.hooks/plan_order.py` (`_late_rows`, the order check under `HARD_ENG_PUSH_REF`; 995 lines, so this batch leaves it as it is); `.hooks/plan_coverage.py` (`form_errors`, HE-SOURCE-COVERAGE); `.hooks/plans.py` (`readiness_errors`, `_draft_errors`; 986 lines, so its change keeps the line count); `tests/test_independent_failures.py` (501 lines, room for the new tests).
Same cause: a rule gives no verdict for an input that it cannot place: a backtick word of a `Regression:` row that no branch commit changes (`_late_ordered` returns no problem and no candidate), and a `Proposal` or `Open` row that Blockers ask, in a plan that is not Draft (`form_errors`). Pin rows read their files the same way; no source asks for them, so they stay as they are.
Single source: the word rule lives once, in `unchanged_words` of `plan_order_full.py`; the Blockers question rule stays in `form_errors`.
Dependencies between plan rule groups, kept: a Status line that does not parse stops every other group (`.hooks/plans.py:531`), as the status picks the groups; a Draft plan's `Proposal` and `Open` rows are valid while Blockers ask them (`.hooks/plan_coverage.py:402`). Not a dependency, and open: a hook process stops at the first plan with a fault (`.hooks/plan_parent.py:159`, "Hooks stop at the first fault.").

## Decisions + authorization

Blockers: None
Handoff: Approval
Decision: part 1 on the unchanged code reports fault 1 (`FAIL ... passes on the code before the fix`) and fault 3 (`plan fault: features/other/PLAN.md: plan needs one filled '## Risks + recovery' section`) in one run. Why fault 2 is not judged: `gate_schedule.left_to_ci` leaves every coverage reader to CI with the tests gate that writes its coverage, so no coverage file is made and no old one is read. The run names it as owed: `Hard Eng: the full check is left to CI. These gates did not run here: tests, dead-code-duplicates. CI runs them on the PR. Use --full to run them here.` That line names the gate, the reason and the place, and the tests of that package did not run in this run, so part 4 has no red test and no code change, under the brief's "or print one line that names the gate as owed with its reason and the place that runs it". Limits: the line names gates with no package path. The planted finding is the coverage reader's risk score, as a clone needs no coverage file; a clone is #1634 Wanted 7.
Decision: S2 already keeps the good rows of a plan beside a malformed row (`tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`); this batch adds only the word rule.
Decision: the word rule judges a row only when the branch adds its test, and not when that test came before the installed Hard Eng release. A plan that a later branch edits after its fix merged is an input with no fault, and the brief says "Every result for an input with no fault stays exactly as on the base".
Decision: in a plan that is not Draft, Blockers no longer ask a `Proposal` or `Open` row. This is the #1466 reproduction: "the plan check did not reach the coverage rows while the Blockers section held text. When the blockers were cleared, it rejected about 30 coverage rows at once." A Draft keeps the dependency, as the brief says "keep those dependencies". `_draft_errors` passes `Draft` to `readiness_errors`; apart from `form_errors`, `readiness_errors` reads the status only in `run_line`, which tests for `Complete`.
Authority: Autonomous — the coordinator's builder brief of 21 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [ ] Logic: one default check reports three unrelated faults: in a project that leaves its suites to CI, a default `check --base` prints the failed regression proof (a real red proof fails the check), the plan fault of the other plan and the owed line that names the coverage reader with its reason and place; no tests gate of that package runs, no Fallow run starts and the old map is not read; a `--full` run of the same project fails the coverage reader on fresh coverage beside the old map that says every function was called, so the old map is refused, not read → `tests/test_independent_failures.py::test_one_default_check_reports_three_unrelated_faults`
- [ ] Logic: the count line of the regression proofs and the end block of the run and its last line: `regression proofs: 0 proved, 1 failed, 0 owed.`, then every failure of the run and the count of failures that are not gates → `tests/test_independent_failures.py::test_one_default_check_reports_three_unrelated_faults`
- [ ] Regression: a word of a Regression row that no commit of the branch changes is a plan problem that names the row, the word, the reason and the next step "name each fixed file by its path", in the order check of the check command, Stop and CI, and the good words of the row keep their verdict; `.hooks/plan_order_full.py` → `tests/test_independent_failures.py::test_a_regression_word_that_no_commit_changes_is_a_plan_problem`
- [ ] Regression: a plan that is not Draft reports its Blockers and the rows that wait on them in one run, in the check command and in Stop; `.hooks/plan_coverage.py` → `tests/test_independent_failures.py::test_a_ready_plan_reports_blockers_and_the_rows_that_wait_on_them`
- [ ] Logic: each input with no fault keeps its base result: one generated table per changed rule, rows are the families of inputs, each expected value from a run on the base; the rows that differ on purpose are named in `NEW_WORDS` and `NEW_QUESTIONS` → `tests/test_independent_failures.py::test_the_word_rule_keeps_every_base_result_without_a_fault`, `tests/test_independent_failures.py::test_the_question_rule_keeps_every_base_result_without_a_fault`
- [ ] Logic: the old stops still stop: a malformed row keeps the good row, two plan faults keep one entry each, a late regression test still fails → `tests/test_failure_recap.py::test_a_malformed_row_keeps_the_good_row`, `tests/test_independent_failures.py::test_each_fault_has_one_entry`, `tests/test_independent_failures.py::test_two_rows_for_one_late_test_count_once`
- [ ] Logic: each issue form has a test row or an open row: #1466 path 2 in `check` → `tests/test_independent_failures.py::test_each_fault_has_one_entry`; #1634 code item 5 → `tests/test_regression_owed.py::test_a_failed_lockfile_gate_owes_every_proof`, `tests/test_regression_owed.py::test_a_failed_tests_gate_owes_the_proof`, `tests/test_regression_owed.py::test_a_failed_install_owes_the_proof`, `tests/test_proof_owner.py::test_no_ci_owner`, `tests/test_regression_owed.py::test_a_fix_with_no_parent_owes_the_proof`, `tests/test_regression_owed.py::test_no_passing_head_result_owes_the_proof`; the other forms are open rows above
- [ ] Logic: no hook gets slower: the added work runs only for a row with a word that no commit changes, or for a plan that is not Draft; no new process start, file read or import → N/A — the diff and the report; the coordinator times the hooks
- [ ] Logic: the diff stays at the owner: only the files named in Repository context, this plan and the test file change; no new module, check, option, dependency or code comment; each file under 1,000 lines; at most 30 commits → N/A — the diff, `wc -l`
- [ ] Logic: the diff, this plan and the commit messages hold no project, client or person name and no local path → N/A — read before each commit
- [ ] Logic: the `Reviewer:` line says what the second reader found → N/A — plan text
- [ ] Logic: the Retro line says what the escaped-bug step did → N/A — plan text
- [ ] Logic: the commits come in the order of the brief: the plan, the acceptance case, for each issue a red test commit with its failing output kept in the log and a fix commit; focused tests after each fix → N/A — git history and logs
- [ ] Logic: static, quick and the rest shard pass, and the commit order is clean; each finding repaired in its own commit; each changed test file passes with `CI=true` → N/A — gate runs
- [ ] Logic: the report gives each item of the brief's report list, with the byte count of each new printed text → N/A — the final report
- [ ] Logic: the builder works only as the brief allows and reports → N/A — process

## Baseline + execution

Result: Passed
Evidence: On the branch point `4975f45be`, `tests/test_independent_failures.py`, `tests/test_failure_recap.py`, `tests/test_plan_coverage.py`, `tests/test_plan_order.py`, `tests/test_regression_owed.py`, `tests/test_proof_owner.py` and `tests/test_single_gate_coverage.py` gave 1267 passed, exit 0.
Execution: One builder and one second reader. The plan, the acceptance case, then for #1611 and #1466 a red test commit and a fix commit each, then static, quick, the commit order and the rest shard once. The coordinator runs the hook timing, the review, push and delivery.

## Risks + recovery

- A plan whose `Regression:` row holds a backtick word that is no changed path, with its test added on the branch, now fails the order check; this plan's own first rows did (a command name and a quoted next step in backticks). Recovery: name the fixed file by its path and write other words without backticks.
- A Ready or Complete plan with Blockers text now also lists the rows that wait on it. Recovery: follow the row line: set the plan to Draft while the questions wait.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — focused tests, static, quick and the rest shard after the fixes.
E2E: N/A — no user journey; an agent reads printed lines.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — written at task end.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
