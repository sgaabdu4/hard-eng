# Pin Semgrep to 1.187.0

Status: Complete

## Outcome + scope

Every Semgrep command that Hard Eng builds runs 1.187.0, so the hot-path scan keeps the 22 `await-in-loop` findings that 1.187.0 reports, and `develop` and every PR pass the hot-path tests again. Non-goals: pins for the other tools, a freshness check for Hard Eng's own tools and the rule fix for Semgrep 1.188.0, all in issue 870.

## Sources + coverage

Sources: N/A — the maintainer's request in the session is the only source: pin Semgrep to 1.187.0 now ("go with your recomendation") and run pinned versions, not the latest ("It should call the pinned version").
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` `managed_command` (the one place that builds the `uvx <scanner>@<version>` command; it read `SCANNER_VERSIONS`, the newest version that `release_cutoff` allows) and `pin_python_scanners` (the lookup, unchanged). `tests/test_hot_paths.py::test_exact_reported_inputs_keep_all_expected_findings` holds the expected findings in `tests/fixtures/reviewer-inputs/expected.json`.
Same cause: the cause is a tool version chosen by date, so a release changes results with no commit. No earlier fix of this cause. Every other tool in `MANAGED_PYTHON_SCANNERS`, the npm tools that take `@latest` and the mise tools have the same exposure; issue 870 holds them, because only Semgrep fails today.
Single source: the pinned version lives only in `PINNED_SCANNERS` in `.hooks/tool_setup.py`. Searched `.hooks`, `tests` and `.agents/skills/he` for `semgrep@`: `tests/test_own_hooks_semgrep.py:34` and `tests/test_swift.py:823` start their own `semgrep@latest` for rule tests and pass with 1.188.0; they are not Hard Eng's gate command.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decisions:
- The pin applies where the command is built (`managed_command`), because the stored lookup for today's cutoff already holds 1.188.0 and a quick check copies it back. `pin_python_scanners` also skips the lookup of a pinned scanner, so no run downloads or starts 1.188.0 for a `--version` call.
- An exact version, with no version comparison: 1.187.0 is the newest release that passes the expected findings.
- Route: a PR to `develop`, then the normal `develop` → `main` release. `develop` holds only two plan-note commits beyond `main`, so it can release at once and the hotfix route (for a `develop` that cannot release yet) does not apply.
Review declined: features/pin-semgrep/PLAN.md:28 base the fix on `main` by the hotfix rule :: the hotfix rule applies only when `develop` cannot release before projects need the change; `develop` is two plan-note commits ahead of `main` and releases right after this merge, so the normal route is the rule's route
- Proof that the pinned command gives the expected findings: `uvx --exclude-newer 2026-12-03T00:00:00Z semgrep@1.187.0 scan --config .agents/skills/he/semgrep/performance.yaml --timeout 0 --json` over the reviewer inputs found 2,909 of 2,909, 0 missing, 0 extra; `semgrep@1.188.0` found 2,887, 22 missing, 0 extra.
Authority: The maintainer chose the pin in the session ("go with your recomendation"). Commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green; the release to `main` follows the release cadence rule.

## Acceptance + steps

- [x] The hot-path scan reports every expected finding again → `tests/test_hot_paths.py::test_exact_reported_inputs_keep_all_expected_findings` (existing; failed on `develop` with 1.188.0) passes.
- [x] A Semgrep command runs 1.187.0 even when a newer version was looked up → `tests/test_hot_paths.py::test_semgrep_runs_its_pinned_version_even_when_a_newer_one_was_resolved`.
- [x] A pinned scanner is not looked up, and other scanners are looked up as before → `tests/test_tool_setup.py::test_parallel_scanners_run_the_version_found_once_before_them` (now expects only the Ruff lookup and the pinned Semgrep command), `test_a_full_check_looks_up_the_scanner_versions_and_stores_them`, `test_a_quick_check_reuses_the_scanner_versions_of_its_cutoff_hour` and `tests/test_storage_hygiene.py::test_pin_python_scanners_runs_concurrently_and_records_deterministic_order` (their second scanner is now Vulture, which keeps its lookup).

## Baseline + execution

Result: Passed
Evidence: Failed first: PR 869 CI run 47465684050, shard 1, on a branch that does not touch the hot-path files: 8 failures of `test_exact_reported_inputs_keep_all_expected_findings` after the 00:00 UTC cutoff moved to 2026-12-03 and admitted Semgrep 1.188.0 (released 2026-12-02 23:44 UTC). After the repair: the same test passes; see Verification.
Execution: One builder (the maintainer's session) for the two-line change and its test; then the independent review through `challenge`, then CI as the full check.

## Risks + recovery

A later Semgrep release can fix the rule gap while the pin holds 1.187.0 → issue 870 moves the pin with a passing hot-path test. Recovery: revert this commit.

## ux_reference

N/A — no screen; the change is a tool version in a check.

## Verification

Result: Passed
Evidence: CI shard 9 on PR 872 then failed `test_pin_python_scanners_runs_concurrently_and_records_deterministic_order`: it waits for two lookups, and Semgrep no longer has one. After the fix, 542 passed in the test files that name the lookup or the Semgrep command (`tests/test_storage_hygiene.py`, `tests/test_root_scan_pass.py`, `tests/test_tool_setup.py`, `tests/test_hot_paths.py`, `tests/test_ci_speed.py`, `tests/test_direct_commands.py`, `tests/test_hot_path_languages.py`, `tests/test_runner.py`, `tests/test_semgrep_rule_check.py`, `tests/test_tool_execution.py`). Other files, such as `tests/test_ci_setup.py` and `tests/test_gate_hygiene.py`, reach the lookup through `provision_tools`; CI runs them in the whole suite. After review round 1, 173 passed in `tests/test_tool_setup.py` and `tests/test_hot_paths.py` with the lookup skip. Before it, with the gate's pytest command, 603 passed in `tests/test_hot_paths.py`, `tests/test_tool_setup.py`, `tests/test_own_hooks_semgrep.py`, `tests/test_semgrep_rule_check.py`, `tests/test_swift.py`, `tests/test_hot_path_languages.py`, `tests/test_ci_speed.py`, `tests/test_memory_budget.py`, `tests/test_direct_commands.py`, `tests/test_tool_execution.py` and `tests/test_runner.py`, on the commit that records this line. Format, lint and types (pyrefly) pass on the same commit. Escaped bug: no PR gate could catch it, because no commit changed; the hot-path test caught it on the first run after the cutoff moved. The new pinned-command test fails on `develop` b8310e304 (`managed_command` gives `semgrep@1.188.0`) and passes after the fix. The whole full check runs in CI on the PR.
E2E: N/A — no user journey; the hot-path test runs the real Semgrep on the real inputs.
Real service: N/A — no outside service; Semgrep runs locally.
Retro: Semgrep 1.188.0 reached every project at a date cutoff with no commit, and dropped 22 findings → the version is pinned, and issue 870 pins every tool Hard Eng starts, with bumps only through tested PRs. The lookup skip broke a test outside the files the build ran → before a push, run every test file that names the changed function, found by search, not by memory; CI covers the files that reach it through callers.

Delivery target: Merge
Delivery: Pending — required remote proof.
