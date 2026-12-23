# Read each file once in the whole-project scan

Status: Complete

## Outcome + scope

The whole-project text scan of a large web project takes at most a fifth of its time before, with the same findings. Non-goals: processes or threads, a store that outlives one scan, a new command, a setting, and any change of what a rule finds. The work on the text rules of changed lines is on another branch and is not repeated here.
Journeys: N/A — Hard Eng has no app screens; the change is the inside of one check.

## Sources + coverage

Sources: N/A — the request of this session is the only source; `AGENTS.md` and `AGENTS.override.md` are project rules.
Deliverables: None

## Repository context

Owners: `.hooks/source_scan.py` holds the one scanner of comments and literals and now the store of its results; `.hooks/whole_project.py` runs the rules and prints their times; each rule file keeps its own patterns.
Same cause: a rule that reads each file again was fixed before for single rules only. Searched `.hooks/` for `scanned_spans(`, `generate_tokens(`, `code_without_comments(` and `without_literals(`: each use in the whole-project scan now goes through the store.
Single source: the Python token loop was in `.hooks/source_scan.py`, `.hooks/comments.py`, `.hooks/e2e_ports.py` and `.hooks/e2e_accounts.py`; each of these now reads `python_marks` in `.hooks/source_scan.py`. The link test was a copy in three rule files; it is now `is_link` in `.hooks/project_files.py`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — "Give each file text one token scan that all rules share" (the task of this session). Scope: one pull request to `main`; no merge, no release.

- Decision: the shared store is the explicit request of the owner. It lives only while one whole-project scan runs, and it keeps at most 128 million characters. A text that does not fit is scanned at each use, so the findings do not depend on the store.
- Decision: a rule looks for a fixed word before it runs its pattern. Each word list is a necessary condition of its pattern, so a file without the words cannot hold a finding.
- Decision: a word test also passes a text with one of the four letters outside ASCII that a pattern without letter case reads as ASCII.
- Decision: the times are one line on the standard output of the full check, next to its other `elapsed` lines. The scan function itself prints nothing, because some callers read its output.
- Decision: the times belong to the rule that needs a shared result first. A later rule that uses the same result shows a smaller time.
- Decision: no processes and no threads, as the request says.

## Acceptance + steps

- [x] Regression: the slow scan came from rules that each scanned the same text again → `tests/performance/test_scan_once.py::test_each_text_is_scanned_one_time`. The fix changes `.hooks/command_words.py`, `.hooks/comments.py`, `.hooks/deno_test_guards.py`, `.hooks/dependency_graph.py`, `.hooks/e2e_accounts.py`, `.hooks/e2e_ports.py`, `.hooks/e2e_workflow_scope.py`, `.hooks/e2e_writes.py`, `.hooks/env_config_reads.py`, `.hooks/env_config_scan.py`, `.hooks/env_config_values.py`, `.hooks/formal_gates.py`, `.hooks/gate_times.py`, `.hooks/local_stack.py`, `.hooks/local_stack_layout.py`, `.hooks/positional_selectors.py`, `.hooks/project_files.py`, `.hooks/python_dead_code_ast.py`, `.hooks/python_package_layout.py`, `.hooks/real_clock.py`, `.hooks/rule_files.py`, `.hooks/rust_settings.py`, `.hooks/source_scan.py`, `.hooks/ui_atomic.py`, `.hooks/ui_audit_rules.py`, `.hooks/ui_exempt.py`, `.hooks/ui_library.py`, `.hooks/ui_loading.py`, `.hooks/ui_lost_utility.py`, `.hooks/ui_raw.py`, `.hooks/ui_rules.py`, `.hooks/ui_whole.py`, `.hooks/whole_project.py`, `.hooks/workflow_blocking.py`.
- [x] Logic: each file text goes through one token scan for all rules, for 15 files and for 90 files → `tests/performance/test_scan_once.py::test_each_text_is_scanned_one_time`
- [x] Logic: the full check prints the time of each rule, the slowest first → `tests/performance/test_scan_once.py::test_the_full_check_prints_the_time_of_each_rule`
- [x] Logic: a full store changes no finding, and the store is empty after the scan → `tests/performance/test_scan_once.py::test_a_full_store_changes_no_finding_and_keeps_nothing_after_the_scan`
- [x] Logic: the store keeps no more text than its limit → `tests/performance/test_scan_once.py::test_the_store_holds_no_more_text_than_its_limit`
- [x] Logic: a form that switches a check off is found in a whole file as before → `tests/test_full_check_keeps_added_cases.py::test_full_check_matches_location_and_pattern_of_switch_offs_retries_and_xcode_cases`
- [x] The benchmark is at least five times faster, and its findings are byte for byte the same → N/A — a time depends on the machine, so no test holds a limit; `tests/scan_project.py` repeats the measure and prints the checksum of the findings.

## Baseline + execution

Result: Passed
Evidence: Every CI check of `0ca6c4a` passed. With the code of that commit, the scan of the project that `tests/scan_project.py` writes (2,000 source files and 1,000 test files) finds 1,447 lines and takes 11.2 s on an idle machine with 4 cores.
Execution: One builder. Order: this plan, the failing tests, the timer alone, the shared scan, the record of the results. The code review was planned through `challenge`; the Review line says what ran.

## Risks + recovery

- Risk: a word list that misses a form hides a finding. The proof is the comparison of the full findings before and after on the benchmark, this repository and the projects of the test suite, and a comparison of the old and the new scanner on random text.
- Limit: memory grows with the text of the project, up to the limit of the store.
- Recovery: revert the change commit; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On an idle machine with 4 cores, five runs of the old and the new code in turns on the benchmark: median 10.33 s before and 1.88 s after, 5.5 times faster. The findings have the same bytes: 1,447 lines, sha256 `a90f66727184`. On `3b96658`, which holds only the plan and the tests, all five new cases failed; on `04987db`, which adds only the timer, the case of the times passed. After the change all five pass.
Equal findings: after the rebase on the merged quick text rules, the benchmark, this repository, the three sets of changed files and 24 runs of the quick text rules on random sets of files gave the same bytes again. The other comparisons in this list ran before the rebase. Old and new code gave the same bytes on the benchmark, on this repository (whole, and with three sets of changed files), and on 22 generated projects with 36,300 files made from the texts of the test suite. The old and the new scanner gave the same spans on random texts and on the files of this repository. The rule results of 2,079 tests are the same, 2,936 results in all; the forms file got two new forms, and the old code gives the same result for them too.
Word lists: 1,500 made-up matches of each pattern hold a word of its list, for 46 pairs of pattern and list. With one word less, the cases of `tests/test_full_check_keeps_added_cases.py` fail, for each word of the switch-off lists.
Memory: the peak on the benchmark goes from 63 MiB to 80 MiB.
Review: `challenge` could not start here, because two freshness checks that it needs first could not pass in this container. No separate review ran; the owner reads the pull request.
Not checked: the time on a real large web project, and the time on a machine other than this one. The recorded run of 2,079 tests is older than three small later edits; CI runs every test on the last commit.
E2E: N/A — no user journey; the scan runs whole in `tests/performance/test_scan_once.py`.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: CI refused the plan because it had no `Regression:` row, and a pattern that was compiled inside a function; the full local check would have found both, but `freshness` and `source-freshness` could not pass here → None — the existing checks caught them. The timer line was first printed by the scan function, and three tests that read its output failed → `tests/test_ui_single_source.py::test_no_ui_project_skips_every_ui_check`. Two functions passed the complexity limit, a copied parameter list was refused, two new function caches were refused by `hot-paths`, and three type marks were refused by HE-NO-SWITCH-OFF; each check found its case before the push → None — the existing checks caught them. The freshness checks failed on a new release and on the network of this container → None — outside cause.

Delivery target: PR
Delivery: Pending — required remote proof.
