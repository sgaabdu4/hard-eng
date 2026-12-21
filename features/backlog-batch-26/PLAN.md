# Backlog batch 26: folded production deploy conditions

Status: Complete

## Outcome + scope

Read folded and continued conditions as their one-line forms. Keep the original verdict for alternatives, inline structures and runs without PyYAML.
Journeys: N/A — local CI file analysis has no screen or message journey.

## Sources + coverage

Sources: issue #1644, read in full; batch 26 builder brief of 21 Dec 2026, read in full; old repair diff, read in full; old repair review, read in full. Batch 26 repair 3 brief and the review records for rounds 1 and 2, read in full. Batch 26 repair 4 brief, review round 3 and ruling 2a, read in full. Inline exit brief and the closed check on 608d64dd9d0f, read in full. The exit brief supersedes conflicting scope and verification instructions.
Reviewer: The source-only reader found all forms, no wrong status and no unsupported rule. Added the expected verdicts, shared load, entry points, refusal parity, operating limits and reporting rows. Corrected the trace pointer and specified base comparison, shared judge inspection, table reconciliation, staging tests and red log evidence.
Deliverables: None

- Comparison: In scope — One script runs old and new on each of the eleven inputs
- Structure: In scope — a condition written as a folded or literal block scalar, or continued over lines, is judged as the same condition on one line
- Inline structures: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Coordinator ruling, 21 Dec 2026: "The reading of inline structures leaves this change and is its own issue; every inline structure keeps develop's result."
- Review 3: In scope — The reviewer’s inputs 1, 2 and 3 must then give exactly the result of `develop`
- Raw fallback: In scope — A form that the structure reader cannot read gets the verdict of `develop` for the raw text
- Old judge: In scope — The code of `develop` decides everything else, unchanged
- Comparison set: In scope — A generated set of inputs over the eleven families of round 2 and the five of round 1
- Production tests: In scope — The old tests of `tests/test_release_deploys.py` pass with their `origin/develop` expectations.
- Requests: In scope — keep a merge request finding only where the old judge gives a request finding for the same structure
- Runs: In scope — both production test files once more with `CI=true`
- Report: In scope — the list of true new findings

- Verdicts: In scope — A condition with a top-level `||`, or with a parenthesized alternative, gets the verdict of the raw reader
- Entry points: In scope — The rule runs only in `check` without `--quick` and in `adopt`. A fix must add no work to a hook.
- Same load: In scope — the production rule takes that same load
- Unchanged files: In scope — If F holds no folded or continued condition, the finding set equals develop's finding set for F, byte for byte.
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
- Limits: In scope — At most 16 commits on the branch in all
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
- GitLab continuation: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
- Request first: In scope — A production job on `pull_request` and on pushes to `main`, with `if: github.event_name == 'pull_request'` and a folded second line `|| github.ref == 'refs/heads/main'`
- GitLab push alternative: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md) Repair 4 ruling 1, 21 Dec 2026. The reading of top-level alternatives and of parentheses leaves this branch.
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
- Comparison: In scope — For each row the table computes the expected value by rule 1 or rule 2 from saved develop runs.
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
- Red then green: In scope — The three cases of the record are the red proof
- Commit order: In scope — One issue, one test commit, one fix commit.
- Assertion safety: In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Focused proof: In scope — After each fix run only its focused tests
- Final checks: In scope — When every issue is done, once: static, then quick
- Coordinator: In scope — Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`.
- Report: In scope — The caller list of ruling 1. The six rows red and green. The generated table size, the count of rows where the two readers differ, and each such row. The load count per file. One paragraph that a coordinator can post on the issue. The `Later` rows word for word.

## Repository context

Owners: `.hooks/whole_project.py` calls `.hooks/release_deploys.py`. Staging and the CI loader live in `.hooks/release_staging.py`.
Same cause: Search of release readers and history found the prior repair in #1617 (929c95eac, reverted by a79f893e8). It helped with folded and inline forms but lost the request arm and replaced names before parsing. Both hosts, including workflow and job rules, share the production judge. The old diff shows the staging integration. The old review's pages and false-condition cases belong to unchanged staging tests.
Single source: The indent reader marks multiline conditions. The same YAML load used by staging supplies only those condition values. The original production judge reads the result once.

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

- [x] Regression: a condition written as a folded or literal block scalar, or continued over lines, is judged as the same condition on one line (exit brief) → `tests/test_production_conditions.py::test_production_deploy_forms` fails before the fix in `.hooks/release_deploys.py` and `.hooks/release_staging.py`.
- [x] Logic: A condition with a top-level `||`, or with a parenthesized alternative, gets the verdict of the raw reader (repair 4 ruling 1) → `tests/test_production_conditions.py::test_known_misses` and compare raw results
- [x] Logic: The rule runs only in `check` without `--quick` and in `adopt`. A fix must add no work to a hook. (issue, What a fix needs) → N/A — caller trace above and hook measurements
- [x] Logic: the production rule takes that same load (brief 1) → N/A — inspect ci_document call and count loads across both rules
- [x] Logic: If F holds no folded or continued condition, the finding set equals develop's finding set for F, byte for byte. (exit rule 1) → N/A — compare exact finding lines
- [x] Logic: Work only there. (brief, Where) → N/A — use assigned branch and checkout, named release files only for production
- [x] Logic: open each code line before you rely on it (brief, Where) → N/A — check the current owners and history
- [x] Logic: Copy this brief there (brief, Where) → N/A — source folder for reader only
- [x] Logic: Keep it current after each part. (brief, Where) → N/A — private handover note
- [x] Logic: Remove the scratch folder at the end. (brief, Where) → N/A — check assigned scratch and log locations
- [x] Logic: Never run the whole test suite. Never run `check --full` (brief, Where) → N/A — bounded local runs
- [x] Logic: its decider is "Coordinator ruling, 20 Dec 2026" with the words of this brief that put it off. (brief, Flow 1) → N/A — check any deferred row
- [x] Logic: Write no new rule text and build no new check for it. (brief, Flow 3) → N/A — record prevention in Retro and any extra request in report
- [x] Logic: a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. (brief, Flow 4) → N/A — compare logs and history
- [x] Logic: the test files that call the changed function, found by `command grep -rn "<function name>" tests/`. Guard an empty list: never run `pytest` with no file argument. (brief, Flow 5) → N/A — inspect test selection
- [x] Logic: Repair every finding in its own commit, also one that is not from your change. Then check the commit order. Run the rest shard at Ready after static and quick (brief, Flow 6) → N/A — check history and local commands
- [x] Logic: At most 16 commits on the branch in all (brief, Flow) → N/A — inspect history
- [x] Logic: check the size of each file you change, and move a test to a file with room before you squeeze one. (brief, Flow) → N/A — count lines
- [x] Logic: Never pipe a test or a check through `tail` or `head`. Read failures from the top of the log. (brief, Commands) → N/A — run specified commands with time limits and logs
- [x] Logic: must print `order: None` (brief, Commands) → N/A — order check
- [x] Logic: Start a long command as a background run and wait for its end notice. Never end your turn while one of your runs is going. (brief, Commands) → N/A — collect exits
- [x] Logic: Stop only your own processes, by PID. (brief, Commands) → N/A — inspect actions
- [x] Logic: commit with the repo's set identity. No co-author line. (brief, Commands) → N/A — explicit paths, one ref per lookup, no destructive operations
- [x] Logic: Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path. (brief, Commands) → N/A — inspect actions
- [x] Logic: No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [x] Logic: No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same. Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). The coordinator times them. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [x] Logic: No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [x] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Use plain made-up names. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [x] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (brief, Ends) → N/A — inspect diff, call sites and hook results
- [x] Logic: The branch head and the commit count. (brief, Report) → N/A — include in handoff
- [x] Logic: For each issue: the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. (brief, Report) → N/A — include in handoff
- [x] Logic: For each issue: which stated faults are now gone and which stay open, in words that I can post on the issue. Say "partly fixed" where a part stays open. (brief, Report) → N/A — include in handoff
- [x] Logic: What the second reader found and what you changed for it. (brief, Report) → N/A — include in handoff
- [x] Logic: The static and quick results with exit codes and log paths, and the commit order line. (brief, Report) → N/A — include in handoff
- [x] Logic: Anything you dropped, with the reason. What you did not check. (brief, Report) → N/A — include in handoff
- [x] Logic: A production job on `pull_request` and on pushes to `main`, with `if: github.event_name == 'pull_request'` and a folded second line `|| github.ref == 'refs/heads/main'` (issue, A repair 1) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [x] Logic: list every caller of `release_hits`, the command that starts it, and whether that run can import `yaml` (brief 1) → N/A — source trace above and interpreter probe
- [x] Logic: A run with PyYAML judges the document that the loader returns. (brief 1) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [x] Logic: No file loads two times in one run. (brief 1) → `tests/test_production_conditions.py::test_deploy_rules_share_one_load_per_file`
- [x] Logic: A run without PyYAML keeps today's indent reader with no change of verdict. (brief 1) → `tests/test_production_conditions.py::test_production_reader_table` and compare each indent verdict to the original code
- [x] Logic: A file that the YAML library cannot load gets exactly what `develop` gives for it (the old reader on the raw text, and the staging load finding). (brief 1) → `tests/test_production_conditions.py::test_unreadable_file`
- [x] Logic: Parse the original file first. Put the branch name in after the parse, in the condition values only. (issue, What a fix needs) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [x] Logic: Parentheses and `&&` inside an arm keep today's meaning (brief 3) → `tests/test_production_conditions.py::test_production_arm_boundaries`
- [x] Logic: build CI texts from the product of trigger forms (block mapping, inline mapping, list, single word), condition forms (one line, folded `>`, literal `|`, plain continuation line, quoted) and arm sets (release push only; release or `develop`; a request event or release; default-branch name with `develop` as default) (brief 4) → `tests/test_production_conditions.py::test_production_reader_table`
- [x] Logic: For inputs in plain one-line block form with no top-level `||`, old and new are equal with no exception. (brief 4) → `tests/test_production_conditions.py::test_production_reader_table`
- [x] Logic: For each row the table computes the expected value by rule 1 or rule 2 from saved develop runs. (exit brief) → N/A — compare all rows against the saved output from 6da43067b329
- [x] Logic: Prove with `hook_work.py` that no hook count rises. (brief 5) → N/A — compare the pre-push entry against 6da43067b329
- [x] Logic: No change to the staging rule's verdicts: the staging tests pass unchanged. (brief 6) → `tests/test_release_shapes.py::test_a_gitlab_pages_job_is_a_job`, `tests/test_release_shapes.py::test_only_the_github_boolean_false_condition_is_a_job_that_never_runs` and the unchanged staging suite
- [x] Logic: No new check, option, dependency or module. (brief 6) → N/A — inspect the diff and sizes
- [x] Logic: If you see a form outside the six that passes wrongly, add a `Later` row with the exact text; do not build it unless the generated table of ruling 4 contains it. (brief 6) → N/A — inspect findings against the six forms and table
- [x] Logic: Every line that a fix prints has a test of its words. (brief, Ends) → `tests/test_production_conditions.py::test_unreadable_file`
- [x] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. (brief, Ends) → `tests/test_release_deploys.py::test_a_production_job_that_another_branch_starts_fails`
- [x] Logic: The smallest change at the owner of the fault. (brief, Ends) → N/A — inspect scope, comments, dead code, privacy, line counts and absence of suppressions
- [x] Logic: Repair each one, then write what it found on the `Reviewer:` line. Start no other subagent. (brief, Flow 1–2) → N/A — compare sources and plan before code
- [x] Logic: Run the plan check, then commit the plan alone as the first commit. (brief, Flow 3) → N/A — check stage and inspect history
- [x] Logic: the regression test is the prevention (brief, Flow 3) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [x] Logic: The three cases of the record are the red proof (exit brief) → `tests/test_production_conditions.py::test_inline_verdicts` and the red log
- [x] Logic: One issue, one test commit, one fix commit. (brief, Flow 4) → N/A — inspect history and run the order check
- [x] Logic: A failing assertion must not print a mapping built from the process environment: assert on the one value. (brief, Flow 4) → N/A — inspect tests and failing output
- [x] Logic: After each fix run only its focused tests (brief, Flow 5) → N/A — search callers and check test counts
- [x] Logic: When every issue is done, once: static, then quick (brief, Flow 6) → N/A — logs, exit codes, repair findings separately, then order
- [x] Logic: Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`. (brief, Flow 7) → N/A — hand off locally within 16 commits
- [x] Logic: The caller list of ruling 1. The six rows red and green. The generated table size, the count of rows where the two readers differ, and each such row. The load count per file. One paragraph that a coordinator can post on the issue. The `Later` rows word for word. (brief, Report items) → N/A — final response with evidence, changes, reader findings and gaps

- [x] Logic: One script runs old and new on each of the eleven inputs (repair 3) → N/A — compare both versions through release_hits and include the converse cases
- [x] Logic: a condition written as a folded or literal block scalar, or continued over lines, is judged as the same condition on one line (exit rule 2) → `tests/test_production_conditions.py::test_production_deploy_forms`
- [x] Logic: The reviewer’s inputs 1, 2 and 3 must then give exactly the result of `develop` (repair 4 ruling 1) → `tests/test_production_conditions.py::test_known_misses`
- [x] Logic: A form that the structure reader cannot read gets the verdict of `develop` for the raw text (repair 3) → `tests/test_production_conditions.py::test_unreadable_file`
- [x] Logic: The code of `develop` decides everything else, unchanged (repair 3) → `tests/test_production_conditions.py::test_review_families`
- [x] Logic: A generated set of inputs over the eleven families of round 2 and the five of round 1 (repair 3) → `tests/test_production_conditions.py::test_review_families`
- [x] Logic: The old tests of `tests/test_release_deploys.py` pass with their `origin/develop` expectations. (repair 3) → N/A — run the unchanged file and inspect its diff
- [x] Logic: keep a merge request finding only where the old judge gives a request finding for the same structure (repair 3) → `tests/test_production_conditions.py::test_review_families`
- [x] Logic: both production test files once more with `CI=true` (repair 3) → N/A — log CI tests, static, quick, rest, order and one hook comparison
- [x] Logic: the list of true new findings (exit brief) → N/A — list every difference from the original multiline input

## Baseline + execution

Result: Passed
Evidence: The Ready plan check passed on the new branch from 9485dbc94. The new production tests then gave 45 failures and 59 passes before the repair.
Execution: One builder, one independent source reader, then plan, failing cases, shared load and judge, focused tests and gates. Coordinator runs the remaining checks and review.

## Risks + recovery

Limits for follow-up

- GitHub and GitLab keep the raw result for `||`, including grouped and continued expressions. A second line adding `|| github.ref == 'refs/heads/develop'` after the main check, or `|| $CI_COMMIT_BRANCH == "develop"` after the main rule, can still pass.
- On main pushes and pull requests, `github.ref == 'refs/heads/main' || github.event_name == 'pull_request'` can hide the request, including inside parentheses. With the request first and the main check on the next line the raw reader still reports the request.
- With a pipeline admitting main and develop, `$CI_COMMIT_BRANCH == "main"` followed by `|| $CI_PIPELINE_SOURCE == "push"` can still hide a develop push.
- Both miss `[main, develop]` below GitHub `branches:` and `[push, pull_request]` below `on:`. Both report the starts when the list sits beside its key.
- Both miss `[{if: '$CI_COMMIT_BRANCH == "develop"'}]` beside or below GitLab `rules:`.
- Both miss `on: {push: {branches: [main, 1.10]}}` with `github.ref_name == '1.10'`, including when the branch is quoted. Both stay clear for the guard `github.ref_name == '1.1'`.
- Both miss `on: {push: {branches: [develop]}}` with or without the quoted default-branch guard and `on: {push: {branches: [main]}, pull_request: {}}`. The inline glob and ignore filters also retain their original verdicts.

Other inherited limits
- A skipped dependency with a hyphenated name can still hide a deploy guarded by `always() && needs.build-job.result == 'skipped'`.
- A skipped dependency can still hide `success() || needs.build.result == 'skipped'`.
- Neither reader models the target ref of a merged closed request, in inline or block form.
- The block reader can report a closed-action guard for an opened-only trigger. Inline requests with activity filters retain the raw verdict because the judge cannot interpret those filters.
- GitHub branch comparisons can still miss a case difference such as Release and release.
- The fallback in `github.ref_name == (vars.DEPLOY_BRANCH || 'develop')` can still be missed.
- An anchored GitLab `only: ['/^(main|develop)$/']` can still miss develop.

Keep the original verdict if the loader fails, including the staging load finding. Restoring inline structures produced false findings for a continued needs list, a chain of dependencies, a conditional environment and two inline templates.

## ux_reference

N/A — no visual surface changes.

## Verification

Result: Passed
Evidence: The coordinator's runs on the final code: 5 focused test files, 644 passed; the changed test file with `CI=true`, 121 passed; static 5, quick 7 and the rest shard 22 gates passed; the commit order check printed `order: None`; the red proof printed 1 `RED` line and `bad: 0`; the two changed hook files have 596 and 572 lines. Hook work, measured by the coordinator on the final code against the base: for all five hook entries, counts not above the base and the CPU difference inside the control band. Review by another model family: three rounds, then two closed checks. After the first closed check, the restore of inline structures left the branch. The record on the final code is clean. The three review cases gave nine false findings on 608d64dd9d0f. All 261 rows now match the saved runs of 6da43067b329. Rule 1 covers 217 rows including alternatives. Rule 2 covers 44 rows. Eight differ from the original multiline form.

The continued default-branch check adds develop findings for block, list and single-word triggers. The escaped double-quoted GitLab continuation also adds develop. Three folded GitLab rules lose broad push findings and one narrows to develop, exactly as on one line.

The environment and job conditions can name branches in opposite orders. Keep the order of the job condition, as the raw reader does.
E2E: N/A — the production rule maps CI text to local findings.
Real service: N/A — no outside call changes.
AI calls: N/A — no model calls in this rule.
Retro: Escaped bug #1644 belongs at the production rule's test gate. Add `tests/test_production_conditions.py::test_production_deploy_forms` before the fix and prove nearby valid cases in the table. The closed check → `tests/test_production_conditions.py::test_inline_verdicts`. Alternative limits → `tests/test_production_conditions.py::test_known_misses`.
Delivery target: Merge
Delivery: Pending — coordinator owns review, CI and merge.
