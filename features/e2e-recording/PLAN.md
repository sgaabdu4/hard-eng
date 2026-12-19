# E2E recording: a failed local-stack E2E job on the build server keeps its recording

Status: Ready

## Outcome + scope

The local-stack E2E job that Hard Eng writes keeps a recording when it fails, on GitHub Actions and on GitLab CI (#1536). The generated E2E command keeps a trace or report of a failed first run, and the generated job uploads the suite's output folder when the job fails. A new check in `local_stack_findings` gives a finding to a job that runs `sh scripts/local-stack.sh e2e` and keeps no recording, or whose upload it cannot read. The CI secret upload rule stays as strict as it is, and the generated jobs pass it. The e2e skill gets one rule line for a failure that does not repeat on the developer machine. Non-goals: a retry allowance, an automatic rerun command, a failure ledger, an artifact download tool, a Node run that reads a config file, a skip setting, a change for hand-written hosted jobs that read real secrets, and readers for other tools or hosts.
Journeys: N/A — CI job text, a check and a skill line; no user-facing screen journey.

## Sources + coverage

Sources: GitHub issue #1536 (body, no comments), read in full; the coordinator brief of 19 Dec 2026 for this build, read in full; https://playwright.dev/docs/test-cli (the `--trace` and `--output` rows), read in full; https://playwright.dev/docs/api/class-testoptions#test-options-trace (the trace modes), read in full; https://github.com/actions/upload-artifact/blob/main/action.yml (the inputs), read in full; https://docs.gitlab.com/ci/yaml/#artifactswhen (`artifacts:when` and `artifacts:paths`), read in full; https://docs.gitlab.com/ci/variables/ (project variables, scope and leaks), read in full; https://mise.jdx.dev/dev-tools/github-tokens.html (which token names mise reads), read in full; https://bun.com/docs/cli/run (flags after the script name), read in full; the Flutter tool source `packages/flutter_tools/lib/src/commands/test.dart` and `drive.dart` on the `stable` branch (the `file-reporter` and `screenshot` options), read in full for those options.
Reviewer: N/A — the coordinator starts the second reader on this plan's first commit and forwards its list; each point becomes a row, a step or a stated limit here.
Deliverables: None

- #1536 suggestion 1, the settings keep a trace on failure: In scope — The generated Playwright command keeps a trace of a failed first run with no retry
- #1536 suggestion 1, Flutter suites: In scope — The generated Flutter commands write their report or screenshots into the uploaded folder
- #1536 suggestion 1, the pipeline uploads it when the job fails (GitHub): In scope — The generated GitHub job uploads the output folder when it fails and passes both checks
- #1536 suggestion 1, the pipeline uploads it when the job fails (GitLab): In scope — The generated GitLab job keeps the output folder when it fails and passes both checks
- #1536 suggestion 1, a check per host: In scope — A local-stack E2E job without an upload on failure gets a finding
- #1536 suggestion 1, a project the check cannot read gets a finding, not a pass: In scope — A job whose upload path the check cannot read gets a finding
- Brief point 3, the secret upload rule stays: In scope — A job that reads a real project secret and uploads browser output is still refused
- Brief point 3, the generated GitLab job counted as a job that reads secrets: In scope — The generated GitLab job keeps the output folder when it fails and passes both checks
- Brief point 5, installed projects: In scope — The printed step of each finding works
- Brief, no hook gets slower: In scope — No CI file changed means no new work in the hooks
- #1536 suggestion 2 and 3, the rule for a failure that does not repeat locally, and what stays blocking: In scope — The e2e skill holds the rule line for a failure seen only on the build server
- Brief, no retry allowance, rerun command, ledger, download tool, Node run or skip setting: Proposal — none is built; the rule line allows no retry setting and the check has no switch-off; yes — coordinator, brief of 19 Dec 2026 ("What this must not do")
- Hand-written hosted jobs that read real secrets, other tools (Cypress, Detox, Maestro, XCUITest) and other hosts: Proposal — not in this step, named under Limits; yes — coordinator, brief of 19 Dec 2026 ("No change for hand-written hosted jobs that read real secrets, and no reader for other tools or hosts, in this step")

## Repository context

Owners: `.hooks/local_stack.py` (`local_stack_findings`, `runs_local_e2e`, new `recording_findings`); `.hooks/local_stack_setup.py` (`RUN_E2E`, `STOP`, `local_stack_job`, `gitlab_local_stack_job`, `add_local_stack_job`, `e2e_line`); `.hooks/ci_secret_upload.py` (`browser_output`, `uploads_on_failure`, `github_secret_names`, `variable_reads`, `_gitlab_upload_hits`); `.hooks/gitlab_ci.py` (`SETUP_LINES`, `mise_lines`, `TOKEN_HINT`); `.hooks/env_config.py` (`_scan_env_state`, `_cached_env_state`, `env_config_findings`); `.hooks/whole_project.py` (`whole_kinds`, `_mcp_drift_needed`, `whole_scan`); `.hooks/shards.py` (`UPLOAD`, the pinned upload action); `.agents/skills/e2e/SKILL.md`.
Same cause: N/A — a missing check and generator step, not a defect in existing code. Other E2E jobs that keep no recording (the nightly E2E workflow, hand-written jobs that do not run the local stack, other hosts) are named under Limits.
Single source: the upload action pin → `shards.UPLOAD` (searched `.hooks` for `upload-artifact@`: `shards.py` only); the CI run line → `local_stack.CI_RUN`; the GitLab job read of variables → one new function in `ci_secret_upload.py` that `_gitlab_upload_hits` and the new check both call (moved out of `_gitlab_upload_hits`, not copied); the GitLab setup lines → `gitlab_ci.mise_lines`, which builds both forms from one table of cache folders; the output folder name `test-results` → one constant in `local_stack.py` that the generator, the command and the finding text read. No copy found.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 19 Dec 2026 for issue #1536 ("The outcome" points 1 to 5, "What this must not do", "Stop rule"). "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decision: point 3 facts. `variable_reads` counts seven names in the generated GitLab job (`BUN_INSTALL_CACHE_DIR`, `GH_TOKEN`, `GITHUB_TOKEN`, `MISE_CACHE_DIR`, `MISE_DATA_DIR`, `MISE_STATE_DIR`, `UV_CACHE_DIR`), all from `gitlab_ci.SETUP_LINES`, in both `script` and `after_script`. The five cache folders count because `export X="${X:-default}"` reads `X` before it sets it. The two token names count because `export GITHUB_TOKEN="${GITHUB_TOKEN:-${GH_TOKEN:-}}"` reads them; on GitLab that is a real token that the owner stores (`TOKEN_HINT`), not the short-lived `github.token` that the GitHub reader exempts. So no name is added to a list of known names: that would weaken the rule. An eighth name, `tools`, counted once the job kept artifacts: `read -r -a tools` sets it, and `variable_reads` did not know `read`; the reader now counts a `read` target as set by the script, and the variable read into it still counts.
Decision: the change for GitLab is in the generator, not in the rule. The stack job's setup lines set the five cache folders to fixed folders under `.git/hard-eng/tools` (no runner override for this job), and leave out the token line. mise reads `GITHUB_TOKEN` from the job's environment by itself (mise github-tokens page: "`MISE_GITHUB_TOKEN`, then `GITHUB_API_TOKEN`, then `GITHUB_TOKEN`"; "mise does not read `GH_TOKEN` itself"), so `mise install` keeps the stored token. After the install and before the E2E run, the job runs `unset GITHUB_TOKEN GITHUB_API_TOKEN MISE_GITHUB_TOKEN GH_TOKEN`, so the E2E run and its output never hold the GitHub token. Cost: the stack job no longer maps `GH_TOKEN` to `GITHUB_TOKEN` for mise, and a runner that sets its own cache folders is not used by this job.
Decision: the generated Playwright command adds `--trace=retain-on-failure --output=test-results` only when the suite's `test:e2e` (or `e2e`) script is one `playwright test` command with no shell operator; else it adds nothing (bun passes flags after the script name to the script, so a chained script would give them to its last command). `retain-on-failure` records every run and keeps the trace of a failed run (Playwright test options page); the retry check refuses retries, so the retry modes would record nothing. The Flutter `flutter test` command adds `--file-reporter=json:test-results/e2e.json`; the `flutter drive` command adds `--screenshot=test-results`.
Decision: the generated GitHub job gets one step before the stop step: `Keep the E2E recording of a failed run`, `if: failure()`, `uses:` the `shards.UPLOAD` pin, `with: name: e2e-recording-${{ github.run_attempt }}`, `path: <suite folder>/test-results`. The GitLab job gets `artifacts: when: on_failure, paths: [<suite folder>/test-results]`.
Decision: the check reads only the CI files that hold the run line. A job that runs the line passes when, after the run step (GitHub), an `upload-artifact` step runs on failure (`uploads_on_failure`) with a literal path that `browser_output` accepts, or (GitLab) its effective `artifacts` has `when` `on_failure` or `always` and a literal path that `browser_output` accepts. A path with `$`, a file that does not parse, or no such step gives a finding. A job that reads a secret (`github_secret_names`, or the GitLab job reads) gets a finding that says to move the secret reads to a job that uploads nothing; it never says to add the upload beside them.
Decision: installed projects. Setup and update call `add_local_stack_job`; it now also inserts the upload step into an existing generated job (found by the generated stop step's name) that lacks it, so an update writes it. A managed `.gitlab-ci.yml` is rendered again on each setup run. The finding prints `python3 .hooks/hard-eng.py local-stack write` for these, and the exact step fields for a job that Hard Eng did not write.
Decision: hook cost. The new reader runs only when `whole_kinds` gets no changed set, runs in CI, or the change touches a CI file; this copies `_mcp_drift_needed` in `whole_project.py`. `env_config_findings`, `_cached_env_state` and `_scan_env_state` pass a `recording` flag, and the cache key holds it. The quick check (the Stop hook) runs the env rules with `stack=False` and never reaches it. `yaml`, `ci_cache`, `gitlab_ci` and `ci_secret_upload` load inside the reader only.

## Acceptance + steps

Each change follows a failing test committed first. Commit order: this plan; red check tests; check fix; red generator tests; generator fix (GitHub and GitLab, the trace and report flags); red printed-step and hook-cost tests; their fix; the skill line. The generator tests run the check, so the check comes first.

- [ ] The generated Playwright command keeps a trace of a failed first run with no retry, and a chained script gets no flag → `tests/test_e2e_recording.py::test_the_generated_playwright_command_keeps_a_trace_of_a_failed_first_run` + a real Playwright run in a scratch project: the generated line on one failing test leaves a `trace.zip` under `test-results` (result in Verification).
- [ ] The generated Flutter commands write their report or screenshots into the uploaded folder → `tests/test_local_stack_setup.py::test_setup_writes_an_appwrite_script_only_beside_a_pinned_compose_file` (`flutter test` with `--file-reporter=json:test-results/e2e.json`) and `tests/test_local_stack_setup.py::test_nested_and_flutter_drive_suites_get_their_own_lines` (`flutter drive` with `--screenshot=test-results`).
- [ ] The generated GitHub job uploads the output folder when it fails and passes both checks (the new check, `secret_upload_hits` on the full file, `workflow_hits`) → `tests/test_e2e_recording.py::test_the_generated_github_job_uploads_its_recording_and_passes_both_checks`.
- [ ] The generated GitLab job keeps the output folder when it fails and passes both checks (the new check, `secret_upload_hits` on the full file, `gitlab_workflow_hits`), reads no token name and unsets the token names before the E2E run → `tests/test_e2e_recording.py::test_the_generated_gitlab_job_keeps_its_recording_and_passes_both_checks`.
- [ ] The GitLab secret rule counts a name that `read` sets in the same script as set there (the generated job's `read -r -a tools`), and still counts the stored variable read into it → `tests/test_ci_secret_upload.py::test_a_name_that_read_sets_is_not_a_stored_variable`, after the fix in `.hooks/ci_secret_upload.py`.
- [ ] A local-stack E2E job without an upload on failure gets a finding, on GitHub and on GitLab, also when the upload runs only on success → `tests/test_e2e_recording.py::test_a_job_without_the_upload_gets_the_finding`, and a literal output folder uploaded on failure or kept `always` passes → `tests/test_e2e_recording.py::test_a_job_with_the_upload_on_failure_passes`.
- [ ] A job whose upload path the check cannot read gets a finding: a path from `${{ env }}` or `$VAR`, and a CI file that does not parse → `tests/test_e2e_recording.py::test_a_job_whose_upload_path_cannot_be_read_gets_the_finding`.
- [ ] A job that reads a real project secret and uploads browser output is still refused by the secret rule, and the recording finding tells the owner to move the secret reads → `tests/test_e2e_recording.py::test_a_job_that_reads_a_project_secret_is_still_refused`.
- [ ] The printed step of each finding works: an installed GitHub job without the upload, after `local-stack write`; a managed GitLab file, after `local-stack write`; a hand-written GitHub job, after the printed step fields are added; each then has no finding and passes the secret rule → `tests/test_e2e_recording.py::test_the_printed_step_of_each_finding_works`.
- [ ] No CI file changed means no new work in the hooks: `whole_kinds` with a changed set of only app files does not call the reader, and with a changed workflow it does → `tests/test_e2e_recording.py::test_no_ci_file_changed_means_no_recording_work`, and `tests/test_local_stack_setup.py::test_the_layout_module_loads_no_local_stack_owner` passes unchanged.
- [ ] The e2e skill holds the rule line for a failure seen only on the build server → `tests/test_skill_links.py` and each test under `tests/` that names `.agents/skills/e2e/SKILL.md` pass; `biome ci .agents/skills` passes.
- [ ] Logic: No hook entry does more imports, file opens, process starts or regex compiles → N/A — hook work is a measure; proof: `uv run python hook_work.py --base origin/develop`, run by the coordinator after the last hook change, and the hook-cost test above.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on the starting tree (develop 8c2b99e25 plus this plan): exit 0, only the secret scan ran (no package reads a plan).
Execution: one builder, in the commit order above; focused tests after each fix, `check --base origin/develop --static` and `--quick` after each code commit; at the end, in one heavy-lock call, the focused test files and `check --base origin/develop --shard rest`; the coordinator runs the second reader, the rule-text reader and judge cases, `challenge`, `hook_work` and the Complete check, and pushes.

## Risks + recovery

- Every installed project with a local-stack job gets a new finding until its update writes the upload step. Recovery: the update writes it; a hand-written job gets the exact fields.
- A runner that relies on its own cache folders for the GitLab stack job loses them for that job, and `GH_TOKEN` no longer reaches mise there. Recovery: store the token as `GITHUB_TOKEN`, as `TOKEN_HINT` already says.
- Limits: the check does not read the trace setting of a project's own config or command; it reads only the upload. GitLab `include:` files, reusable workflows and composite actions are not read, so an upload there gives a finding. Hand-written hosted jobs that read real secrets, the nightly E2E workflow, Cypress, Detox, Maestro, XCUITest, Appium and hosts other than GitHub and GitLab are not read. On GitLab, project variables reach a job's environment without a read in its script, and the secret rule counts only reads; the generated job unsets the GitHub token names, and other stored variables stay a limit of the existing rule. GitLab keeps `always` artifacts except when the job times out (GitLab YAML page); a timed-out job may keep no recording.

## ux_reference

N/A — no screen changes; CI job text, a check and a skill line.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the generated jobs are proved by fixture tests and one real Playwright run.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — written at task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
