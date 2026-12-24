# Skipped plan tests, Dart rows, owed proofs, update messages, GitLab recordings and the Appwrite MCP start (#1779, #1784, #1675, #1478, #1561, #1620)

Status: Complete
Delivery target: Merge

## Outcome + scope

Six separate faults, each with its own commits. A skipped plan test fails the Complete check under each name form that the proof accepts. A quick check says that a Dart Regression row is not proved at the fix. With suites left to CI, a failed lockfile gate owes only the proofs that need its install. A local run does not report a switch-off for a coverage file that it did not make, and an update run does not ask for a Sentry setup that its update branch holds. The Appwrite start script runs an installed server of the pinned version. #1561 stays open.
Non-goals: a proof at the fix for any language (#1634), a report artifact in a job that reads a token, the launcher text of the Appwrite skill.
Journeys: N/A — no person uses a screen here.

## Sources + coverage

Sources: issue #1779 with its batch note, read in full; issue #1784 with its batch note, read in full; issue #1675 with its batch note, read in full; issue #1478 with its comment and batch note, read in full; issue #1561 with its batch note, read in full; issue #1620 with its batch note, read in full; the builder rules of the coordinator thread, read in full
Reviewer: No reader read only the sources and the first plan before the build. After the build, a second agent that did not build the change read the six issues, this plan and the code, and ran them. It found four faults, all repaired below: a proof of a Node package counted although the install of a package folder above it had failed; a proof counted although a dependency was not in the run; a script gate whose settings name another coverage file, or cannot be read, was left to CI; a failed lockfile gate no longer said that the other checks do not run.
Deliverables: None

- #1779 "give the skip rule and the regression proof one owner for the name comparison": In scope — Logic: each skipped Bun, Dart or Swift test that a plan names in a form that the proof accepts fails the check
- #1779 "One row for each name form in the table above": In scope — Logic: each skipped Bun, Dart or Swift test that a plan names in a form that the proof accepts fails the check
- #1779 "A report that gives only a count of skips needs its own ruling": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder rules, 23 Dec 2026. An Xcode summary names no skipped test, so no name can be compared.
- #1784 "A wrong Dart row is refused at the Stop": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder rules, 23 Dec 2026. No proof at the fix is in this tree for any language (#1634).
- #1784 builder task "print one honest line that the row is not proved at the fix": In scope — Logic: a quick check prints one line for each Dart Regression row whose fix is in the branch
- #1784 "A Stop after an edit of a Dart file that is not a file of the row starts 0 test runs": In scope — Logic: a quick check prints one line for each Dart Regression row whose fix is in the branch
- #1784 "Measure first", "its own, smaller input list", "The measured times", "A record that the quick run wrote never lets the default check leave out a proof", "The default check gives the same class as before": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder rules, 23 Dec 2026. Each needs the proof at the fix, which this change does not build.
- #1675 "a proof is asked for only when the install and lockfile gates of its own group passed in this run": In scope — Logic: with suites left to CI and a failed lockfile gate, only a proof whose own install passed runs
- #1675 "each other result equals the base branch for every input with no failed gate": In scope — Logic: with no failed lockfile gate the CI-owned proofs take the same path as before
- #1675 "one generated table": In scope — Logic: with suites left to CI and a failed lockfile gate, only a proof whose own install passed runs
- #1478 "the dead-code gate reports the missing input with that reason, not a switch-off": In scope — Regression: a coverage file that a tests gate of the group writes, but not in this run, has its own words
- #1478 comment "a gate whose input is written by a gate that this run skipped is skipped with it": In scope — Logic: a script gate that reads the coverage of a tests gate that is left to CI is left with it, by name
- #1478 "The Sentry notice of an update run reads the update branch head": In scope — Regression: no Sentry notice when the update branch that holds this commit has the DSN
- #1561 "Decide what a GitLab job may keep": Later — coordinator — Authority: "Failing check → Hard Eng is strict: fix the project, never offer to weaken it." (AGENTS.md); builder rules, 23 Dec 2026. See the Decision for #1561: nothing new.
- #1561 "Each option needs a machine check that fails closed": Later — coordinator — Authority: "Failing check → Hard Eng is strict: fix the project, never offer to weaken it." (AGENTS.md); builder rules, 23 Dec 2026. No option is added.
- #1561 "For `flutter drive`, keep the tool's machine-readable report and the server log": Later — coordinator — Authority: "Failing check → Hard Eng is strict: fix the project, never offer to weaken it." (AGENTS.md); builder rules, 23 Dec 2026. The report and the log can hold a token as written.
- #1620 "The launcher runs an installed program ... at the pinned version and uses uvx only when that program is absent": In scope — Regression: the Appwrite start script runs an installed server of the pinned version and else uvx
- #1620 "the update step moves projects that have the old launcher": In scope — Logic: an update gives an existing generated start script the new lines and leaves an edited one
- #1620 "the MCP setup check": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder rules, 23 Dec 2026. That check only reads the old `uvx` settings form; Hard Eng writes the launcher path into settings, so no setting changes.
- #1620 "the skill's launcher text": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); builder rules, 23 Dec 2026. The text is in the skill's own repository.

## Repository context

Owners: `.hooks/change_size.py` `plan_skips` and `.hooks/regression_reports.py` (name matchers); `.hooks/plan_order_full.py` (Regression candidates); `.hooks/proof_owner.py` `check_regressions`; `.hooks/fallow_resolved.py` `proved_hits`, `.hooks/fallow_settings.py` and `.hooks/reports.py` `quick_groups`; `.hooks/local_stack_setup.py` `plan_local_stack`
Same cause: #1779 compares names as text where the proof uses matchers. #1675 is the rule of #1674 missing on the CI-owned path. #1478 judges a run or a tree as if it were the whole project. #1620 starts a long-lived process through `uvx`.
Single source: skipped plan tests are matched by the proof's matchers in `regression_reports.py`; the failed installs by `dependency_graph.failed_locks`; the server pin by `tool_setup.TOOL_VERSIONS`. Paths searched: `.hooks`, `tests`, `.agents`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026 (builder rules of the coordinator thread).
Decision (#1779): today's comparison of equal names stays. The matchers only add failures, so no skip that failed before passes now. Python keeps today's rule, which holds its forms.
Decision (#1784): slice 1 of #1634, the proof at the fix, is not in this tree. The quick check reads the Regression candidates that it already builds, so the line costs no read and no process.
Decision (#1675), table. Facts: a lockfile gate failed; the test has one owner gate of a supported language; no lockfile gate that its group uses failed; each of those lockfile gates passed in this run; no install or code generation of its group or of a group that it depends on failed, and each that has such a gate passed. A dependency that this run does not hold counts as not passed. A JavaScript test also needs the install of each JavaScript or Deno package, and each package with no language, in a folder above it, because Node looks for packages there. No lockfile failed: the path of before. A lockfile gate that the group uses and that this run does not hold counts as not passed. A lockfile failed and each other fact holds: the proof runs. Any other case: owed with the lockfile reason, as before. The checks that do not run are told in one line.
Decision (#1478 coverage), table. Facts: the gate runs Fallow and has no Fallow report type; its settings or flag name a coverage file; a tests gate of its group writes coverage and is left to CI in this run. All hold: the gate is left to CI and named. A flag or settings that name another file, or settings that cannot be read here: the gate runs, as before. Words of a refusal: no tests gate of the group writes the file: the words of before. One writes it but did not run: "not made in this run". Git tracks it: "is tracked by Git".
Decision (#1478 Sentry): the notice is left out only when `refs/heads/hard-eng/update` holds `HEAD` and its environment files have each DSN. Any other case prints it.
Decision (#1561): no change. A JSON or JUnit report holds failure messages and test output as written, so it can print a token. The generated GitLab job reads `GITHUB_TOKEN`. A rule that accepts its report keeps a possible token in an artifact, which weakens the CI secret upload rule. A job that reads no stored variable can keep its output today, and `tests/test_e2e_recording.py::test_the_printed_step_of_each_finding_works` proves that.
Decision (#1620): measured with uv 0.14.0 and a private cache: while `uvx --from mcp-server-appwrite@3.2.1` ran, `uv cache prune` waited until its time limit; while the Python of an installed tool ran, it ended with 0. Source of the start forms: the PyPI metadata of `mcp-server-appwrite` 3.2.3 and `docs/self-hosted.md` of `appwrite/mcp` on `main`, both read on 24 Dec 2026; both give `uvx mcp-server-appwrite`. The installed command `mcp-server-appwrite` was made by `uv tool install` of 3.2.1 here. The script runs it only when its installed version is the pin. Hard Eng installs nothing into the user's tools. Compared with uv 0.14.0 on four states: pin installed, other version installed, none installed, pin installed with an extra. All four gave the expected result.

## Acceptance + steps

- [x] Regression: a skipped test that a plan names by group path, full title, leaf in a group or without `()` fails the check → `tests/test_skipped_plan_names.py::test_a_skipped_plan_test_fails_in_each_name_form`; fixed files `.hooks/change_size.py` and `.hooks/regression_reports.py`
- [x] Logic: each skipped Bun, Dart or Swift test that a plan names in a form that the proof accepts fails the check, and a near name, another file or a passed test does not → `tests/test_skipped_plan_names.py::test_a_skipped_plan_test_fails_in_each_name_form`
- [x] Logic: a quick check prints one line for each Dart Regression row whose fix is in the branch, and starts no test run → `tests/test_dart_row_note.py::test_a_quick_check_says_that_a_dart_row_is_not_proved_at_the_fix`
- [x] Regression: with suites left to CI, a failed lockfile gate of one group does not owe the proof of a group with a sound install → `tests/test_ci_owned_lock_proofs.py::test_only_a_proof_with_its_own_passed_install_runs`; fixed files `.hooks/proof_owner.py`
- [x] Logic: with suites left to CI and a failed lockfile gate, only a proof whose own install passed runs → `tests/test_ci_owned_lock_proofs.py::test_only_a_proof_with_its_own_passed_install_runs`
- [x] Logic: a proof that can read the install of a Node package above it, or of a dependency, that did not pass in this run is owed → `tests/test_ci_owned_lock_proofs.py::test_a_proof_that_can_read_an_unproved_install_is_owed`
- [x] Logic: a failed lockfile gate tells that only the other installs and code generation still run → `tests/test_ci_owned_lock_proofs.py::test_the_checks_that_a_failed_lockfile_gate_drops_are_told`
- [x] Logic: with no failed lockfile gate the CI-owned proofs take the same path as before → `tests/test_ci_owned_lock_proofs.py::test_with_no_failed_lockfile_gate_each_proof_goes_on`
- [x] Regression: a coverage file that a tests gate of the group writes, but not in this run, has its own words → `tests/test_left_coverage_reader.py::test_each_coverage_refusal_names_its_own_cause`; fixed files `.hooks/fallow_resolved.py`, `.hooks/resolved_settings.py`, `.hooks/fallow_settings.py` and `.hooks/reports.py`
- [x] Logic: a script gate that reads the coverage of a tests gate that is left to CI is left with it, by name → `tests/test_left_coverage_reader.py::test_a_script_reader_of_coverage_is_left_to_ci_with_its_tests_gate`
- [x] Regression: no Sentry notice when the update branch that holds this commit has the DSN → `tests/test_sentry_update_branch.py::test_the_notice_reads_the_update_branch_head`; fixed files `.hooks/local_stack_setup.py`
- [x] Regression: the Appwrite start script runs an installed server of the pinned version and else uvx → `tests/test_appwrite_mcp_installed.py::test_the_start_script_runs_an_installed_server_of_the_pin`; fixed files `.hooks/appwrite_mcp_start.py`
- [x] Logic: an update gives an existing generated start script the new lines and leaves an edited one → `tests/test_appwrite_mcp_installed.py::test_an_update_gives_an_old_start_script_the_new_lines`

## Baseline + execution

Result: Passed
Evidence: `origin/develop` is `e983fbaba`. On the builder rules' record the rest shard gives 21 of 22 there; `source-freshness` fails with HTTP 403 on this cloud machine.
Execution: One builder. This plan first. For each fault a red test commit and then the fix commit, in the order #1779, #1784, #1675, #1478, #1620.

## Risks + recovery

- A rule that fails more: the skip rule, for a skipped test that the proof's matchers accept. In this repository and its two skill submodules no plan names a Bun, Dart or Swift test that is skipped; a count on installed private projects is owed.
- #1675 runs more installs and proofs after a failed lockfile gate, so a run can report more failures than before. Only a run with a failed lockfile gate changes.
- #1675 changes what two old cases of `tests/test_proof_owner.py` expect. Old: after the failed lockfile gate the other installs do not run, and each proof is owed. New: they run, and a proof with its own passed install runs.
- #1478 reads the `package.json` of a `bun run` gate once more, only in a group whose tests gate writes coverage and only when suites are left to CI.
- #1478 Sentry: the notice also stays away on another branch whose commit the update branch holds, and after an uncommitted removal of the DSN.
- #1675: a full local run still runs the proof of a Node package after the install of an undeclared package above it failed, as on the base. A root package that supplies tools belongs in `depends_on`.
- #1779: two tests with the same Swift Testing name in two test targets, or the same group path in `a/x.test.ts` and `b/a/x.test.ts` of one report, are not told apart, as in the proof. A skip of one fails a plan that names the other.
- #1620: an installed server of the pinned version whose Python files are damaged starts and fails; the script then does not use `uvx`. With uv 0.14.0, a folder with a space, no network, and an install that is absent, older, newer, without its Python, its receipt or its package record each gave the expected start.

Near misses of the rules that refuse less, each a row of its test:

- #1675 (`tests/test_ci_owned_lock_proofs.py`), owed: own lockfile failed; both failed; own generate failed; own install did not run; depends on a failed group; depends on a group with no mark; unsupported language; test in no package; group with no lockfile gate; passed mark beside a failed gate; mark of another language; lockfile gate that this run does not hold; failed JavaScript or Deno package one or two folders above; dependency that this run does not hold.
- #1478 coverage (`tests/test_left_coverage_reader.py`), stays in the local check: settings without coverage; no settings; flag that names another file; tests gate without coverage; `eslint`; `echo fallow`; two commands in one script; `vite build`; settings that extend a file without coverage, a file that is absent or a package that is absent; settings that name another file; `--config` of a file without coverage.
- #1478 Sentry (`tests/test_sentry_update_branch.py`), notice printed: one of two environments; branch without a DSN; empty DSN; DSN of another environment; bad JSON; empty settings; near branch name; other branch; update branch without this commit; tag with the branch name.
- Each issue has its own commits; revert its fix commit to take it out.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: the focused test files passed; the static, quick and rest runs of the check are reported by the builder to the coordinator.
E2E: N/A — no user journey; the tests run the check and the start script on temporary repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid call is added.
Retro: None — two faults that the checks of this branch found were repaired before the report; no new check is needed.

Delivery target: Merge
Delivery: Pending — required remote proof.
