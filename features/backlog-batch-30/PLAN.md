# Batch 30. Reuse checks only for the tested tree and history

Status: Ready

## Outcome + scope

Keep valid tree reuse on pushes and releases. Check the release history even if its tree passed.
Journeys: N/A — only CI job selection changes.

## Sources + coverage

Sources: issue #1639, read in full; issue #1640, read in full; builder brief of 21 Dec 2026, read in full; coordinator correction of 21 Dec 2026, read in full.
Reviewer: One isolated reader found missing caller evidence, separate forms, proof of fallback, reporting, command and process rows. It found no wrong status. Added those rows and limited the containment rule to the two source statuses. The authority quote comes from AGENTS.md and live verification from HE-REAL-SERVICE-RUN.
Deliverables: None

- #1639, problem 1: In scope — the head contains the previous base
- #1639, reproduction: In scope — a comparison whose status is `diverged`, with the base tree equal to the merge-base tree, and a pull request whose newest check run is older than the newest base commit
- #1639, brief 1: In scope — accept only when the tree of that base equals the tree of the previous base
- #1639, brief 1: In scope — When the fact is missing or cannot be read, do not accept
- #1639, brief 1, request identity: In scope — a host fact shows that the tree they ran on equals the merged tree
- Correction, keep the release push arm (#1662). At the base, `.hooks/ci_usage.py:665` calls line 373, which calls `covering_revision`. Line 352 alone calls `_pull_request_head`. `.hooks/reuse_evidence.py:288` and `:348` call `covering_revision` without a base. `tests/test_ci_usage.py:546` and `tests/test_reuse_evidence.py:271` need the arm: In scope — find every caller of `_pull_request_head` and every test that needs the second arm
- #1640, suggestion 1: In scope — the secret scan of the history and the commit message check
- #1640, problem: In scope — a secret that one commit adds and a later commit removes
- #1640, problem: In scope — commit message text that a rule refuses
- #1640, suggestion 2: In scope — a push run of the base branch in the release range failed or was cancelled and no later full run covers its tree
- #1640, problem 1: In scope — A direct push whose run fails.
- #1640, problem 2: In scope — A request merged while its checks are red
- #1640, problem 2: In scope — merged outside `ship` when it is behind its base
- #1640, problem 3: In scope — Two quick pushes.
- #1640, problem and suggestion 2: In scope — a fault in a group that no later request changes
- #1640, problem: In scope — a fault followed by a docs-only merge
- #1640, suggestion 2: In scope — Then the full check runs.
- Brief: In scope — Count the host calls that each fix adds on the normal path (a task request that is up to date) and give the number
- Brief: In scope — Record the proof (test name or code line) in your report
- Brief: In scope — Name the tests that prove the old stops still stop.
- Brief: In scope — if you add one, the plan has a row that says why.
- Brief: In scope — Change it only if a red test shows that it can.
- Brief: In scope — copy it there as `builder-brief.md` before you start the reader of step 2.
- Brief: In scope — Read `AGENTS.md`, `AGENTS.override.md` and `.agents/skills/he/SKILL.md` in the worktree. Follow `he-plan` (compact plan) and `he-build`.
- Brief: In scope — If the skill asks for more than a test, name what it asks in your report and do not build it.
- Brief: In scope — One issue, one test commit, one fix commit.
- Brief: In scope — the test files that call the changed function, found by `command grep -rn "<function name>" tests/`
- Brief: In scope — use `python3`
- Brief: In scope — with the output written to a log file.
- Brief: In scope — Read failures from the top of the log.
- Brief: In scope — limit 1,800 s
- Brief: In scope — must print `order: None`
- Brief: In scope — A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings.
- Brief: In scope — Start a long command as a background run and wait for its end notice.
- Brief: In scope — Never `pkill` or `pgrep -f` by command text
- Brief: In scope — Never `git add -A`, `git add .`, `git commit -a`, `git reset --hard`, `git checkout <path>`, `git restore`, `git clean` or `git stash drop`.
- Brief: In scope — in your final message (no report file that I must fetch)
- Brief: In scope — Say "partly fixed" where a part stays open.
- Brief, both: In scope — the aim is zero added calls there
- Brief, both: In scope — the safe error is "run the work"
- Brief, command: In scope — Read it and say in your report whether either fault can reach it.
- Brief, both: In scope — If a red test cannot be made for an issue because the fault is already gone, do not change code for it.
- Brief, ends: In scope — The smallest change at the owner of the fault.
- Brief, ends: In scope — No new module unless a file would pass 1,000 lines
- Brief, ends: In scope — No new check, no new option, no new dependency.
- Brief, ends: In scope — No check becomes weaker.
- Brief, ends: In scope — No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- Brief, ends: In scope — No hook becomes slower.
- Brief, ends: In scope — Added work is allowed only when it is the fix itself and runs only in the fixed case
- Brief, ends: In scope — Every line that a fix prints has a test of its words.
- Brief, ends: In scope — list the forms and give each a test row or a row that says it is open.
- Brief, ends: In scope — No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.
- Brief, ends: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- Brief, ends: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief, where: In scope — Work only there.
- Brief, where: In scope — Read each issue in full before its fix. Do not call `gh` for them.
- Brief, where: In scope — Keep it current after each issue.
- Brief, flow 1: In scope — One coverage row for each thing that a source asks for, with the acceptance words copied from the source, not rewritten.
- Brief, flow 2: In scope — Second reader, before the first code commit.
- Brief, flow 2: In scope — Repair each one, then write what it found on the `Reviewer:` line. Start no other subagent.
- Brief, flow 3: In scope — Run the plan check, then commit the plan alone as the first commit.
- Brief, flow 3: In scope — the regression test is the prevention. Write no new rule text and build no new check for it.
- Brief, flow 4: In scope — a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green.
- Brief, flow 4: In scope — assert on the one value.
- Brief, flow 5: In scope — After each fix run only its focused tests
- Brief, flow 5: In scope — Guard an empty list: never run `pytest` with no file argument.
- Brief, flow 6: In scope — When every issue is done, once: static, then quick
- Brief, flow 6: In scope — Repair every finding in its own commit, also one that is not from your change.
- Brief, flow 6: In scope — Then check the commit order. Then run the rest shard one time
- Brief, flow 6: In scope — run each changed test file one time with `CI=true`
- Brief, flow 7: In scope — Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch.
- Brief, flow 7: In scope — leave `Status: Ready`.
- Brief, flow: In scope — at most 30 commits on the branch.
- Brief, flow: In scope — check the size of each file you change, and move a test to a file with room before you squeeze one.
- Brief, commands: In scope — Never pipe a test or a check through `tail` or `head`.
- Brief, commands: In scope — Never end your turn while one of your runs is going.
- Brief, commands: In scope — Stop only your own processes, by PID.
- Brief, commands: In scope — commit with the repo's set identity. No co-author line.
- Brief, commands: In scope — One ref for each `git rev-parse`.
- Brief, commands: In scope — Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path.
- Brief, report: In scope — The branch head and the commit count.
- Brief, report: In scope — the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path.
- Brief, report: In scope — which stated faults are now gone and which stay open, in words that I can post on the issue.
- Brief, report: In scope — What the second reader found and what you changed for it.
- Brief, report: In scope — The static and quick results with exit codes and log paths, and the commit order line.
- Brief, report: In scope — Anything you dropped, with the reason. What you did not check.
- #1640 suggestion 3: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "Suggestion 3 (`cancel-in-progress: false`) is not built: it adds runs, and with suggestion 2 a cancelled range already forces the full check."
- Hook timing: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."
- Delivery: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."

## Repository context

Owners: At the branch point, `.hooks/ci_usage.py:352` is the sole caller of `_pull_request_head`. Lines 665 and 373 reach it on a push through `covering_revision`. A real release merge (#1662) has a previous base outside the head, with the same tree as the merge base. Two tests use this arm, `tests/test_ci_usage.py:546` and `tests/test_reuse_evidence.py:271`. The job command calls `covering_revision` at `.hooks/reuse_evidence.py:288` and `:348` with no base. It refuses request runs and checks the push job itself.
Same cause: #1617 left the existing proof unchanged. Searched covering callers, delivery-only reuse, job evidence, impact and check. Only the push proof uses the equal-base exception. Both impact and check can skip the release history.
Single source: Keep host proof in `.hooks/ci_usage.py`, check selection in `.hooks/shipping.py` and reuse the history and attribution owners in `.hooks/gitleaks_scan.py` and `.hooks/commit_attribution.py`. Searched hooks and workflows for other copies. The release proof follows the previous push in each host check suite. The impact and check paths share its result through the existing per-command references.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous local implementation and commits under the builder brief. The coordinator owns review and delivery.

## Acceptance + steps

- [ ] #1639, problem 1, the head contains the previous base → `tests/test_ci_usage.py::test_push_reuses_passed_pull_request_tree` ahead and identical keep reuse.
- [ ] #1639, reproduction, a comparison whose status is `diverged`, with the base tree equal to the merge-base tree, and a pull request whose newest check run is older than the newest base commit → `tests/test_ci_usage.py::test_reverted_base_invalidates_the_pass` refuses the old pass.
- [ ] Regression: #1639, a base revert invalidates checks that ran on a different tree → `tests/test_ci_usage.py::test_reverted_base_invalidates_the_pass`. Fixed files `.hooks/ci_usage.py` and `.hooks/shipping.py`.
- [ ] #1639, brief 1, accept only when the tree of that base equals the tree of the previous base → `tests/test_ci_usage.py::test_a_push_reuses_a_pr_head_that_starts_from_the_files_of_a_merged_base` the release merge keeps its pass only with host proof, including a different commit with the same tree.
- [ ] #1639, brief 1, When the fact is missing or cannot be read, do not accept → `tests/test_ci_usage.py::test_diverged_push_needs_the_checked_base` missing or ambiguous evidence runs the work.
- [ ] #1639, brief 1, a host fact shows that the tree they ran on equals the merged tree → `tests/test_reuse_evidence.py::test_a_diverged_base_requires_the_same_request` refuse a changed target and a different source repository.
- [ ] Correction, 21 Dec 2026, find every caller of `_pull_request_head` and every test that needs the second arm → `tests/test_reuse_evidence.py::test_a_base_push_is_covered_by_its_merged_request_head` keep the arm for the release push and distinguish the job command. See Owners for callers and both tests.
- [ ] Regression: #1640, suggestion 1, the secret scan of the history and the commit message check → `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` a clean tip still checks the whole range, with no tests. Fixed files `.hooks/ci_usage.py`, `.hooks/ci_jobs.py` and `.hooks/gate_runner.py`.
- [ ] #1640, problem, a secret that one commit adds and a later commit removes → `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` the scan sees both commits and can fail the job.
- [ ] #1640, problem, commit message text that a rule refuses → `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` the earlier message still fails the job.
- [ ] Regression: #1640, suggestion 2, a push run of the base branch in the release range failed or was cancelled and no later full run covers its tree → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes[failure]` a green tip cannot hide an uncovered push. Fixed file `.hooks/ci_usage.py`.
- [ ] #1640, problem 1, A direct push whose run fails. → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` the release proof refuses.
- [ ] #1640, problem 2, A request merged while its checks are red → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` refuse a failed merge.
- [ ] #1640, problem 2, merged outside `ship` when it is behind its base → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` a failed merged push cannot be skipped.
- [ ] #1640, problem 3, Two quick pushes. → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` a cancelled first push refuses reuse.
- [ ] #1640, problem and suggestion 2, a fault in a group that no later request changes → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` refuse reuse.
- [ ] #1640, problem, a fault followed by a docs-only merge → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` Then the full check runs.
- [ ] #1640 suggestion 2, Then the full check runs. → `tests/test_ci_reuse_delivery.py::test_uncovered_release_runs_checks` reaches the normal gates.
- [ ] Brief, Count the host calls that each fix adds on the normal path (a task request that is up to date) and give the number → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Record the proof (test name or code line) in your report → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Name the tests that prove the old stops still stop. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, if you add one, the plan has a row that says why. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Change it only if a red test shows that it can. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, copy it there as `builder-brief.md` before you start the reader of step 2. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Read `AGENTS.md`, `AGENTS.override.md` and `.agents/skills/he/SKILL.md` in the worktree. Follow `he-plan` (compact plan) and `he-build`. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, If the skill asks for more than a test, name what it asks in your report and do not build it. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, One issue, one test commit, one fix commit. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, the test files that call the changed function, found by `command grep -rn "<function name>" tests/` → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, use `python3` → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, with the output written to a log file. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Read failures from the top of the log. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, limit 1,800 s → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, must print `order: None` → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Start a long command as a background run and wait for its end notice. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Never `pkill` or `pgrep -f` by command text → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Never `git add -A`, `git add .`, `git commit -a`, `git reset --hard`, `git checkout <path>`, `git restore`, `git clean` or `git stash drop`. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, in your final message (no report file that I must fetch) → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, Say "partly fixed" where a part stays open. → N/A — verify against the command log, commits, plan and final response.
- [ ] Brief, both, the aim is zero added calls there → `tests/test_ci_usage.py::test_an_ordinary_pr_prints_nothing_and_asks_nothing` count each change on a current task request.
- [ ] Brief, both, the safe error is "run the work" → `tests/test_ci_usage.py::test_push_runs_checks_when_pull_request_proof_is_missing` preserve stops, also tests/test_ci_usage.py::test_a_release_pr_runs_the_checks_when_no_pass_covers_it.
- [ ] Brief, command, Read it and say in your report whether either fault can reach it. → `tests/test_reuse_evidence.py::test_a_base_push_is_covered_by_its_merged_request_head` trace selected job evidence and change it only on a red test.
- [ ] Brief, both, If a red test cannot be made for an issue because the fault is already gone, do not change code for it. → N/A — inspect command logs, file scope and handover against the brief.
- [ ] Brief, ends, The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines No new check, no new option, no new dependency. No check becomes weaker. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case Every line that a fix prints has a test of its words. list the forms and give each a test row or a row that says it is open. No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Remove dead old code only in the functions you touch, and only with proof that nothing calls it. → N/A — inspect the diff, caller trace, refusal assertions, line counts and hook paths.
- [ ] Brief, where, Work only there. Read each issue in full before its fix. Do not call `gh` for them. Keep it current after each issue. → N/A — inspect command logs, file scope and handover against the brief.
- [ ] Brief, flow 1, One coverage row for each thing that a source asks for, with the acceptance words copied from the source, not rewritten. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow 2, Second reader, before the first code commit. Repair each one, then write what it found on the `Reviewer:` line. Start no other subagent. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow 3, Run the plan check, then commit the plan alone as the first commit. the regression test is the prevention. Write no new rule text and build no new check for it. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow 4, a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. assert on the one value. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow 5, After each fix run only its focused tests Guard an empty list: never run `pytest` with no file argument. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow 6, When every issue is done, once: static, then quick Repair every finding in its own commit, also one that is not from your change. Then check the commit order. Then run the rest shard one time run each changed test file one time with `CI=true` → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow 7, Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. leave `Status: Ready`. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, flow, at most 30 commits on the branch. check the size of each file you change, and move a test to a file with room before you squeeze one. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [ ] Brief, commands, Never pipe a test or a check through `tail` or `head`. Never end your turn while one of your runs is going. Stop only your own processes, by PID. commit with the repo's set identity. No co-author line. One ref for each `git rev-parse`. Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path. → N/A — inspect command logs, file scope and handover against the brief.
- [ ] Brief, report, The branch head and the commit count. the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. which stated faults are now gone and which stay open, in words that I can post on the issue. What the second reader found and what you changed for it. The static and quick results with exit codes and log paths, and the commit order line. Anything you dropped, with the reason. What you did not check. → N/A — inspect the final response against the logs and diff.

## Baseline + execution

Result: Passed
Evidence: At `dde2a93a9`, focused pytest on test_ci_usage, test_ci_reuse_delivery and test_reuse_evidence passed 210 cases.
Execution: One builder, one isolated reasoning reader of copied sources and plan. Start with #1639, then #1640. Use the assigned base, locked heavy runs, unique scratch folders and stubbed host replies. The coordinator owns hook timing and review. Use the prescribed tool path, 1200 seconds for focused tests and 1800 for gates. Machine instructions allow bounded foreground commands and require the fixed branch point.

## Risks + recovery

Missing host facts cost another run. Refuse reuse when the evidence is incomplete. Do not use commit dates as host evidence.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: #1639 failed first on the reverted base. The focused CI usage, delivery reuse and job evidence tests now pass 220 cases. The ordinary request makes no host calls and a contained push makes four. #1640 failed first on a green tip after a failed push and on skipped history. All 24 release cases passed. All three changed test files passed 244 cases with CI set. A current task request still asks nothing. After the request identity repair the two affected files passed 202 cases with CI set.
E2E: N/A — no interactive journey, exercise CI decisions with local Git and stubbed host replies.
Real service: Required — GitHub Actions: compare the changed host reads with real branch and workflow records before completion.
AI calls: N/A — no model calls in CI proof.
Retro: #1639 escaped the test gate. Kept tests/test_ci_usage.py::test_reverted_base_invalidates_the_pass and its equal-tree neighbor. The reader corrections are covered by the plan review. #1640 escaped the same gate. Kept tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes and tests/test_ci_reuse_delivery.py::test_proven_release_checks_history. The fallback test now runs a gate. The existing lint, type and plan checks caught local edits. The review found that changing a request target or using a run from another repository could break the host proof. Both failed first in the diverged push test. Kept them in tests/test_reuse_evidence.py::test_a_diverged_base_requires_the_same_request to stay within the file limit.
Delivery target: Merge
Delivery: Pending — required remote proof.
