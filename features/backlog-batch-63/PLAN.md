# Backlog batch 63: one failure names every vulnerable package and the fixed releases (#1787)

Status: Complete

## Outcome + scope

One failure of the `vulnerabilities` gate names every package that cannot pass, with its notices and the fixed releases that the scanner report holds. The gate fails and passes for the same reports as before. Non-goals: a grace time or debt for a new notice, a change of what counts as fixable, an earlier run of the gate, and the path by which a package enters a project.
Journeys: N/A — no screen or message journey; the output of one gate changes.

## Sources + coverage

Sources: the coordinator's builder brief of 22 Dec 2026, read in full; the coordinator's rulings of 22 Dec 2026 on the first report, read in full; issue #1787, read in full
Reviewer: A second reader read only the two sources and this plan. It found: no run of the base for E3 and E7, no table design for E3, no measurement of the cost, no row for the summary line, no row for an added network call, the final checks and the closed files not named, the row "one package, no count" with an answer that nobody gave, an acceptance line on lookups that differed from Risks, and the case of a `GIT` range not named. Each one is repaired below. It also found that the exit 0 case of E7 and the two rows that cannot be red need the coordinator; the coordinator ruled on the first and has the second in the report. The rulings came after this reader.
Deliverables: None

- E1, every package, with the count in the first line: In scope — one failure names all three packages, and its first line gives the count
- E1 and the brief's "Keep the words that they match", for one package: In scope — one failing package of an image keeps the whole line that an existing test holds
- E2, the fixed releases that the report itself holds for that package and ecosystem, with no added network call: In scope — the output gives each fixed release that the report holds for that package and ecosystem
- E3, the gate fails and passes for exactly the same reports, with and without the `unfixed` reader: In scope — each order of the record kinds has the verdict of the rule
- E4, a package that no release fixes keeps its line, also after a fixable package, and the summary line of a passing report does not change: In scope — an unfixed package after a fixable one gets its line
- E5, a malformed record still fails, and the packages found so far are not lost: In scope — a record that cannot be read ends the scan, and the failure still names the packages before it
- E6, no new policy: In scope — each doubt about the proof still fails, and the rules for what is fixable do not change
- E7, the recorded debt entries are equal for the report with three packages, scanner exit 1: In scope — the recorded debt entries of a failed scan with three packages hold only the three report findings
- E8, plain words for a fixed release, and the reason text stays for another reason: In scope — the ending "it has a fixed event" goes away when the output names a fixed release, and each other reason stays
- Cost of the brief, the passing path does no added work: In scope — the passing path has no added import, file open, process start, pattern compile or network call
- Cost of the brief, the count of registry lookups on the failing path: In scope — a package with a fixed event costs no lookup, as on the base, and a package that no early reason refuses costs one
- Rule N of the rulings, a registry that does not answer: In scope — a registry that does not answer is asked one time in a run, and each later package is named as not asked
- Rule N, the near miss: In scope — a registry that answers is asked for each package, also when the answer is an error
- Ruling 1, the debt entry when the scanner exits 0: In scope — The exit 0 case is a stated limit in Risks and in the pull request text
- Ruling 2, one failing package has no count: In scope — one failing package of an image keeps the whole line that an existing test holds
- The issue, when the gate runs, how a package enters the project, and a new notice on the base branch: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the issue: "Questions that need a measure before a design, not in slice 1"

## Repository context

Owners: `.hooks/osv_report.py` (reads the report, decides the failure text); `.hooks/osv_unfixed.py` (decides what is proven unfixed, and knows the ranges of a notice)
Closed files: `.hooks/reports.py`, `.hooks/debt.py`, `.hooks/scan_findings.py`, `.hooks/semgrep_report.py` and `tests/test_scan_findings.py` do not change.
Same cause: batch 46 changes other finding readers, not this one. The loop in `validate_osv` is the only place that stops at the first vulnerable package. `deno-audit` and `trivy` have their own readers and are not in this issue.
Single source: the ranges of a notice for one package and ecosystem were selected inside `last_affected`. One function `ranges_of` now selects them for `last_affected` and for the list of fixed releases. Paths searched: `.hooks`, `.agents`, `docs`, `tests`.

Readers of the message, found by a search of `tests`, `.hooks`, `.agents` and `docs` for "reports vulnerable" and "vulnerable packages":

- `tests/test_osv_unfixed.py` reads `vulnerable packages: picomatch@4.0.7`, the same with the notice, and the reasons `fixed`, `malicious`, `withdrawn`, `above`, `registry` and a release name. Each has one package. All stay.
- `tests/test_scan_findings.py` compares the whole output for one package of an image. It stays equal.
- `tests/test_greenfield.py` reads `lib@1: GHSA-0001, GHSA-0002`. It stays.
- `.hooks/failed_gates.py` cuts the output of a later failed gate to 5 lines of 200 characters. It reads no word of the message.
- `.hooks/debt.py` reads the report file. It does not see the message when the scanner exits 1, because `scanner_result` prints it and does not remember it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 22 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

Decision, the line form. One failing package keeps the line of the base, then its fixed releases. Two or more start with a count line that names each package, then one line for each package. For the real report with `axios`, `lodash` and `minimist` (long lists cut here with …):

```
OSV reports vulnerable packages: 3 cannot pass this gate: axios@0.21.0, lodash@4.17.4, minimist@0.0.8
  axios@0.21.0: GHSA-3g43-6gmg-66jw, …; a fixed release exists; the report names 1.15.2, 0.31.1, …
  lodash@4.17.4: GHSA-29mw-wpgm-hmr9, …; a fixed release exists; the report names 4.17.21, 4.17.11, …
  minimist@0.0.8: GHSA-vh95-rmgr-6w4m, GHSA-xvch-5gv4-984h; a fixed release exists; the report names 0.2.1, 1.2.3, 1.2.6, 0.2.4
```

Decision, the words of each package line. The facts are: the report names a fixed release for the package (F), and the reason why the package is not proven unfixed (R).

| F   | R                                           | Text after the notices                            |
| --- | ------------------------------------------- | ------------------------------------------------- |
| yes | no reader, or "it has a fixed event"        | the fixed releases                                |
| yes | another reason                              | the reason, then the fixed releases               |
| no  | no reader                                   | nothing, as on the base                           |
| no  | any reason                                  | the reason, as on the base                        |

A notice of the package for which no fixed release was read is named after the list: `none read for <notice>`. So the list never reads as a repair of every notice. A `fixed` event in a range of type `GIT` is a commit, not a release, so the list leaves it out.

The last row keeps "it has a fixed event" in one case: the only `fixed` event is a commit in a `GIT` range. No release is known there, so "a fixed release exists" would not be a proven sentence.

Decision, the E3 table. Seven record kinds: fixable, proven unfixed, not proven (a newer release exists), malformed, malicious, no answer from the registry, and no vulnerabilities. With no reader (scanner exit 0, and the image scan) a report passes only when each record has no vulnerabilities. With the reader (scanner exit 1) it passes only when it holds an unfixed package and each other record is unfixed or has no vulnerabilities. The test runs each order of one to four kinds (1,099) on both paths against this rule. A driver outside the repository loads the base modules and the head modules and runs each order of one to seven kinds (13,699) on three paths. It compares pass or fail, and the printed text of each passing report.

Decision, E5. A record that cannot be read ends the scan, as on the base. When packages were found before it, the first line says `at least <count>`, and a last line gives the error and says that more packages can fail. With no package found before it, the text is the text of the base.
Decision, one package has no count. E1 asks for a count in the first line. An existing test in a closed file compares the whole output for one package, so that line cannot change. A line for one package is still true when it is cut. The coordinator accepted this (ruling 2).
Decision, rule N. No answer means a network error or the time limit. An HTTP error, an unknown body and unreadable JSON are answers, so the next package is still asked. The rule holds for each registry: when npm does not answer, PyPI is still asked, so the words "the registry did not answer" stay true. The verdict does not change, because the first package without an answer already fails the gate.
Decision, the count is the number of different package lines. The same package with the same notices in two lockfiles counts one time.

## Acceptance + steps

- [x] Regression: one failure names all three packages, and its first line gives the count (E1); fixed in `.hooks/osv_report.py` → `tests/test_osv_every_package.py::test_one_failure_names_every_package_and_the_first_line_gives_the_count`
- [x] Logic: the output gives each fixed release that the report holds for that package and ecosystem, and no commit, no release of another package and no error for a wrong type (E2) → `tests/test_osv_every_package.py::test_a_package_line_gives_the_fixed_releases_of_the_report` and `tests/test_osv_every_package.py::test_only_readable_releases_of_the_same_package_are_named`
- [x] Logic: each order of the record kinds has the verdict of the rule, and a failure names each package that cannot pass (E3) → `tests/test_osv_every_package.py::test_each_order_of_records_has_the_verdict_of_the_rule` and `tests/test_osv_every_package.py::test_each_order_of_records_names_every_package_that_cannot_pass`
- [x] Logic: an unfixed package after a fixable one gets its line (E4) → `tests/test_osv_every_package.py::test_an_unfixed_package_after_a_fixable_one_gets_its_line`
- [x] Logic: a record that cannot be read ends the scan, and the failure still names the packages before it (E5) → `tests/test_osv_every_package.py::test_a_record_that_cannot_be_read_keeps_the_packages_before_it`
- [x] Logic: the recorded debt entries of a failed scan with three packages hold only the three report findings (E7) → `tests/test_osv_every_package.py::test_the_debt_entries_hold_only_the_findings_of_the_report`
- [x] Logic: the ending "it has a fixed event" goes away when the output names a fixed release, and each other reason stays (E8) → `tests/test_osv_every_package.py::test_the_reason_stays_unless_a_named_release_says_more`
- [x] Logic: a package with a fixed event costs no lookup, as on the base, and a package that no early reason refuses costs one, for 3 and for 30 packages → `tests/test_osv_every_package.py::test_only_a_package_with_no_fixed_event_asks_the_registry`
- [x] Logic: each doubt about the proof still fails, and the rules for what is fixable do not change (E6) → `tests/test_osv_unfixed.py::test_any_doubt_about_the_proof_fails` (exists, no change)
- [x] Logic: one failing package of an image keeps the whole line that an existing test holds (E1, the words of the readers) → `tests/test_scan_findings.py::test_a_failed_container_scan_names_its_vulnerable_packages` (exists, no change)
- [x] Base against head: each of the 13,699 orders on three paths has the same pass or fail, and a passing report prints the same text, its summary line included (E3, E4) → N/A — a comparison of two revisions; the counts are in Verification
- [x] Logic: a registry that does not answer is asked one time in a run, and each later package is named as not asked (rule N) → `tests/test_osv_every_package.py::test_a_registry_that_does_not_answer_is_asked_one_time` and `tests/test_osv_every_package.py::test_another_registry_is_still_asked`
- [x] Logic: a registry that answers is asked for each package, also when the answer is an error (rule N, the near miss) → `tests/test_osv_every_package.py::test_a_registry_that_answers_is_asked_for_each_package`
- [x] The exit 0 case is a stated limit in Risks and in the pull request text (ruling 1) → N/A — a sentence, no behavior
- [ ] Static, quick and the rest shard pass on the final head, and the changed test file passes with `CI=true` → N/A — the commands are the proof; the result is in Verification
- [x] Cost: the passing path has no added import, file open, process start, pattern compile or network call → N/A — the coordinator runs the hook cost comparison; the compile count of a fresh process is in Verification

## Baseline + execution

Result: Passed
Evidence: On `56a211d87`, `tests/test_osv_unfixed.py`, `tests/test_osv_local_packages.py`, `tests/test_scan_findings.py`, `tests/test_reports.py` and `tests/test_greenfield.py` gave 321 passed, exit 0.
Execution: One builder. Order: the plan, the red tests, the fix, the plan record, then static, quick and the rest shard, one time each. The coordinator runs the hook cost comparison and the review.

## Risks + recovery

- Existing tests: `validate_osv` and `osv_unfixed_only` are called by `tests/test_osv_unfixed.py`, `tests/test_osv_local_packages.py` and `tests/test_reports.py`; `scanner_result` by `tests/test_report_findings.py`, `tests/test_scan_findings.py` and `tests/test_performance_reports.py`. No expected value changes.
- Shared reach: `validate_osv_package` has one caller. `last_affected` has one caller. The local rebuild branches (`rebuild/rules-3`, `rebuild/rules-4`, `rebuild/rules-slice`, `rebuild/rules-facts`) and one older speed branch also change the two hook files, so a later join of one of them can conflict here. Batch 46 does not change them.
- Cost: no new import at the top of a module and no new pattern. The failing path without the `unfixed` reader now loads `osv_unfixed` to read the fixed releases. The registry is asked one time for each package that has no fixed event and no other early reason; the base has the same cost for a report in which no package is fixable. So a run makes more than 60 lookups only for a report with more than 60 packages that have no fixed event.
- Boundary: no path outside the project folder.
- A registry that does not answer costs one time limit of up to 60 seconds in a run, and up to one for each of the three registries. A slow registry that still answers is asked for each package.
- Two test rows cannot fail on the base: the verdict of each order (E3) and the debt entries (E7) state what must not change.
- `osv-scanner` can exit 0 although the report holds vulnerabilities, when each one is in code that is never called or is marked unimportant. The base fails such a report and remembers the message, so a recorded debt entry holds the message text. That text changes for two or more packages, and for one package with a fixed release. No text that names every package can equal it. So a project with such an entry goes from a debt line to a failure, without a change of the report. The image scan cannot hold such an entry, because its report type is never recorded. Not checked: which ecosystems the scanner marks this way. The coordinator accepted this limit (ruling 1), if no installed project holds such an entry, and checks that. Recovery: repair the packages.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: `tests/test_osv_every_package.py`, `tests/test_osv_unfixed.py`, `tests/test_osv_local_packages.py`, `tests/test_reports.py` and `tests/test_scan_findings.py` gave 320 passed. `tests/test_report_findings.py`, `tests/test_performance_reports.py` and `tests/test_greenfield.py` gave 193 passed.
Red proof: the new test file on the hook files of `56a211d87` gave 21 failed and 16 passed, each failure an assertion. The verdict table and the debt row pass there, as Risks says.
Rule N: before its fix, 5 rows of the test file failed and 32 passed; after it, 37 passed.
Base against head: 13,699 orders on each of three paths, 41,097 in all. The pass or fail is equal in 41,097. Of these, 35,229 hold a package with no answer from the registry, and both sides fail each one. The five passing reports print equal text.
Real report: a saved scanner report with `axios`, `lodash` and `minimist` went through the gate with a stand-in scanner. The head names three packages. The debt entries are equal on base and head: three findings and one scanner line.
Lookups and best time of 50 runs, stand-in registry: 3 fixable packages, 0 lookups, 0.07 ms (base 0.06). 30 fixable, 0 lookups, 0.38 ms (base 0.20). 3 fixable and 3 unfixed, 3 lookups, 0.11 ms (base 0 lookups, 0.07). 30 and 30, 30 lookups, 0.73 ms (base 0 lookups, 0.37).
Pattern compiles in a fresh process, head and base equal: `osv_report` 34, `osv_unfixed` 49.
After that a reader ran 120,000 made-up reports through the old and the new code: each verdict and each passing text is equal, and no report ends in a crash. The hook cost comparison of the joined branch is in its pull request.
Not checked: the real `osv-scanner` with the changed gate.
E2E: N/A — no user journey; the gate tests run the real gate code with a stand-in scanner.
Real service: N/A — no new call to an outside service; the registry calls are those of the base, and the tests use a stand-in.
AI calls: N/A — none.
Retro: Escaped bug: the gate named one package for each run. The tests gate should have caught it, but each test had one vulnerable package → `tests/test_osv_every_package.py::test_one_failure_names_every_package_and_the_first_line_gives_the_count`. The draft made `validate_osv` too complex → the complexity gate caught it, and the loop is now its own function. The first quick check found type errors in the new function and lint errors in the new test file → a step: run the lint and types gates on the draft, because static does not hold them. Four plan rows did not name their acceptance words → a step: run the static check on the draft before the first commit.

Delivery target: Merge
Delivery: Pending — the pull request run.
