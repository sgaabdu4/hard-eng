# Fail the security gate when Semgrep falls back to its weaker rule check, and fix the rule file that caused it

Status: Complete

## Outcome + scope

The security gate no longer prints `semgrep-core rule validation failed (RuleParseError)` and passes. Hard Eng's own performance rule file passes Semgrep's own rule check, and a security gate whose log shows that line fails and says what to do. A Semgrep log without a scan summary fails too, because quiet mode hides the line. Neither failure can be recorded or forgiven as an old finding. The env-config reference says that the secret scan still judges the environment files. Non-goals: changing what any performance rule finds (the loaded rules are the same data before and after), making the rule files pass `semgrep --validate`, which does not read YAML aliases at all and is not a command that a gate runs, and changing any rule of the secret scan.

## Sources + coverage

Sources: N/A — one report from an installed project is the only source; reproduced directly with Hard Eng's own check log and with Semgrep 1.186.0 on each rule file.
Deliverables: None

## Repository context

Owners:
- `.agents/skills/he/semgrep/performance.yaml` owns the 60 performance rules. It reuses parts of rules through YAML anchors and aliases.
- `.hooks/reports.py` (`SCANNER_LOGS`, `validate_scanner_log`) owns what a scanner's log must and must not show; it already has a rule for the Deptry log and one for the Trivy log, each of which also asks for a line that proves the scan was not silent. The Semgrep rule, `validate_semgrep_log`, sits in `.hooks/scan_findings.py` beside the words it reads, because `reports.py` is close to the file length limit. `judge_scanner_log` in `.hooks/gate_runner.py` calls it after each scanner gate. `validate_semgrep` in the same file owns the Semgrep report: it already fails on a scan error and on a skipped rule.
- `.hooks/hot_paths.py` (`semgrep_options`, `rules_skipping`) adds the performance rules to the security gate, from the text of the rule file, so the gate sees the file as it is written.
- `.hooks/debt.py` (`record`, `judge`) owns what an adoption may record as an old finding. `unjudged` (new) names the failures that say the check itself was not made in full: the two performance ones that were there, and the two Semgrep ones. `held` (new) keeps the recorded lines of a gate whose scan a later adoption could not judge.
- `.hooks/scan_findings.py` holds the words that Semgrep prints (`SEMGREP_FELL_BACK`, `SEMGREP_TITLES`) and the first words of the summary failure (`SEMGREP_NO_SUMMARY`), for the log rule and for the debt rule.
- `.agents/skills/he/references/env-config.md` owns the reference text of the environment files.

Same cause: Before a scan, Semgrep checks each rule file with its own engine. When that check fails, Semgrep prints one warning line, falls back to a weaker schema check and scans. The engine reads the rule file as written and does not follow a YAML alias that stands for a text value where a pattern is expected: `pattern-not-inside: *name`. The performance rule file had 15 of these, in three Rust rules, all for five shared test-exclusion patterns. The scan itself gets the rules after the aliases are resolved, so all 60 rules ran; the report had no error and no skipped rule, which is why `validate_semgrep` passed. Searched every reused node of the file by kind: 1297 reused mappings in `patterns`, 125 reused lists in `pattern-either`, 56 `paths`, 8 `metavariable-regex`, 3 `exclude` lists and these 15 text values. Only the text values fail the engine's check. Checked the other three shipped rule files (`semgrep/python.yaml`, `security/dart.yaml`, `security/swift.yaml`) and the registry packs `p/python`, `p/javascript`, `p/typescript` and `p/default`: none prints the line.
Single source: The words that Semgrep prints are constants in `.hooks/scan_findings.py`, read by `validate_semgrep_log` there and by `scan_unjudged` in `.hooks/debt.py`. A test runs real Semgrep on a rule file with the fault and feeds its log to that function, so a change of Semgrep's wording fails a test instead of switching the rule off in silence.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session to fix Hard Eng where an installed project shows that it is wrong, and to keep every rule strict.

## Acceptance + steps

- [x] A security gate whose Semgrep log shows the weaker rule check fails, and a log without that line passes → `tests/test_semgrep_rule_check.py::test_a_semgrep_log_that_shows_the_weaker_rule_check_fails_the_gate`.
- [x] Real Semgrep passes its own rule check on each of the four rule files that Hard Eng ships → `tests/test_semgrep_rule_check.py::test_semgrep_checks_each_shipped_rule_file_with_its_own_engine`, with the list of files held by `tests/test_semgrep_rule_check.py::test_the_shipped_rule_files_are_the_four_known_ones`.
- [x] Real Semgrep still prints the line that the gate reads when a rule file reuses a text value as a pattern → `tests/test_semgrep_rule_check.py::test_real_semgrep_still_names_the_weaker_check_the_way_the_gate_reads_it`.
- [x] A Semgrep log without a scan summary fails the gate, whatever else it holds → `tests/test_semgrep_rule_check.py::test_a_semgrep_log_without_a_scan_summary_fails_the_gate`. Real Semgrep in quiet mode, on a rule file with the fault, prints neither the line nor a summary, and fails the gate → `tests/test_semgrep_rule_check.py::test_real_semgrep_in_quiet_mode_fails_the_gate`.
- [x] A first adoption refuses to record either Semgrep failure as an old finding, and a debt file that holds one does not forgive it → `tests/test_semgrep_rule_check.py::test_a_scan_that_could_not_be_judged_is_never_recorded_or_forgiven_as_an_old_finding`.
- [x] A later adoption keeps the recorded findings of a security gate whose scan it could not judge → `tests/test_semgrep_rule_check.py::test_a_later_adoption_keeps_the_recorded_findings_of_a_scan_it_could_not_judge`.
- [x] Every performance rule still finds exactly its annotated lines → `tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines`.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`169582fed`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session in one worktree: reproduced the line in Hard Eng's own check log, traced it to Semgrep's source, found the first failing rule by halving the rule file, wrote the tests, added the log rule, rewrote the 15 places, ran the Semgrep and report suites, the quick and static checks, the Complete check and `challenge`.

## Risks + recovery

- A project that keeps its own Semgrep rule file with the same fault gets a failing security gate after it updates. That is the intent: the message says to run the same scan with `--debug`, which names the reason, and the fix is the one shown here.
- If a later Semgrep release or a registry pack makes Semgrep fall back for rules that no project owns, every security gate fails until Semgrep or the pack is fixed. The gate already fails the same way on a skipped rule; a check that Semgrep could not make in full is not a pass.
- The rewrite moves each anchor from the text value to the list item that holds it. The loaded data of the file is equal before and after, compared with a YAML loader; the annotated-line tests of every rule run against the new file.
- A project whose security gate runs Semgrep in quiet mode gets a failing gate after it updates, with a message that names the two flags. No shipped template passes them.
- The summary rule reads two titles that Semgrep prints, `Scan Status` and `Scan Summary`, each on a line of its own inside a box, and one is enough. If a later Semgrep release drops both, every security gate fails until this rule follows; the rules for the Deptry log and the Trivy log carry the same risk. Hard Eng's own gate and the real-Semgrep tests fail in the same way at the same time, so it shows here at once.
- A scan that stops before it starts, for example on a config that Semgrep cannot load, also has no summary. The message says both causes, and Semgrep's own error is printed above it.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — Python hook logic, a rule file and reference text have no user interface.

## Verification

Result: Passed
Evidence: Before the fix, Hard Eng's own static check log showed `semgrep-core rule validation failed (RuleParseError)` under the security gate, followed by `PASS security`. Semgrep with `--debug` gave the reason, `Wrong field for a pattern, expected string or dictionary`, for `performance.yaml` only. Halving the rule file by rule count put the first failure at the 43rd rule, `url-parse-in-loop-rust`, the first rule that reuses a text value as a pattern. A scan with one of the affected rules found its annotated case, and the full file ran 60 rules with no error and no skipped rule, so no rule was lost before the fix. Red proof: with the log rule added and the rule file unchanged, the shipped-file test failed for `performance.yaml` alone, 1 failed and 6 passed. After the rewrite: 7 of 7 passed. Round 1 of `challenge` gave two findings, both reproduced red first: `debt.record` returned 0 and wrote the weaker check into the debt file, and quiet mode hid the line. Round 2 gave four: my first answer to quiet mode, a refusal of the flag before the run, had three gaps (the refusal itself could be recorded as an old finding, `semgrep --quiet` without the word `scan` was not seen, and `-cqa/rules.yaml` was taken for quiet mode), and a later adoption dropped every recorded finding of a gate whose scan it refused. The refusal of the flag is gone; the log rule now asks for the scan summary. With `held` switched off, the later-adoption test failed with an empty record; with it, the record is kept. After these fixes: 15 of 15 passed. Round 3 gave one finding: the summary rule looked for a title anywhere in the log, so a scanned path that holds the words, printed in a JSON line, could stand in for it. A title now counts only on a line of its own; two more cases cover it, 17 of 17 passed. The same round's quick check found a type error of mine in `held`, fixed before this commit. `pytest` on the 30 test files that name the security gate or Semgrep then passed 2451 of 2451. Semgrep prints both titles on its error stream whether the report goes to a file or to standard output, checked with real Semgrep in both modes. `pytest` on the seven Semgrep, report, scan and tool test files passed 404 of 404, with every performance rule held to its annotated lines. Real gate after the fix: Hard Eng's own static check ran the security gate with the new log rule, the log no longer holds the line, and the gate passed.
E2E: N/A — no interactive journey; the tests run real Semgrep on the real rule files.
Real service: N/A — Semgrep runs locally; the change calls no outside service.
Retro: The rule file was written with a YAML feature that the scan accepts and Semgrep's own rule check does not, and the gate judged only the report of the scan, never the log. The warning then showed on every run of every project and trained readers to skip it, and a report from an installed project took it for a skipped registry rule. Two things would have caught it at the time: a test that runs the tool's own check on each shipped rule file, and a rule that a scanner log must not show a fall back. Both exist now. For a later rule file: reuse a pattern by an anchor on the list item, not on the text. Round 1 of `challenge` showed two ways around the new log rule: quiet mode, which hides the line, and a first adoption, which would have recorded the failure as an old finding. A rule that reads a tool's log needs the same two questions each time: can the tool be told to stay silent, and can the failure be written off as old. Round 2 showed that a list of forbidden flags is the wrong answer to the first question, because it has to mirror the tool's whole command line. Asking the log for a line that only a full, loud run prints needs no such list. It also showed that a refusal in an adoption must not cost a project the record it already has.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
