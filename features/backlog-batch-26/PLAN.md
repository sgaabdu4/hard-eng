# Backlog batch 26: production deploy conditions and triggers

Status: Ready

## Outcome + scope

Partly fix #1644 by restoring folded conditions and inline triggers or rules without alternatives. Keep staging, unsupported structures and runs without PyYAML at their original verdicts.
Journeys: N/A — local CI file analysis has no screen or message journey.

## Sources + coverage

Sources: issue #1644, read in full; batch 26 builder brief of 21 Dec 2026, read in full; old repair diff, read in full; old repair review, read in full. Batch 26 repair 3 brief and the review records for rounds 1 and 2, read in full. Batch 26 repair 4 brief, review round 3 and ruling 2a, read in full. Repair 4 and ruling 2a supersede conflicting scope and gate instructions.
Reviewer: The source-only reader found all forms, no wrong status and no unsupported rule. Added the expected verdicts, shared load, entry points, refusal parity, operating limits and reporting rows. Corrected the trace pointer and specified base comparison, shared judge inspection, table reconciliation, staging tests and red log evidence.
Deliverables: None

- Comparison: In scope — One script runs old and new on each of the eleven inputs
- Structure: In scope — a folded condition with no top-level alternative, or an inline mapping or list on the line of its key with no top-level alternative
- Scalar safety: In scope — a restored inline structure is used only when every key and every value in it, at any depth, is a plain string after the YAML load
- Review 3: In scope — The reviewer’s inputs 1, 2 and 3 must then give exactly the result of `develop`
- Other placements and escaped quotes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 2, 21 Dec 2026. Findings 4 to 7 get no code, subject to ruling 2a for non-string scalars.
- Raw fallback: In scope — A form that the structure reader cannot read gets the verdict of `develop` for the raw text
- Old judge: In scope — The code of `develop` decides everything else, unchanged
- Comparison set: In scope — A generated set of inputs over the eleven families of round 2 and the five of round 1
- Production tests: In scope — The old tests of `tests/test_release_deploys.py` pass with their `origin/develop` expectations.
- Requests: In scope — keep a merge request finding only where the old judge gives a request finding for the same structure
- Runs: In scope — both production test files once more with `CI=true`
- Report: In scope — the table of step 1 with the three classes; the design in five sentences; lines removed and added; the counts of step 3; each expectation that differs from `origin/develop` with its reason; the list of old faults for me; a "not checked" list.

- Verdicts: In scope — A condition with a top-level `||`, or with a parenthesized alternative, gets the verdict of the raw reader
- Entry points: In scope — The rule runs only in `check` without `--quick` and in `adopt`. A fix must add no work to a hook.
- Same load: In scope — the production rule takes that same load
- Refusal parity: In scope — The loaded reader must refuse everything that the indent reader refuses.
- Worktree: In scope — Work only there.
- Source evidence: In scope — open each code line before you rely on it
- Brief copy: In scope — Copy this brief there
- Handover: In scope — Keep it current after each part.
- Scratch: In scope — Remove the scratch folder at the end.
- Run limits: In scope — Never run the whole test suite. Never run `check --full`
- Deferrals: In scope — its decider is "Coordinator ruling, 20 Dec 2026" with the words of this brief that put it off.
- Learning: In scope — Write no new rule text and build no new check for it.
- Red proof: In scope — a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green.
- Caller search: In scope — the test files that call the changed function, found by `command grep -rn "<function name>" tests/`. Guard an empty list: never run `pytest` with no file argument.
- Findings: In scope — Repair every finding in its own commit, also one that is not from your change. Then check the commit order. Run the rest shard at Ready after static and quick
- Limits: In scope — At most 14 commits on the branch in all
- Sizes: In scope — check the size of each file you change, and move a test to a file with room before you squeeze one.
- Commands: In scope — Never pipe a test or a check through `tail` or `head`. Read failures from the top of the log.
- Order result: In scope — must print `order: None`
- Run completion: In scope — Start a long command as a background run and wait for its end notice. Never end your turn while one of your runs is going.
- Processes: In scope — Stop only your own processes, by PID.
- Git: In scope — commit with the repo's set identity. No co-author line.
- Interaction: In scope — Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path.
- Safeguards: In scope — No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- Speed and paths: In scope — No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same. Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). The coordinator times them.
- Comments: In scope — No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.
- Privacy: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Use plain made-up names.
- Dead code: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Head: In scope — The branch head and the commit count.
- Test evidence: In scope — For each issue: the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path.
- Issue text: In scope — For each issue: which stated faults are now gone and which stay open, in words that I can post on the issue. Say "partly fixed" where a part stays open.
- Reader summary: In scope — What the second reader found and what you changed for it.
- Gates: In scope — The static and quick results with exit codes and log paths, and the commit order line.
- Gaps: In scope — Anything you dropped, with the reason. What you did not check.
- GitHub continuation: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
- Inline develop push: In scope — `on: {push: {branches: [develop]}}`, the triggers as an inline mapping
- Inline request: In scope — `on: {push: {branches: [main]}, pull_request: {}}`
- GitLab continuation: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
- Request first: In scope — A production job on `pull_request` and on pushes to `main`, with `if: github.event_name == 'pull_request'` and a folded second line `|| github.ref == 'refs/heads/main'`
- GitLab push alternative: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
- Quoted default: In scope — With `develop` as the default branch: `on: {push: {branches: [develop]}}` and `if: 'github.ref_name == github.event.repository.default_branch'`
- Caller inventory: In scope — list every caller of `release_hits`, the command that starts it, and whether that run can import `yaml`
- Shared document: In scope — A run with PyYAML judges the document that the loader returns.
- Load count: In scope — No file loads two times in one run.
- No library: In scope — A run without PyYAML keeps today's indent reader with no change of verdict.
- Load failure: In scope — A file that the YAML library cannot load gets exactly what `develop` gives for it (the old reader on the raw text, and the staging load finding).
- Branch substitution: In scope — Parse the original file first. Put the branch name in after the parse, in the condition values only.
- Alternatives: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
- Both hosts: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
- Nesting: In scope — Parentheses and `&&` inside an arm keep today's meaning
- Generated cases: In scope — build CI texts from the product of trigger forms (block mapping, inline mapping, list, single word), condition forms (one line, folded `>`, literal `|`, plain continuation line, quoted) and arm sets (release push only; release or `develop`; a request event or release; default-branch name with `develop` as default)
- Oracle: In scope — For inputs in plain one-line block form with no top-level `||`, old and new are equal with no exception.
- Misses: In scope — Each difference must be one of the six forms of the issue or have a structure reason from the closed list.
- Preserved stops: In scope — No row may exist where the loaded reader passes and the indent reader refuses.
- Hook work: In scope — Prove with `hook_work.py` that no hook count rises.
- Staging: In scope — No change to the staging rule's verdicts: the staging tests pass unchanged.
- Scope: In scope — No new check, option, dependency or module.
- Other forms: In scope — If you see a form outside the six that passes wrongly, add a `Later` row with the exact text; do not build it unless the generated table of ruling 4 contains it.
- Output: In scope — Every line that a fix prints has a test of its words.
- Existing checks: In scope — No check becomes weaker. Name the tests that prove the old stops still stop.
- Minimal changes: In scope — The smallest change at the owner of the fault.
- Plan and reader: In scope — Repair each one, then write what it found on the `Reviewer:` line. Start no other subagent.
- Plan commit: In scope — Run the plan check, then commit the plan alone as the first commit.
- Prevention: In scope — the regression test is the prevention
- Red then green: In scope — One test row for each of the six forms above, red first.
- Commit order: In scope — One issue, one test commit, one fix commit.
- Assertion safety: In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Focused proof: In scope — After each fix run only its focused tests
- Final checks: In scope — When every issue is done, once: static, then quick
- Coordinator: In scope — Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`.
- Report: In scope — The caller list of ruling 1. The six rows red and green. The generated table size, the count of rows where the two readers differ, and each such row. The load count per file. One paragraph that a coordinator can post on the issue. The `Later` rows word for word.

## Repository context

Owners: `.hooks/whole_project.py` calls `.hooks/release_deploys.py`. Staging and the CI loader live in `.hooks/release_staging.py`.
Same cause: Search of release readers and history found the prior repair in #1617 (929c95eac, reverted by a79f893e8). It helped with folded and inline forms but lost the request arm and replaced names before parsing. Both hosts, including workflow and job rules, share the production judge. The old diff shows the staging integration. The old review's pages and false-condition cases belong to unchanged staging tests.
Single source: Keep the production judge and the existing shared YAML load. Restore only supported structures and retain the original findings. Do not evaluate alternatives.

A second production test file holds issue examples and the sixteen review families for the separate CI run. Keep the original production tests unchanged.

Caller trace (brief 1), only when a CI file names production:
- `whole_project.workflow_kinds` is the sole runtime caller, via `whole_kinds`. `python3 .hooks/hard-eng.py check` runs it through checked_rules and whole_blocks, including pre-push when it checks. The normal check and `check --shard rest` ensure PyYAML through tool_setup or the sandbox bootstrap. Stop's quick check, static, numbered test shards, session and guard skip it.
- `python3 .hooks/hard-eng.py adopt` reaches it through debt_rules.scan_rules after ensure_python_runtime. Both generated CI hosts use uv with PyYAML for the regular and rest checks.
- In CI only, `python3 .hooks/hard-eng.py check --shard merge` skips bootstrap and uses the runner's Python, which may lack PyYAML. The companion rest check with PyYAML then judges the six forms.
- `uv run pytest` also calls release_hits directly in test_release_deploys, test_release_staging and release_fixture.hits with the project PyYAML dependency, except tests that simulate its absence. This machine's python3 also finds yaml.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous local plan, test and fix commits for #1644 only. The coordinator owns review and delivery.

## Acceptance + steps

- [ ] Regression: Four forms pass that the rule must refuse (issue, Problem) → `tests/test_production_conditions.py::test_production_deploy_forms` fails before the fix in `.hooks/release_deploys.py` and `.hooks/release_staging.py`.
- [ ] Logic: A condition with a top-level `||`, or with a parenthesized alternative, gets the verdict of the raw reader (repair 4 ruling 1) → `tests/test_production_conditions.py::test_known_misses` and compare raw results
- [ ] Logic: The rule runs only in `check` without `--quick` and in `adopt`. A fix must add no work to a hook. (issue, What a fix needs) → N/A — caller trace above and hook measurements
- [ ] Logic: the production rule takes that same load (brief 1) → N/A — inspect ci_document call and count loads across both rules
- [ ] Logic: The loaded reader must refuse everything that the indent reader refuses. (brief 4) → N/A — compare all generated verdicts before first review
- [ ] Logic: Work only there. (brief, Where) → N/A — use assigned branch and checkout, named release files only for production
- [ ] Logic: open each code line before you rely on it (brief, Where) → N/A — check the current owners and history
- [ ] Logic: Copy this brief there (brief, Where) → N/A — source folder for reader only
- [ ] Logic: Keep it current after each part. (brief, Where) → N/A — private handover note
- [ ] Logic: Remove the scratch folder at the end. (brief, Where) → N/A — check assigned scratch and log locations
- [ ] Logic: Never run the whole test suite. Never run `check --full` (brief, Where) → N/A — bounded local runs
- [ ] Logic: its decider is "Coordinator ruling, 20 Dec 2026" with the words of this brief that put it off. (brief, Flow 1) → N/A — check any deferred row
- [ ] Logic: Write no new rule text and build no new check for it. (brief, Flow 3) → N/A — record prevention in Retro and any extra request in report
- [ ] Logic: a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. (brief, Flow 4) → N/A — compare logs and history
- [ ] Logic: the test files that call the changed function, found by `command grep -rn "<function name>" tests/`. Guard an empty list: never run `pytest` with no file argument. (brief, Flow 5) → N/A — inspect test selection
- [ ] Logic: Repair every finding in its own commit, also one that is not from your change. Then check the commit order. Run the rest shard at Ready after static and quick (brief, Flow 6) → N/A — check history and local commands
- [ ] Logic: At most 14 commits on the branch in all (brief, Flow) → N/A — inspect history
- [ ] Logic: check the size of each file you change, and move a test to a file with room before you squeeze one. (brief, Flow) → N/A — count lines
- [ ] Logic: Never pipe a test or a check through `tail` or `head`. Read failures from the top of the log. (brief, Commands) → N/A — run specified commands with time limits and logs
- [ ] Logic: must print `order: None` (brief, Commands) → N/A — order check
- [ ] Logic: Start a long command as a background run and wait for its end notice. Never end your turn while one of your runs is going. (brief, Commands) → N/A — collect exits
- [ ] Logic: Stop only your own processes, by PID. (brief, Commands) → N/A — inspect actions
- [ ] Logic: commit with the repo's set identity. No co-author line. (brief, Commands) → N/A — explicit paths, one ref per lookup, no destructive operations
- [ ] Logic: Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path. (brief, Commands) → N/A — inspect actions
- [ ] Logic: No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [ ] Logic: No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same. Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). The coordinator times them. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [ ] Logic: No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [ ] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Use plain made-up names. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [ ] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [ ] Logic: The branch head and the commit count. (brief, Report) → N/A — include in handoff
- [ ] Logic: For each issue: the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. (brief, Report) → N/A — include in handoff
- [ ] Logic: For each issue: which stated faults are now gone and which stay open, in words that I can post on the issue. Say "partly fixed" where a part stays open. (brief, Report) → N/A — include in handoff
- [ ] Logic: What the second reader found and what you changed for it. (brief, Report) → N/A — include in handoff
- [ ] Logic: The static and quick results with exit codes and log paths, and the commit order line. (brief, Report) → N/A — include in handoff
- [ ] Logic: Anything you dropped, with the reason. What you did not check. (brief, Report) → N/A — include in handoff
- [ ] Logic: `on: {push: {branches: [develop]}}`, the triggers as an inline mapping (issue, Problem 2) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: `on: {push: {branches: [main]}, pull_request: {}}` (issue, Problem 3) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: A production job on `pull_request` and on pushes to `main`, with `if: github.event_name == 'pull_request'` and a folded second line `|| github.ref == 'refs/heads/main'` (issue, A repair 1) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: With `develop` as the default branch: `on: {push: {branches: [develop]}}` and `if: 'github.ref_name == github.event.repository.default_branch'` (issue, A repair 2) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: list every caller of `release_hits`, the command that starts it, and whether that run can import `yaml` (brief 1) → N/A — source trace above and interpreter probe
- [ ] Logic: A run with PyYAML judges the document that the loader returns. (brief 1) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: No file loads two times in one run. (brief 1) → `tests/test_production_conditions.py::test_deploy_rules_share_one_load_per_file`
- [ ] Logic: A run without PyYAML keeps today's indent reader with no change of verdict. (brief 1) → `tests/test_production_conditions.py::test_production_reader_table` and compare each indent verdict to the original code
- [ ] Logic: A file that the YAML library cannot load gets exactly what `develop` gives for it (the old reader on the raw text, and the staging load finding). (brief 1) → `tests/test_production_conditions.py::test_unreadable_file`
- [ ] Logic: Parse the original file first. Put the branch name in after the parse, in the condition values only. (issue, What a fix needs) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: Parentheses and `&&` inside an arm keep today's meaning (brief 3) → `tests/test_production_conditions.py::test_production_arm_boundaries`
- [ ] Logic: build CI texts from the product of trigger forms (block mapping, inline mapping, list, single word), condition forms (one line, folded `>`, literal `|`, plain continuation line, quoted) and arm sets (release push only; release or `develop`; a request event or release; default-branch name with `develop` as default) (brief 4) → `tests/test_production_conditions.py::test_production_reader_table`
- [ ] Logic: For inputs in plain one-line block form with no top-level `||`, old and new are equal with no exception. (brief 4) → `tests/test_production_conditions.py::test_production_reader_table`
- [ ] Logic: Each difference must be one of the six forms of the issue or have a structure reason from the closed list. (brief 4) → `tests/test_production_conditions.py::test_production_reader_table` and classify differences against the base
- [ ] Logic: No row may exist where the loaded reader passes and the indent reader refuses. (brief 4) → `tests/test_production_conditions.py::test_production_reader_table`
- [ ] Logic: Prove with `hook_work.py` that no hook count rises. (brief 5) → N/A — compare all entries against origin/develop
- [ ] Logic: No change to the staging rule's verdicts: the staging tests pass unchanged. (brief 6) → `tests/test_release_shapes.py::test_a_gitlab_pages_job_is_a_job`, `tests/test_release_shapes.py::test_only_the_github_boolean_false_condition_is_a_job_that_never_runs` and the unchanged staging suite
- [ ] Logic: No new check, option, dependency or module. (brief 6) → N/A — inspect the diff and sizes
- [ ] Logic: If you see a form outside the six that passes wrongly, add a `Later` row with the exact text; do not build it unless the generated table of ruling 4 contains it. (brief 6) → N/A — inspect findings against the six forms and table
- [ ] Logic: Every line that a fix prints has a test of its words. (brief, Ends) → `tests/test_production_conditions.py::test_unreadable_file`
- [ ] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. (brief, Ends) → `tests/test_release_deploys.py::test_a_production_job_that_another_branch_starts_fails`
- [ ] Logic: The smallest change at the owner of the fault. (brief, Ends) → N/A — inspect scope, comments, dead code, privacy, line counts and absence of suppressions
- [ ] Logic: Repair each one, then write what it found on the `Reviewer:` line. Start no other subagent. (brief, Flow 1–2) → N/A — compare sources and plan before code
- [ ] Logic: Run the plan check, then commit the plan alone as the first commit. (brief, Flow 3) → N/A — check stage and inspect history
- [ ] Logic: the regression test is the prevention (brief, Flow 3) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [ ] Logic: One test row for each of the six forms above, red first. (issue, What a fix needs) → `tests/test_production_conditions.py::test_production_deploy_forms` and the red log
- [ ] Logic: One issue, one test commit, one fix commit. (brief, Flow 4) → N/A — inspect history and run the order check
- [ ] Logic: A failing assertion must not print a mapping built from the process environment: assert on the one value. (brief, Flow 4) → N/A — inspect tests and failing output
- [ ] Logic: After each fix run only its focused tests (brief, Flow 5) → N/A — search callers and check test counts
- [ ] Logic: When every issue is done, once: static, then quick (brief, Flow 6) → N/A — logs, exit codes, repair findings separately, then order
- [ ] Logic: Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`. (brief, Flow 7) → N/A — hand off locally within 14 commits
- [ ] Logic: The caller list of ruling 1. The six rows red and green. The generated table size, the count of rows where the two readers differ, and each such row. The load count per file. One paragraph that a coordinator can post on the issue. The `Later` rows word for word. (brief, Report items) → N/A — final response with evidence, changes, reader findings and gaps

- [ ] Logic: One script runs old and new on each of the eleven inputs (repair 3) → N/A — compare both versions through release_hits and include the converse cases
- [ ] Logic: a folded condition with no top-level alternative, or an inline mapping or list on the line of its key with no top-level alternative (repair 4 ruling 3) → N/A — classify every added finding and compare every original line with and without YAML
- [ ] Logic: a restored inline structure is used only when every key and every value in it, at any depth, is a plain string after the YAML load (ruling 2a) → `tests/test_production_conditions.py::test_inline_scalars`
- [ ] Logic: The reviewer’s inputs 1, 2 and 3 must then give exactly the result of `develop` (repair 4 ruling 1) → `tests/test_production_conditions.py::test_known_misses`
- [ ] Logic: A form that the structure reader cannot read gets the verdict of `develop` for the raw text (repair 3) → `tests/test_production_conditions.py::test_unreadable_file`
- [ ] Logic: The code of `develop` decides everything else, unchanged (repair 3) → `tests/test_production_conditions.py::test_review_families`
- [ ] Logic: A generated set of inputs over the eleven families of round 2 and the five of round 1 (repair 3) → `tests/test_production_conditions.py::test_review_families`
- [ ] Logic: The old tests of `tests/test_release_deploys.py` pass with their `origin/develop` expectations. (repair 3) → N/A — run the unchanged file and inspect its diff
- [ ] Logic: keep a merge request finding only where the old judge gives a request finding for the same structure (repair 3) → `tests/test_production_conditions.py::test_review_families`
- [ ] Logic: both production test files once more with `CI=true` (repair 3) → N/A — log CI tests, static, quick, rest, order and one hook comparison
- [ ] Logic: the table of step 1 with the three classes; the design in five sentences; lines removed and added; the counts of step 3; each expectation that differs from `origin/develop` with its reason; the list of old faults for me; a "not checked" list. (repair 3) → N/A — local handoff

## Baseline + execution

Result: Passed
Evidence: The Ready plan check passed on the new branch from 9485dbc94. The new production tests then gave 45 failures and 59 passes before the repair.
Execution: One builder, one independent source reader, then plan, failing cases, shared load and judge, focused tests and gates. Coordinator runs the remaining checks and review.

## Risks + recovery

Repair 4 limits for follow-up

- GitHub and GitLab keep the raw result for `||`, including grouped and continued expressions. A second line adding `|| github.ref == 'refs/heads/develop'` after the main check, or `|| $CI_COMMIT_BRANCH == "develop"` after the main rule, can still pass.
- On main pushes and pull requests, `github.ref == 'refs/heads/main' || github.event_name == 'pull_request'` can hide the request, including inside parentheses. With the request first and the main check on the next line the raw reader still reports the request.
- With a pipeline admitting main and develop, `$CI_COMMIT_BRANCH == "main"` followed by `|| $CI_PIPELINE_SOURCE == "push"` can still hide a develop push.
- Both develop and this repair miss the double-quoted GitLab condition `- if: "$CI_COMMIT_BRANCH == \"develop\"` continued with `&& $CI_PIPELINE_SOURCE == \"push\""`. The decoded one-line condition reports develop.
- Both miss `[main, develop]` below GitHub `branches:` and `[push, pull_request]` below `on:`. Both report the starts when the list sits beside its key.
- Both miss `[{if: '$CI_COMMIT_BRANCH == "develop"'}]` below GitLab `rules:`. Beside the key, develop stays clear and this repair reports develop.
- Both miss `on: {push: {branches: [main, 1.10]}}` with `github.ref_name == '1.10'`. Both stay clear for the guard `github.ref_name == '1.1'`. The previous repair invented a push to 1.1. Quote the branch as `'1.10'` to retain its spelling.

Other inherited limits
- Both inline glob triggers passed before this repair because the raw reader misses inline mappings. Only the mapping is in scope. The old glob and ignore rules remain.
- A skipped dependency with a hyphenated name can still hide a deploy guarded by `always() && needs.build-job.result == 'skipped'`.
- A skipped dependency can still hide `success() || needs.build.result == 'skipped'`.
- Neither reader models the target ref of a merged closed request, in inline or block form.
- The block reader can report a closed-action guard for an opened-only trigger. Inline requests with activity filters retain the raw verdict because the judge cannot interpret those filters.
- GitHub branch comparisons can still miss a case difference such as Release and release.
- The fallback in `github.ref_name == (vars.DEPLOY_BRANCH || 'develop')` can still be missed.
- An anchored GitLab `only: ['/^(main|develop)$/']` can still miss develop.

Preserve the raw verdict when the loader fails, including the staging load finding. Ruling 2a covers a regression introduced by restoring a numeric filter. The base and the reviewed branch agree on the primary inputs 4 through 7.

## ux_reference

N/A — no visual surface changes.

## Verification

Result: Pending
Evidence: Ran all 196 earlier inputs, the 20 review examples and controls, and 34 scalar inputs on 6da43067b329. The base gives no finding for each unquoted scalar row. Compare the repaired head against those results and repeat without PyYAML.

For the original 80 trigger combinations, only the default branch without alternatives can gain a finding. Check the inline trigger in all five styles and the block, list and word triggers with plain continuation.

The environment and job conditions can name branches in opposite orders. Keep the order of the job condition, as the raw reader does.
E2E: N/A — the production rule maps CI text to local findings.
Real service: N/A — no outside call changes.
AI calls: N/A — no model calls in this rule.
Retro: Escaped bug #1644 belongs at the production rule's test gate. Add `tests/test_production_conditions.py::test_production_deploy_forms` before the fix and prove nearby valid cases in the table. Review 3 → `tests/test_production_conditions.py::test_known_misses` and `tests/test_production_conditions.py::test_inline_scalars`.
Delivery target: Merge
Delivery: Pending — coordinator owns review, CI and merge.
