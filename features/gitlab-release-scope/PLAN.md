# GitLab release scope: a release request judges only what the shipping base does not hold

Status: Ready

## Outcome + scope

On GitLab CI, `ship_record.shipped_scope` gives the same answer that GitHub Actions gets for the same repository state, for a merge request pipeline and for a branch push pipeline (#1542). A release merge request from the shipping base into the default branch, and the push pipeline on the default branch after its merge, then judge only the commits that the shipping base does not hold. Non-goals: no change to what a task request is judged on, to `plan_order._late_regression` or to any GitHub result; no new setting, flag or environment variable of Hard Eng's own; no new module load, process start or pattern compile on a hook path.
Journeys: N/A — command-line check change (commit-order rules in `check`); no user-facing screen journey.

## Sources + coverage

Sources: GitHub issue #1542 (body, no comments), read in full; the coordinator brief of 19 Dec for this build, read in full; https://docs.gitlab.com/ci/variables/predefined_variables/ (its source file in the GitLab repository, read on 19 Dec), read in full; the coordinator's rulings of 19 Dec 22:17Z (R1 to R3) and 22:20Z (the second reader's 9 MUST and 5 SHOULD points), read in full.
Reviewer: a second reader of another model family (Codex), started by the coordinator, read the sources and this plan and returned 9 MUST and 5 SHOULD points; each is fixed, proved, declined with a Limit line or out of scope, by the coordinator's ruling of 19 Dec 22:20Z.
Deliverables: None

- #1542 Expected, the release request: In scope — A GitLab release request from the shipping base into the default branch
- #1542 Expected, the push pipeline on the default branch: In scope — The GitLab push on the default branch after the release merge passes
- Brief point 1, a merge request pipeline gives the GitHub answer: In scope — A GitLab release request from the shipping base into the default branch
- Brief point 1, a branch push pipeline gives the GitHub answer: In scope — The GitLab push on the default branch after the release merge passes
- Brief point 4, the scope only when the remote of the checkout is the project that the CI variables name: In scope — A GitLab fork, another project path or another host judges the whole range
- Brief point 4, a self-hosted GitLab host must work: In scope — passes the commit-order rules on a self-hosted host
- Brief point 5, GitHub results do not change: In scope — The GitHub release tests pass with their bodies and assertions unchanged
- Brief point 6, a task request into the shipping base: In scope — A GitLab task request or push into the shipping base judges the whole range
- Brief point 6, a request from another branch into the default branch: In scope — A GitLab request from another branch into the default branch judges its own commits
- Brief point 6, a fork or another project path: In scope — A GitLab fork, another project path or another host judges the whole range
- Brief point 6, nothing a project can set weakens the rule (the branch's own policy): In scope — A GitLab branch does not pick the policy it is judged by
- Brief point 6, nothing a project can set weakens the rule (the policy of the range base): In scope — The GitLab policy comes from the event, not from the range base
- Coordinator ruling R1, a project file cannot set a variable that the scope trusts: In scope — A `.gitlab-ci.yml` that sets `CI_MERGE_REQUEST_PROJECT_PATH`
- Second reader M1, every GitLab variable that the scope reads is refused, from one source: In scope — Every GitLab variable that the shipped scope reads is refused in the project file
- Second reader M5, a parent-project pipeline for a fork's request: In scope — A parent-project pipeline for a fork's request judges the request's own commits
- Second reader M8, a first push uses the base that the job uses: In scope — A first GitLab push gets no shipped scope
- Second reader S1, a fork row with no merge request project path: In scope — or a merge request with no project path judges the whole range
- Second reader S3, request B on its own: In scope — and request B passes on its own range
- Brief, no hook gets slower: In scope — No hook gets slower

## Repository context

Owners: `.hooks/ship_record.py` (`ci_target_branch`, `_ci_repository`, `_policy_commit`, `shipped_scope`, `_scope`) gives the scope; `.hooks/plan_order.py` (`Branch.unshipped`) and `.hooks/branch_cache.py` (`scoped`) read it; `.hooks/forge.py` (`is_github_host`, `parse_remote_url`, `remote_origin_url`) reads the remote and answers which forge a host is; `.hooks/gitlab_ci.py` (`FORBIDDEN_VARS`) refuses a project file that sets a run fact.
Same cause: the shipped scope reads only GitHub Actions data, so a GitLab run judges the whole release range. Searched `.hooks` for readers of `GITHUB_EVENT_PATH`, `GITHUB_REPOSITORY`, `GITHUB_BASE_REF` and `ci_target_branch()`: `ci_target_branch` already reads the GitLab variables; `forge.release_branch` already falls back to `CI_DEFAULT_BRANCH`; `ci_usage.py` reads GitHub Actions minutes, a different question; `ci_setup.py` and `nightly_e2e_workflow.py` check a GitHub checkout. Earlier fixes of this cause: none. Other places: `branch_cache.scoped` and `plan_order_full` read the scope through `shipped_scope` and `Branch.unshipped`, so they need no change.
Single source: "is this remote host the forge of this CI run" → new `forge.is_ci_host`, beside `forge.is_github_host`, which it reuses for GitHub; "which project this CI run names" → `ship_record._ci_repository`; "which GitLab variables the scope reads" → new `ship_record.GITLAB_RUN_FACTS`, which `gitlab_ci` adds to the names it refuses, so the two lists cannot differ. `ci_job_repository` and `require_ci_checkout` move from `gitlab_ci.py` to `forge.py`: GitHub runs call them too, and `gitlab_ci.py` is at the 1,000-line limit. `forge.is_gitlab_host` is not used, because it matches only host names that hold "gitlab", so a self-hosted host would fail.
Sizes now: `.hooks/ship_record.py` 560, `.hooks/forge.py` 565, `.hooks/gitlab_ci.py` 998 (limit 1,000).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 19 Dec 2026 for issue #1542 ("The outcome"; "What this must not do"). "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decision: GitHub Actions wins when both forges' variables are set, as in `ci_target_branch`. The GitLab path needs `GITLAB_CI` set to `true`.
Decision: the project comes from the event, never from a fallback. With the merge request marker `CI_MERGE_REQUEST_IID` set, only `CI_MERGE_REQUEST_PROJECT_PATH` names it; else `CI_PROJECT_PATH`. A fork's pipeline then names the base project while its origin is the fork, so it gets no scope. The issue suggests either variable; with a fallback to `CI_PROJECT_PATH`, a fork's pipeline would name the fork, match its own origin and take the scope from refs that the fork controls (coordinator ruling R3, 19 Dec).
Decision: the host of the remote, without its port, must equal `CI_SERVER_HOST`. A self-hosted host has its own name there, so it works with no list of host names.
Decision: the policy commit is `origin/<target>` for a merge request and `CI_COMMIT_BEFORE_SHA` for a push, as GitHub uses the target tip and the event's `before`. A first push has all zeros there, which names no policy, so it gets no scope; the job then checks from `HEAD^` (`gitlab_ci.resolve_push_base`).
Decision: the scope needs `refs/remotes/origin/<target>` and `refs/remotes/origin/<shipping base>` in the GitLab job. The Hard Eng GitLab template sets `GIT_DEPTH: "0"` for every job. GitLab's own runner code (`app/presenters/ci/build_runner_presenter.rb`, `refspecs`, read on 19 Dec) then adds `+refs/heads/*:refs/remotes/origin/*`, so the job holds both refs. The tests set the refs with `update-ref`; no real GitLab job ran.
Decision: outcome 2 is met for regression first, which the tests prove. Pin first reads the same `Branch.unshipped` filter but has no GitLab test, so this plan claims only regression first (second reader M9).
Decision: outcome 3 does not apply to the generated workflow: `gitlab_ci.render_gitlab_ci` gets the shipping base (`policy["base"]`), and its workflow rules start a push pipeline only on that branch, so no Hard Eng pipeline runs on a push to the default branch (second reader M7). The push test shows the GitHub answer for a project whose own pipeline runs on that push.
Decision: a request into any branch but the shipping base gets the scope, a third branch too. `_scope` is the same code on both forges, so GitHub gives the scope in the same case (second reader M2).
Limit: the remote's port is not compared. The remote's port is the Git transport port, often SSH, and the run's is the web port. Two instances on one host name with equal project paths would pass (second reader M3).
Limit: `remote_origin_url` reads Git's config, which Git's own variables such as `GIT_CONFIG_COUNT` can change; that needs a deliberate override in the job (second reader M4).
Limit: an instance under a relative URL gives the remote a longer path than the project path, so it gets no scope and the whole range is judged (second reader S2).
Limit: the variable check does not read `parallel:matrix` variables. That gap is older than this branch and covers the whole list; the coordinator files the issue (second reader M6).
Limit: plan first and mock first judge the whole range on both forges, the same as on GitHub; the coordinator files a follow-up issue. Of the commit-order rules, only regression first (`plan_order._late_rows`) and pin first (`plan_order_full.row_order_problems`) judge a late row again through `Branch.unshipped`. Plan first (`plan_order.plan_first`) and mock first (`plan_order.mock_first`) have no shipped-base exemption on either forge: their only exemption, `plan_order._landed`, is for hotfix plans that the default branch carries, and it reads `forge.release_branch`, which already reads `CI_DEFAULT_BRANCH` on GitLab. This change does not touch them; the tests run them on the release range with no finding, but another history could still fail them.
Decision: GitLab lets a job's `variables:` override predefined variables (the documentation page advises against it). `gitlab_ci.FORBIDDEN_VARS` already refuses overrides of `CI_PROJECT_PATH` and `CI_COMMIT_BEFORE_SHA`; it now also refuses every name in `ship_record.GITLAB_RUN_FACTS`, which adds `CI_MERGE_REQUEST_IID`, `CI_MERGE_REQUEST_TARGET_BRANCH_NAME`, `CI_MERGE_REQUEST_PROJECT_PATH`, `CI_COMMIT_BRANCH` and `CI_SERVER_HOST` (coordinator ruling R1 and second reader M1, 19 Dec). A fork that sets the merge request project path in its `.gitlab-ci.yml` could otherwise pass the project check.
Limit: `check` reads `.gitlab-ci.yml` through `comments.security_switch_offs` (changed lines) and `whole_project.switch_offs` (full check), in the pipeline that the file defines. Variables set when a pipeline is started by hand or by the API are not in the file, so no check sees them.

## Acceptance + steps

Each fix follows a failing test committed first. Commit order: this plan; red `tests/test_plan_order_gitlab_release.py`; the fix; the rows and then the tests for where the policy comes from; the move of the host test to `forge.py`; one shared test helper for the last release, which the duplicates gate asked for; the red test for the three trusted variables; the review rows; the move of the CI checkout check to `forge.py`; the red test for every variable that the scope reads and the other review tests; then `GITLAB_RUN_FACTS` and its use in `gitlab_ci`.

- [x] Regression: A GitLab release request from the shipping base into the default branch, after two requests where the second's Regression fix touches a file that the first changed, passes the commit-order rules on a self-hosted host, and request B passes on its own range → `tests/test_plan_order_gitlab_release.py::test_a_gitlab_release_request_does_not_judge_again_what_the_shipping_base_holds`, after the fix in `.hooks/ship_record.py` and `.hooks/forge.py`.
- [x] Regression: The GitLab push on the default branch after the release merge passes the commit-order rules → `tests/test_plan_order_gitlab_release.py::test_the_gitlab_push_on_the_default_branch_after_the_release_merge_passes`, after the fix in `.hooks/ship_record.py` and `.hooks/forge.py`.
- [x] Logic: A GitLab task request or push into the shipping base judges the whole range → `tests/test_plan_order_gitlab_release.py::test_a_gitlab_task_request_or_push_into_the_shipping_base_judges_the_whole_range`.
- [x] Logic: A GitLab request from another branch into the default branch judges its own commits → `tests/test_plan_order_gitlab_release.py::test_a_gitlab_request_from_another_branch_into_the_default_branch_judges_its_own_commits`.
- [x] Logic: A GitLab fork, another project path or another host judges the whole range, or a merge request with no project path judges the whole range → `tests/test_plan_order_gitlab_release.py::test_a_gitlab_fork_another_project_or_another_host_judges_the_whole_range`.
- [ ] Logic: A first GitLab push gets no shipped scope, and the job checks from `HEAD^` → `tests/test_plan_order_gitlab_release.py::test_a_first_gitlab_push_gets_no_shipped_scope`.
- [ ] Logic: A parent-project pipeline for a fork's request judges the request's own commits → `tests/test_plan_order_gitlab_release.py::test_a_parent_pipeline_for_a_fork_request_judges_the_requests_own_commits`.
- [ ] Logic: Every GitLab variable that the shipped scope reads is refused in the project file: each `CI_` or `GITLAB_` name in `.hooks/ship_record.py` → `tests/test_gitlab_ci.py::test_every_gitlab_variable_the_shipped_scope_reads_is_refused`.
- [x] Logic: A GitLab branch does not pick the policy it is judged by: a branch that names `preview` as its shipping base, with `origin/preview` at its head, is still late for a merge request and for a push → `tests/test_plan_order_gitlab_release.py::test_a_gitlab_branch_does_not_pick_the_policy_it_is_judged_by`.
- [x] Logic: The GitLab policy comes from the event, not from the range base: a range base and head that name `preview` still pass when the event's policy names the shipping base → `tests/test_plan_order_gitlab_release.py::test_the_gitlab_policy_comes_from_the_event_not_the_range_base`.
- [ ] Logic: A `.gitlab-ci.yml` that sets `CI_MERGE_REQUEST_PROJECT_PATH`, `CI_MERGE_REQUEST_TARGET_BRANCH_NAME` or `CI_SERVER_HOST` in pipeline variables, job variables or a job script is refused → `tests/test_gitlab_ci.py::test_a_project_file_that_sets_a_variable_the_shipped_scope_trusts_is_refused`.
- [ ] Logic: No hook gets slower → N/A — the proof is the coordinator's `hook_work.py --base origin/develop` measure (AGENTS.override.md), not a test: a local run reads only the variables that `ci_target_branch` read before this change (`GITHUB_ACTIONS`, `CI_MERGE_REQUEST_IID`, `GITLAB_CI`) and returns before it reads the remote, and the head may use no more imports, file opens, process starts or pattern compiles than the base.
- [x] Logic: The GitHub release tests pass with their bodies and assertions unchanged; their helper `interleaved` now calls the shared `last_release`, which the duplicates gate asked for → `tests/test_plan_order_release.py::test_a_release_range_does_not_judge_again_what_the_shipping_base_holds`, `tests/test_plan_order_release.py::test_a_release_pr_checked_out_as_ci_does_judges_only_what_develop_lacks`, `tests/test_plan_order_release.py::test_a_run_whose_origin_is_not_the_base_repository_judges_the_whole_range`, `tests/test_plan_order_release.py::test_the_policy_comes_from_the_event_not_the_range_base`.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on develop 8f2864cf8 in a clean worktree: exit 0.
Execution: one builder, in the commit order above; focused tests and `check --base origin/develop --static` and `--quick` after each code commit; at the end, in one `flock` call, the focused tests and `check --base origin/develop --shard rest`; then the regression replay of each `Regression:` row on the tree before its fix with the head's tests laid over it, and the commit-order check `plan_order.order_problem(Path.cwd(), "origin/develop")`, which must give `None`. The coordinator runs `challenge`, `hook_work` and the Complete check, and pushes.

## Risks + recovery

Risk: a GitLab job that lacks the branch refs gets no scope, so a release still fails as today. Recovery: the job output names the late row; fetch the shipping base in the job.
Risk: a pipeline started by hand or by the API sets a predefined variable. Recovery: the scope still drops only commits that `origin/<shipping base>` holds, so a request's own commits are still judged.

## ux_reference

N/A — no screen; the change is command-line behavior.

## Verification

Result: Pending
Evidence: on the builder's branch (19 Dec, logs kept outside the repository): before the fix, `tests/test_plan_order_gitlab_release.py` gave 2 failed by assertion (the two Regression rows: the GitLab run still found the late row) and 4 passed. After the fix, `tests/test_plan_order_gitlab_release.py`, `tests/test_plan_order_release.py` (unchanged at that commit), `tests/test_seal_folders.py`, `tests/test_join_debt_edges.py` and `tests/test_gitlab_merge_guard.py`: 39 passed. `check --base origin/develop --static` and `--quick` on the red-test commit: every gate passed; each exit 1 came only from the second reader line, which the coordinator owns. `check --base origin/develop --static` and `--quick` on the fix commit: every gate passed; `hot-paths .hooks/ship_record.py`: 0 findings. End run in one `flock` call: the focused files that name `ship_record`, `plan_order` or `branch_cache` (`test_plan_order_gitlab_release`, `test_plan_order_release`, `test_seal_folders`, `test_join_debt_edges`, `test_gitlab_merge_guard`, `test_plan_order`, `test_plan_order_join`, `test_plan_order_pin`, `test_ship_routes`, `test_merge_refusal`, `test_hotfix_join`, `test_join_debt`, `test_join_merge`, `test_merge_landing`, `test_regression_red`, `test_regression_red_cases`, `test_ship_status`): 805 passed; `check --base origin/develop --shard rest`: every gate passed, and its exit 1 came only from the second reader line. Regression replay: both Regression tests on 9fd6aafe8 (the parent of 020e8a26c, the first commit that changes `.hooks/ship_record.py`) with the head's tests laid over it: 2 failed by assertion. Commit order: `plan_order.order_problem` gave `None`. The two policy tests: 8 passed in `tests/test_plan_order_gitlab_release.py`; with the GitLab policy read changed for one run to read `HEAD`, both failed (and the first-push test too), then the code was put back. After the move to `forge.py` and the shared helper (d550a001a): `check --base origin/develop --static` passed every gate but security, which Semgrep stopped on three unchanged files under machine load; the security gate alone, rerun on an idle machine, passed. `--quick` passed every gate. `hot-paths .hooks/ship_record.py .hooks/forge.py`: 0 findings. Second end run in one `flock` call: the focused files above plus `test_worktree_forge`, `test_gitlab_ci`, `test_gitlab_ship`, `test_ship_scope`, `test_release_deploys` and `test_base_blocked`: 1046 passed; `--shard rest`: all 22 gates passed, and its exit 1 came only from the second reader line. Regression replay again with the head's tests: 2 failed by assertion. Commit order: `None`. Not run by the builder: `challenge`, `hook_work` and the Complete check, which the coordinator runs.
E2E: N/A — no user journey; the tests run the real `order_problem` on a fixture Git repository.
Real service: N/A — no outside service is called; the GitLab CI variables are set in the tests.
AI calls: N/A — no AI call.
Retro: Pending — written at task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
