# Release PRs show no screens again

Status: Complete

## Outcome + scope

A release PR, from the shipping base (such as `develop`) to the default branch (such as `main`), needs no UI evidence: each screen came in through its own PR into the shipping base, which showed it. `ship --stage ready` and `ship --stage delivered` skip the UI evidence step for the release route; `pr-text --body-file --base <release branch>` checks the text rules only, as `ship` does. CI's `pr text` already skips every PR whose base is not the shipping base. A hotfix PR (`hotfix/` branch into the default branch) and a join PR keep the full check. Non-goals: a change to CI, the text rules, or the look items of any feature PR.

## Sources + coverage

Sources: N/A — issue 881 restates one report from an installed project's thread; the request is the only source.
Deliverables: None

## Repository context

Owners: `.hooks/ship_scope.py` `verify_stage_files_and_checks` (the `ship` UI evidence step), `.hooks/ship_record.py` `route` (release, hotfix or join), and `.hooks/pr_text.py` `_local_pr_text` (the `pr-text --body-file` command).
Same cause: `ship` already skips the plan and commit-count checks for the release route, but not the UI evidence step; the local command copied the UI form from `pull_problem` but not its base rule. The PR text hook (`pr_create_check`) checks only the text rules, so it was never the block.
Single source: the release route comes from `route`; the shipping base comes from the shipping policy.

## Decisions + authorization

Blockers: None
Decisions:
- `ship` skips the UI evidence step only for the release route. A hotfix brings new code into the default branch, so it keeps the step. A join stays as it is, because CI's `pr text` checks it as a PR into the shipping base.
- Locally, a `--base` that names another existing branch (also as `origin/<name>`, `refs/heads/<name>` or `refs/remotes/origin/<name>`) gets the text rules only, and needs no local copy of that branch. `HEAD`, `origin/HEAD`, a commit, the shipping base in any form, or a `hotfix/` branch keeps the full check.
Authority: The maintainer's standing request of 2026-12-05 to fix all Hard Eng issues, with this one first because it blocks a release of an installed project. Commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green; the release follows the release rule.

## Acceptance + steps

- [x] A release PR that changes a UI file passes `ship --stage ready` with no UI evidence; a hotfix PR with the same file is still refused → new `tests/test_ship_routes.py::test_a_release_needs_no_screens_but_a_hotfix_does`.
- [x] A release body that passes the text rules passes `pr-text --body-file --base <other branch>` with no UI evidence, also when only `origin/<other branch>` exists; a body that breaks a text rule is still refused; `HEAD`, `origin/HEAD`, a commit, each form of the shipping base and a `hotfix/` branch still need the UI evidence form → new `tests/test_pr_text_local.py::test_local_body_file_for_another_base_checks_text_but_not_ui_evidence`.

## Baseline + execution

Result: Passed
Evidence: Branch from `origin/develop` at 517bebaa4; develop CI passed on it.
Execution: Built in this thread; joins the one open-issues PR.

## Risks + recovery

A UI file that reached the shipping base without a PR, such as by an admin push, reaches the default branch with no screens in the release. The pre-push hook refuses a direct push to the shipping base. Recovery: revert the commit.

## ux_reference

N/A — no screen; the change is a command rule.

## Verification

Result: Passed
Evidence: both new tests failed first (`ship` refused the release for missing Before and After attachments; `pr-text` refused it the same way), then passed. `tests/test_pr_text.py`, `tests/test_pr_text_local.py` and `tests/test_ship_routes.py`: 174 passed. `tests/test_shipping_ui_evidence.py`, `tests/test_merged_ui_route.py` and `tests/test_shipping_delivered.py`: passed.
E2E: N/A — no user journey; the tests run the real `ship` and `pr-text` code on real Git fixtures with a fake GitHub.
Real service: N/A — no outside service.
Retro: `ship` skipped the plan and commit-count checks for a release but not the UI evidence step, and the local command did not copy the base rule of `pull_problem`; the two new tests now hold both.

Delivery target: Merge
Delivery: Pending — required remote proof.
