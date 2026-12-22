# Batch 30. Reuse checks only for the tested tree and history

Status: Complete

## Outcome + scope

Keep valid tree reuse on pushes and releases. Check the release history even if its tree passed.
Journeys: N/A — only CI job selection changes.

## Sources + coverage

Sources: issue #1639, read in full; issue #1640, read in full; builder brief of 21 Dec 2026, read in full; coordinator correction of 21 Dec 2026, read in full; the review record and the reviewer's report of round 1 (7 findings), read in full; repair 1 brief of 21 Dec 2026, read in full; the coordinator's ruling of 21 Dec 2026 that changes point 2 of ruling A, read in full; repair 2 brief (ruling D) and the report of the comparison with real host records, read in full.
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
- #1640, suggestion 2, a push run of the base branch in the release range failed or was cancelled and no later full run covers its tree: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Superseded. Coordinator ruling, 21 Dec 2026, repair 1 brief, ruling B: "`_release_pushes` refuses the release proof when a push in the range has no passed run of its own."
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
- Brief, One issue, one test commit, one fix commit: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Superseded. Coordinator ruling, 21 Dec 2026, repair 1 brief, proof: "Red test before each fix, in its own commit before the fix commit."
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
- Brief, flow 7: In scope — Stop and report. Do not push. Do not open a pull request.
- Brief, flow 7, Do not run `challenge` on your own branch: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Superseded. Coordinator ruling, 21 Dec 2026, repair 1 brief, where: "Run `python3 .hooks/hard-eng.py challenge` once at the start, read the repair rules that it prints, and follow them."
- Brief, flow 7, leave `Status: Ready`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Superseded. Coordinator ruling, 21 Dec 2026, last jobs: "`Status: Ready` becomes `Status: Complete`."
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
- Repair 1 brief, ruling A: In scope — In `_pull_request_head` the second arm (comparison `diverged`, tree of the previous base equal to the tree of the merge base) gives a proof only when the base branch did not change from before the request opened until the merge push.
- Repair 1 brief, ruling A, point 1: In scope — The branch activity reply is a list and each entry has the base ref.
- Repair 1 brief, ruling A, point 2, Entry 0 has `before` equal to the previous base and `after` equal to the pushed revision: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Superseded. Coordinator ruling, 21 Dec 2026, answer to the question on point 2: "entry 0 has `before` equal to the previous base, `after` equal to the pushed revision, and a time that is not before the request's `created_at`."
- Coordinator ruling, 21 Dec 2026, ruling A, point 2 changed: In scope — entry 0 has `before` equal to the previous base, `after` equal to the pushed revision, and a time that is not before the request's `created_at`. An entry 0 with no time or an unreadable time gives no proof.
- Repair 1 brief, ruling A, point 3: In scope — Entry 1 exists, has `after` equal to the previous base, and its time is before the request's `created_at`.
- Repair 1 brief, ruling A, point 4: In scope — Exactly one merged request of this branch lists the pushed commit.
- Repair 1 brief, ruling A, point 5: In scope — `_single_request` holds, as now.
- Repair 1 brief, ruling A, point 6: In scope — The allowed check suites are those of runs with event `pull_request`, the head commit, the head branch, the head repository, `created_at` not before the request opened, and both `created_at` and `run_started_at` before the merge.
- Repair 1 brief, ruling A, point 6, names: In scope — Compare repository names through `_repo` on both sides, so letter case does not matter. A run with no head repository is skipped; it is not an error.
- Repair 1 brief, ruling A, known loss: In scope — when the base gets a commit with an equal tree while the request is open, the checks run.
- Repair 1 brief, ruling B: In scope — `_release_pushes` refuses the release proof when a push in the range has no passed run of its own.
- Repair 1 brief, ruling B, point 1: In scope — At least one run exists with event `push`, this branch, this commit, and the workflow file that is running now.
- Repair 1 brief, ruling B, point 1, other files: In scope — Runs of other workflow files do not count and do not refuse.
- Repair 1 brief, ruling B, point 2: In scope — Each such run is `completed` with conclusion `success`.
- Repair 1 brief, ruling B, point 3: In scope — The `before` of the push comes from the check suite of such a run, and that suite has `after` equal to the commit and the branch.
- Repair 1 brief, ruling B, text: In scope — The refusal text for a run that did not pass becomes: `push run <id> ended <conclusion>`.
- Repair 1 brief, ruling C: In scope — Decline them, each with one `Review declined` line in the form that `challenge` prints.
- Repair 1 brief, proof: In scope — the contained arm (`ahead`, `identical`) and the release proof of a range with only passed pushes give the same result as on `4975f45be`.
- Repair 1 brief, proof, host calls: In scope — ordinary task request, contained push, equal-tree push, release with 3 pushes. The first two must not rise.
- Repair 2 brief, ruling D, table row 1: In scope — A is none, N is any: no proof; the words "PR checks do not prove the previous base tree"
- Repair 2 brief, ruling D, table row 2: In scope — A passed, N is the same run as A: holds
- Repair 2 brief, ruling D, table row 3: In scope — A passed, N is another run, newer, passed: holds
- Repair 2 brief, ruling D, table row 4: In scope — A passed, N is another run, newer, failed, truncated or not completed: no proof, with the words that the head prints now for that state of a check
- Repair 2 brief, ruling D, table row 5: In scope — A failed, truncated or not completed, N is any: no proof, with the words that the head prints now for that state
- Repair 2 brief, ruling D, names: In scope — A = the newest candidate of that name whose suite is in the allowed suites of ruling A point 6. N = the newest candidate of that name in any suite.
- Repair 2 brief, ruling D, all names: In scope — The proof needs every required name to hold.
- #1640 suggestion 3: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "Suggestion 3 (`cancel-in-progress: false`) is not built: it adds runs, and with suggestion 2 a cancelled range already forces the full check."
- Hook timing: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."
- Delivery: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."

## Repository context

Owners: At the branch point, `.hooks/ci_usage.py:352` is the sole caller of `_pull_request_head`. Lines 665 and 373 reach it on a push through `covering_revision`. A real release merge (#1662) has a previous base outside the head, with the same tree as the merge base. By the real records, the equal-tree arm is the arm of a release push. The landings on the task branch take the contained arm, so point 3 of ruling A costs no landing there. Two tests use this arm, `tests/test_ci_usage.py:546` and `tests/test_reuse_evidence.py:271`. The job command calls `covering_revision` at `.hooks/reuse_evidence.py:288` and `:348` with no base. It refuses request runs and checks the push job itself.
Same cause: #1617 left the existing proof unchanged. Searched covering callers, delivery-only reuse, job evidence, impact and check. Only the push proof uses the equal-base exception. Both impact and check can skip the release history.
Single source: Keep host proof in `.hooks/ci_usage.py`, check selection in `.hooks/shipping.py` and reuse the history and attribution owners in `.hooks/gitleaks_scan.py` and `.hooks/commit_attribution.py`. Searched hooks and workflows for other copies. The release proof follows the previous push in each host check suite. The impact and check paths share its result through the existing per-command references.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous local implementation and commits under the builder brief. The coordinator owns review and delivery.

Review declined: .hooks/ci_usage.py:436 a `compare` reply for another base commit, a tree that is not a commit ID, or a merged request of another repository :: the call names the one object in its address, and the host answers for that object; the other readers take such replies the same way: `.hooks/shipping.py:861` reads the `compare` reply of `_compare` without a look at its commits, and `.hooks/shipping.py:601` (`_push_runs`) reads the runs of one repository and one commit and compares only the branch. The other part of this finding, two merged requests with one head commit, is fixed by point 4 of ruling A.

Review declined: .hooks/ci_usage.py:274 a `git/commits/<commit>` reply for another commit :: the call names the one object in its address, and the host answers for that object; the other readers take such replies the same way: `.hooks/shipping.py:861` reads the `compare` reply of `_compare` without a look at its commits, and `.hooks/shipping.py:601` (`_push_runs`) reads the runs of one repository and one commit and compares only the branch.

Review declined: .hooks/ci_usage.py:309 a request whose `label` names another branch than its own `ref` :: the call names the one object in its address, and the host answers for that object; the other readers take such replies the same way: `.hooks/shipping.py:861` reads the `compare` reply of `_compare` without a look at its commits, and `.hooks/shipping.py:601` (`_push_runs`) reads the runs of one repository and one commit and compares only the branch. The label and the ref come from one reply about one request.

Review declined: .hooks/ci_usage.py:338 a workflow run of another repository in the reply for this repository :: the call names the one object in its address, and the host answers for that object; the other readers take such replies the same way: `.hooks/shipping.py:861` reads the `compare` reply of `_compare` without a look at its commits, and `.hooks/shipping.py:601` (`_push_runs`) reads the runs of one repository and one commit and compares only the branch. The other finding on this line, the names with uppercase letters and the deleted fork, is fixed by point 6 of ruling A.

Review declined: .hooks/ci_usage.py:585 push runs and check suites of another repository or another commit in the reply for this one :: the call names the one object in its address, and the host answers for that object; the other readers take such replies the same way: `.hooks/shipping.py:861` reads the `compare` reply of `_compare` without a look at its commits, and `.hooks/shipping.py:601` (`_push_runs`) reads the runs of one repository and one commit and compares only the branch. The other parts of this finding, a push with only another workflow file and a newer run of another file that jumps over a failed push, are fixed by ruling B.

## Acceptance + steps

- [x] #1639, problem 1, the head contains the previous base → `tests/test_ci_usage.py::test_push_reuses_passed_pull_request_tree` ahead and identical keep reuse.
- [x] #1639, reproduction, a comparison whose status is `diverged`, with the base tree equal to the merge-base tree, and a pull request whose newest check run is older than the newest base commit → `tests/test_ci_usage.py::test_reverted_base_invalidates_the_pass` refuses the old pass.
- [x] Regression: #1639, a base revert invalidates checks that ran on a different tree → `tests/test_ci_usage.py::test_reverted_base_invalidates_the_pass`. Fixed files `.hooks/ci_usage.py` and `.hooks/shipping.py`.
- [x] #1639, brief 1, accept only when the tree of that base equals the tree of the previous base → `tests/test_ci_usage.py::test_a_push_reuses_a_pr_head_that_starts_from_the_files_of_a_merged_base` the release merge keeps its pass when the base did not move while the request was open; a different commit with the same tree runs the checks.
- [x] #1639, brief 1, When the fact is missing or cannot be read, do not accept → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` missing or ambiguous evidence runs the work.
- [x] #1639, brief 1, a host fact shows that the tree they ran on equals the merged tree → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` refuse a changed target and a different source repository.
- [x] Correction, 21 Dec 2026, find every caller of `_pull_request_head` and every test that needs the second arm → `tests/test_reuse_evidence.py::test_a_base_push_is_covered_by_its_merged_request_head` keep the arm for the release push and distinguish the job command. See Owners for callers and both tests.
- [x] Regression: #1640, suggestion 1, the secret scan of the history and the commit message check → `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` a clean tip still checks the whole range, with no tests. Fixed files `.hooks/ci_usage.py`, `.hooks/ci_jobs.py` and `.hooks/gate_runner.py`.
- [x] #1640, problem, a secret that one commit adds and a later commit removes → `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` the scan sees both commits and can fail the job.
- [x] #1640, problem, commit message text that a rule refuses → `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` the earlier message still fails the job.
- [x] Regression: #1640, suggestion 2, a push run of the base branch in the release range failed or was cancelled, and a later push does not repair it (ruling B) → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes[failure]` a green tip cannot hide an uncovered push. Fixed file `.hooks/ci_usage.py`.
- [x] #1640, problem 1, A direct push whose run fails. → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` the release proof refuses.
- [x] #1640, problem 2, A request merged while its checks are red → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` refuse a failed merge.
- [x] #1640, problem 2, merged outside `ship` when it is behind its base → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` a failed merged push cannot be skipped.
- [x] #1640, problem 3, Two quick pushes. → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` a cancelled first push refuses reuse.
- [x] #1640, problem and suggestion 2, a fault in a group that no later request changes → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` refuse reuse.
- [x] #1640, problem, a fault followed by a docs-only merge → `tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes` Then the full check runs.
- [x] #1640 suggestion 2, Then the full check runs. → `tests/test_ci_reuse_delivery.py::test_uncovered_release_runs_checks` reaches the normal gates.
- [x] Repair 1 brief, ruling A, In `_pull_request_head` the second arm (comparison `diverged`, tree of the previous base equal to the tree of the merge base) gives a proof only when the base branch did not change from before the request opened until the merge push. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` one row where all six points hold gives the proof, also for a rerun with `run_started_at` before the merge.
- [x] Repair 1 brief, ruling A, point 1, The branch activity reply is a list and each entry has the base ref. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` each way to break it gives no proof.
- [x] Coordinator ruling, 21 Dec 2026, ruling A, point 2 changed, entry 0 has `before` equal to the previous base, `after` equal to the pushed revision, and a time that is not before the request's `created_at`. An entry 0 with no time or an unreadable time gives no proof. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` a time before the opening, an absent time and an unreadable time give no proof; finding 2, probe b.
- [x] Repair 1 brief, ruling A, point 3, Entry 1 exists, has `after` equal to the previous base, and its time is before the request's `created_at`. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` each way to break it gives no proof.
- [x] Repair 1 brief, ruling A, point 4, Exactly one merged request of this branch lists the pushed commit. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` each way to break it gives no proof.
- [x] Repair 1 brief, ruling A, point 5, `_single_request` holds, as now. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` each way to break it gives no proof.
- [x] Repair 1 brief, ruling A, point 6, The allowed check suites are those of runs with event `pull_request`, the head commit, the head branch, the head repository, `created_at` not before the request opened, and both `created_at` and `run_started_at` before the merge. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` each other value, each absent field and each time on the wrong side gives no proof, also a rerun with `run_started_at` after the merge.
- [x] Repair 1 brief, ruling A, point 6, names, Compare repository names through `_repo` on both sides, so letter case does not matter. A run with no head repository is skipped; it is not an error. → `tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move` uppercase letters and a run of a deleted fork beside the right run keep the proof.
- [x] Repair 1 brief, ruling A, known loss, when the base gets a commit with an equal tree while the request is open, the checks run. → `tests/test_ci_usage.py::test_a_push_reuses_a_pr_head_that_starts_from_the_files_of_a_merged_base` expects no proof.
- [x] Repair 1 brief, ruling B, `_release_pushes` refuses the release proof when a push in the range has no passed run of its own. → `tests/test_ci_reuse_delivery.py::test_each_release_push_needs_its_own_pass` also refuses a later push with an equal tree after a failed push.
- [x] Repair 1 brief, ruling B, point 1, At least one run exists with event `push`, this branch, this commit, and the workflow file that is running now. → `tests/test_ci_reuse_delivery.py::test_each_release_push_needs_its_own_pass` each way to break it gives no proof.
- [x] Repair 1 brief, ruling B, point 1, other files, Runs of other workflow files do not count and do not refuse. → `tests/test_ci_reuse_delivery.py::test_each_release_push_needs_its_own_pass` each way to break it gives no proof.
- [x] Repair 1 brief, ruling B, point 2, Each such run is `completed` with conclusion `success`. → `tests/test_ci_reuse_delivery.py::test_each_release_push_needs_its_own_pass` conclusions `success`, `failure`, `cancelled`, `skipped`, `timed_out` and a run that is not completed, each at the release head and at a middle push; a rerun shown as `run_attempt` 2 with `success` keeps the proof.
- [x] Repair 1 brief, ruling B, point 3, The `before` of the push comes from the check suite of such a run, and that suite has `after` equal to the commit and the branch. → `tests/test_ci_reuse_delivery.py::test_each_release_push_needs_its_own_pass` each way to break it gives no proof.
- [x] Repair 1 brief, ruling B, text, The refusal text for a run that did not pass becomes: `push run <id> ended <conclusion>`. → `tests/test_ci_reuse_delivery.py::test_each_release_push_needs_its_own_pass` tests the words.
- [x] Repair 1 brief, ruling C, Decline them, each with one `Review declined` line in the form that `challenge` prints. → N/A — the plan check reads the `Review declined` lines below.
- [x] Repair 1 brief, proof, the contained arm (`ahead`, `identical`) and the release proof of a range with only passed pushes give the same result as on `4975f45be`. → `tests/test_ci_usage.py::test_push_reuses_passed_pull_request_tree` and `tests/test_ci_reuse_delivery.py::test_proven_release_checks_history` keep both.
- [x] Repair 1 brief, proof, host calls, ordinary task request, contained push, equal-tree push, release with 3 pushes. The first two must not rise. → N/A — one counting script against the base and the head with a stubbed host; the counts are in Verification.
- [x] Logic: Repair 2 brief, ruling D, table row 1, A is none, N is any: no proof; the words "PR checks do not prove the previous base tree" → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_asks_two_questions_for_each_check`
- [x] Logic: Repair 2 brief, ruling D, table row 2, A passed, N is the same run as A: holds → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_asks_two_questions_for_each_check`
- [x] Logic: Repair 2 brief, ruling D, table row 3, A passed, N is another run, newer, passed: holds → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_asks_two_questions_for_each_check`
- [x] Logic: Repair 2 brief, ruling D, table row 4, A passed, N is another run, newer, failed, truncated or not completed: no proof, with the words that the head prints now for that state of a check → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_asks_two_questions_for_each_check`
- [x] Logic: Repair 2 brief, ruling D, table row 5, A failed, truncated or not completed, N is any: no proof, with the words that the head prints now for that state → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_asks_two_questions_for_each_check`
- [x] Logic: Repair 2 brief, ruling D, names, A = the newest candidate of that name whose suite is in the allowed suites of ruling A point 6. N = the newest candidate of that name in any suite. → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_asks_two_questions_for_each_check`
- [x] Logic: Repair 2 brief, ruling D, all names, The proof needs every required name to hold. → `tests/test_reuse_evidence.py::test_the_equal_tree_arm_needs_every_required_check`
- [x] Brief, Count the host calls that each fix adds on the normal path (a task request that is up to date) and give the number → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Record the proof (test name or code line) in your report → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Name the tests that prove the old stops still stop. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, if you add one, the plan has a row that says why. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Change it only if a red test shows that it can. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, copy it there as `builder-brief.md` before you start the reader of step 2. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Read `AGENTS.md`, `AGENTS.override.md` and `.agents/skills/he/SKILL.md` in the worktree. Follow `he-plan` (compact plan) and `he-build`. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, If the skill asks for more than a test, name what it asks in your report and do not build it. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, the test files that call the changed function, found by `command grep -rn "<function name>" tests/` → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, use `python3` → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, with the output written to a log file. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Read failures from the top of the log. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, limit 1,800 s → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, must print `order: None` → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Start a long command as a background run and wait for its end notice. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Never `pkill` or `pgrep -f` by command text → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Never `git add -A`, `git add .`, `git commit -a`, `git reset --hard`, `git checkout <path>`, `git restore`, `git clean` or `git stash drop`. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, in your final message (no report file that I must fetch) → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, Say "partly fixed" where a part stays open. → N/A — verify against the command log, commits, plan and final response.
- [x] Brief, both, the aim is zero added calls there → `tests/test_ci_usage.py::test_an_ordinary_pr_prints_nothing_and_asks_nothing` count each change on a current task request.
- [x] Brief, both, the safe error is "run the work" → `tests/test_ci_usage.py::test_push_runs_checks_when_pull_request_proof_is_missing` preserve stops, also tests/test_ci_usage.py::test_a_release_pr_runs_the_checks_when_no_pass_covers_it.
- [x] Brief, command, Read it and say in your report whether either fault can reach it. → `tests/test_reuse_evidence.py::test_a_base_push_is_covered_by_its_merged_request_head` trace selected job evidence and change it only on a red test.
- [x] Brief, both, If a red test cannot be made for an issue because the fault is already gone, do not change code for it. → N/A — inspect command logs, file scope and handover against the brief.
- [x] Brief, ends, The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines No new check, no new option, no new dependency. No check becomes weaker. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case Every line that a fix prints has a test of its words. list the forms and give each a test row or a row that says it is open. No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Remove dead old code only in the functions you touch, and only with proof that nothing calls it. → N/A — inspect the diff, caller trace, refusal assertions, line counts and hook paths.
- [x] Brief, where, Work only there. Read each issue in full before its fix. Do not call `gh` for them. Keep it current after each issue. → N/A — inspect command logs, file scope and handover against the brief.
- [x] Brief, flow 1, One coverage row for each thing that a source asks for, with the acceptance words copied from the source, not rewritten. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow 2, Second reader, before the first code commit. Repair each one, then write what it found on the `Reviewer:` line. Start no other subagent. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow 3, Run the plan check, then commit the plan alone as the first commit. the regression test is the prevention. Write no new rule text and build no new check for it. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow 4, a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. assert on the one value. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow 5, After each fix run only its focused tests Guard an empty list: never run `pytest` with no file argument. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow 6, When every issue is done, once: static, then quick Repair every finding in its own commit, also one that is not from your change. Then check the commit order. Then run the rest shard one time run each changed test file one time with `CI=true` → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow 7, Stop and report. Do not push. Do not open a pull request. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, flow, at most 30 commits on the branch. check the size of each file you change, and move a test to a file with room before you squeeze one. → N/A — inspect the plan, reader findings, red and green logs and commit order.
- [x] Brief, commands, Never pipe a test or a check through `tail` or `head`. Never end your turn while one of your runs is going. Stop only your own processes, by PID. commit with the repo's set identity. No co-author line. One ref for each `git rev-parse`. Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path. → N/A — inspect command logs, file scope and handover against the brief.
- [x] Brief, report, The branch head and the commit count. the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. which stated faults are now gone and which stay open, in words that I can post on the issue. What the second reader found and what you changed for it. The static and quick results with exit codes and log paths, and the commit order line. Anything you dropped, with the reason. What you did not check. → N/A — inspect the final response against the logs and diff.

## Baseline + execution

Result: Passed
Evidence: At `dde2a93a9`, focused pytest on test_ci_usage, test_ci_reuse_delivery and test_reuse_evidence passed 210 cases.
Execution: One builder, one isolated reasoning reader of copied sources and plan. Start with #1639, then #1640. Use the assigned base, locked heavy runs, unique scratch folders and stubbed host replies. The coordinator owns hook timing and review. Use the prescribed tool path, 1200 seconds for focused tests and 1800 for gates. Machine instructions allow bounded foreground commands and require the fixed branch point.

## Risks + recovery

Limit: when the base gets a commit with an equal tree while the request is open, the checks run. The proof reads only the two newest base changes and does not walk back through older base commits.
Limit: a failed or cancelled base push is never repaired by another push. A rerun of the same run that passes repairs it, because the host then shows that run with conclusion `success`. Two quick pushes cancel the first run, so that release runs the full check.
Limit: a push with no run of the workflow file that is running now gives no release proof, also when that file got a new name in the release range.
Limit: when a second push reaches the base before the first push run reads the activity list, the first run does its checks.
Limit: a required check name with no run in the request's own suites gives no proof, also when a push run of the same commit passed.
Repair 1: Two closed rules replace the reasoning over older base commits and later passes. Plan first, then a red and a fix commit for ruling B, a red and a fix commit for ruling A, the ruling C lines, and one last plan commit. At most 22 commits on the branch.
Repair 2: A comparison with real host records showed that the newest run of a required check is often from the push run of the head branch, so the equal-tree arm refused real release pushes. Ruling D asks two questions for each name. One red commit, one fix commit, one evidence commit. At most 24 commits on the branch.

Missing host facts cost another run. Refuse reuse when the evidence is incomplete. Do not use commit dates as host evidence.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: #1639 failed first on the reverted base. The focused CI usage, delivery reuse and job evidence tests now pass 220 cases. The ordinary request makes no host calls and a contained push makes four. #1640 failed first on a green tip after a failed push and on skipped history. All 24 release cases passed. All three changed test files passed 244 cases with CI set. A current task request still asks nothing. After the request identity repair the two affected files passed 202 cases with CI set.
Repair 1 evidence: ruling B was red first on the commit "Plan: replace the reuse reasoning with two closed rules": 22 of 43 selected release cases failed, among them each failed, cancelled, skipped and timed out push at the release head and at a middle push. Ruling A was red first on the hooks of the commit "Fix: a base push that did not pass refuses the release proof until its own run passes": 15 of 63 table rows failed, among them each review probe that the rule closes; the three rows for the time of the merge push also failed on the first six points alone. After the fixes the three changed test files pass 321 cases, also with CI set. The focused test files pass 803 cases. Static passes 5 gates, quick 7 and the rest shard 22. The commit order check finds no fault.
Host calls with a stubbed host, base against head: ordinary task request 0 and 0, contained push 4 and 4, equal-tree push 4 and 8, release with 3 pushes 1 and 7.
Repair 2 evidence: the two-question table was red first on the hooks of the commit "Plan: the evidence of repair 1": 37 of 87 cases failed, among them the newer passed push run and the newer running push run. After the fix the three changed test files pass 412 cases with CI set. A replay of saved real host replies, cut to one minute after each push and with no network, gives the proof for the releases 1680, 1672 and 1662 and for the landings 1674, 1678 and 1679. Before the fix it refused 1680 and 1672. The host calls do not change: 0, 4, 8 and 7. Static passes 5 gates and quick 7. The rest shard ran before repair 2; the coordinator left it to CI for the final code.
E2E: N/A — no interactive journey, exercise CI decisions with local Git and stubbed host replies.
Real service: Passed — GitHub, one read-only run of the real reuse decision through `real-service` with the code of the commit "Plan: the evidence of repair 2" (the hook code of the branch, a scratch checkout at each pushed commit, the environment values of a push run set by hand, the real `gh` with the local login, one call at a time, 19 calls; one reply has two pages, so 20 GET requests). (1) The push to `main` that landed release request 1680, the equal-tree arm with rulings A and D, 8 calls: `commits/5d1c059869b4d8c6952654b5b5a857780ca44b6b/pulls`, `compare/e3ea26ec318b767d351e81970fa4e766b2cc9368...aa14454863e5995f7a7d0905d9907447c54da135`, `activity?ref=refs%2Fheads%2Fmain&per_page=100`, `pulls?state=all&head=sgaabdu4%3Adevelop&per_page=100`, `issues/1680/events?per_page=100`, `actions/runs?head_sha=aa14454863e5995f7a7d0905d9907447c54da135&per_page=100`, `git/commits/aa14454863e5995f7a7d0905d9907447c54da135`, `commits/aa14454863e5995f7a7d0905d9907447c54da135/check-runs?per_page=100&filter=all`; it printed "proof aa14454863e5995f7a7d0905d9907447c54da135". (2) Release request 1680 itself, the release proof with ruling B, because a push does not reach that rule, 7 calls: `commits/aa14454863e5995f7a7d0905d9907447c54da135/check-runs?per_page=100&filter=all`, `actions/runs?head_sha=aa14454863e5995f7a7d0905d9907447c54da135&event=push&per_page=100`, `check-suites/137533499113`, `actions/runs?head_sha=95f5fd58b6b942674678bb2c32db7ed9c433c3f5&event=push&per_page=100`, `check-suites/137526811537`, `actions/runs?head_sha=4975f45be436aa70850b37aba1b563c0571c5604&event=push&per_page=100`, `check-suites/137496513235`; it printed "proof aa14454863e5995f7a7d0905d9907447c54da135". (3) The push to `develop` that landed request 1679, the contained arm, 4 calls: `commits/aa14454863e5995f7a7d0905d9907447c54da135/pulls`, `compare/95f5fd58b6b942674678bb2c32db7ed9c433c3f5...f8d7f52c126d516cd40ace4fb0c6ae5bff7531a3`, `git/commits/f8d7f52c126d516cd40ace4fb0c6ae5bff7531a3`, `commits/f8d7f52c126d516cd40ace4fb0c6ae5bff7531a3/check-runs?per_page=100&filter=all`; it printed "proof f8d7f52c126d516cd40ace4fb0c6ae5bff7531a3". The replies were read after the pushes and not cut to the time of each push. Apart from this run, two reports replay saved real replies, cut to about the time of each push: releases 1680, 1672 and 1662 and landings 1674, 1678 and 1679 give the proof, and two what-ifs on release 1680, a failed push run of a check and a failed own run of a check, are refused. Not checked, until a real push run of this code exists: whether the workflow token can read the activity list and the issue events, and whether the activity list already shows the merge when the push run reads it. A refusal or a delay there costs a run of the checks and gives no false proof.
AI calls: N/A — no model calls in CI proof.
Retro: #1639 escaped the test gate. Kept tests/test_ci_usage.py::test_reverted_base_invalidates_the_pass and its equal-tree neighbor. The reader corrections are covered by the plan review. #1640 escaped the same gate. Kept tests/test_ci_reuse_delivery.py::test_release_requires_covered_pushes and tests/test_ci_reuse_delivery.py::test_proven_release_checks_history. The fallback test now runs a gate. The existing lint, type and plan checks caught local edits. The review found that changing a request target or using a run from another repository could break the host proof. Both failed first in the diverged push test; they are rows of tests/test_ci_reuse_delivery.py::test_the_equal_tree_arm_needs_a_base_that_did_not_move. Review round 1 found 7 faults with one cause, reasoning over many host replies. Repair 1 removed that reasoning and kept two closed rules, each with a generated table.
Delivery target: Merge
Delivery: Pending — required remote proof.
