# The version-only waiver ends at a changed lock source and compares a hotfix with its target

Status: Ready

## Outcome + scope

(1) The version-only dependency waiver from #1211 reads nine lock formats: `package-lock.json`, `bun.lock`, `uv.lock`, `pnpm-lock.yaml`, `yarn.lock`, `Cargo.lock`, `pubspec.lock`, `go.sum` and `poetry.lock`. Every other lock, the binary `bun.lockb` among them, ends the waiver, and its reason says it "always needs a plan". A read lock passes only when it keeps its lines, and each changed line moves only versions, hashes, and a released file's size and upload time. A changed hash or URL line counts only inside a package entry whose own version, outside any URL, also moved; Poetry's `content-hash` line may change when any version moved. A URL keeps its scheme, host, query and registry path: only the version in the release file name, PyPI's `/packages/xx/yy/<hash>/` folders and a hash fragment may change. So a changed registry, source or URL host or path, an added or removed package line, or a hash that changes at the same version ends the waiver, and `check` and `ship --stage ready` ask for the plan and the review (#1257). (2) For a hotfix pull request into the default branch, `ship` on GitHub and GitLab judges the waiver against the pull request's target branch, not the shipping branch, so a dependency-only hotfix into main is not asked for a plan while an earlier hotfix still waits to join develop (#1257). Non-goals: a parser per lock format; reading the seven other lock formats.
Journeys: N/A — check and ship output; no user screen.

## Sources + coverage

Sources: hard-eng issue #1257, read in full; hard-eng issue #1211 with its comment of 2026-12-12, read in full; the coordinator's four messages of 2026-12-13 (the build order, the reply that accepts the two decisions, the rulings on the second reader, and the order to protect Cargo and Go files), read in full; the common builder brief, read in full.
Reviewer: second reader on 969c8426e found 10 gaps: no `ship` proof, URL masks that let a host or registry path change, lock formats the rule did not judge, #1211 not covered, own rules with no Proposal row, no removed lock line, GitLab missed, no HE Learn row, hook import work, and overbuilding; each repaired by the coordinator's rulings of 2026-12-13.
Deliverables: None
- #1257 a changed package source keeps the plan and the review: In scope — a lock change whose registry, source, URL scheme, host or registry path changes, whose hash changes at the same version, that adds or removes a package line, or that is a binary lock, needs a plan in `check` and keeps the plan and the independent review in `ship --stage ready`
- #1257 the waiver takes only version, integrity or checksum lines of packages whose version changed: In scope — a lock bump that moves versions with the release URLs, integrity and checksum lines of those packages needs no plan
- #1257 compare a hotfix with the PR's resolved target branch: In scope — a version-only hotfix into the default branch ships with no plan while an earlier hotfix still waits to join the shipping branch
- #1257 a failing test for each first; no hook gets slower: In scope — each hook entry reads "counts head <= base: yes"
- #1211 a version-only bump needs no plan, and ship asks the same question as check from one place: In scope — a manifest and lock bump that moves only versions still needs no plan in `check`, and `ship` still takes it with no plan and no review
- #1211 a version-only change beside a plan says no plan is needed: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); #1211's plan put it off, and #1257 does not ask for it.
- coordinator, a binary lock and an added or removed package line end the waiver: In scope — that adds or removes a package line, or that is a binary lock, needs a plan in `check`
- coordinator, a URL keeps its scheme, host and registry path; only the release file's version and PyPI's folders are masked: In scope — a lock change whose registry, source, URL scheme, host or registry path changes
- coordinator, the waiver takes only the lock formats it reads; every other lock needs a plan and says so: In scope — a lock the rule does not read needs a plan and reads "which always needs a plan"
- coordinator, Poetry's content hash may change when a package version moved: In scope — Poetry's content hash may change when a package version moved
- coordinator, GitLab gets the hotfix target too: In scope — on GitHub and GitLab through one `plan_scope` and `hotfix_target`
- coordinator, the HE Learn escaped-bug step with the gate and its limits: In scope — the `Escaped bug:` line names the tests gate and the limits of the new cases
- coordinator, no import-time work in hook paths; `route` reused: In scope — each hook entry reads "counts head <= base: yes"
- coordinator, Refs #1257, a small lock change of a format the waiver reads gets past the plan when its name is not protected: In scope — a small `Cargo.lock` or `go.sum` change without a plan is not small
- the size and upload time of a released file: Proposal — a uv bump's `size` and `upload-time` fields may change with its hash; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- the package entry of a changed hash or URL line: Proposal — the line itself, else the nearest entry around it by indentation, else its blank-line block, never the whole file; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- a bare floor number: Proposal — a bare number after a range sign, as in `>=9` to `>=9.2.0`, is a version; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- the reach of the hotfix target: Proposal — only the waiver compares with the target; the size verdict and the local `ship_status.reviewed`, which has no pull request, keep the shipping branch; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)

## Repository context

Owners: `.hooks/lock_lines.py` (new: the line rule for lock files, imported only when a lock file changed, so no hook compiles its patterns otherwise), `.hooks/dependency_versions.py` (`changed_only_versions` hands a lock file to `lock_lines`), `.hooks/project_files.py` (`READ_LOCKS`, which `VERSION_READ_FILES` and so `_file_reason` read), `.hooks/ship_scope.py` (`ship_size` takes a target; `plan_scope` takes a way to fetch the pull request, and GitHub and GitLab both call it; `hotfix_target` reuses `route`), `.hooks/ship_actions.py` (`pass_review`), `.hooks/shipping.py` (`Shipment.hotfix_target`, set by `verify`; `Shipment.base` is the shipping branch, so `pass_review` cannot use it), `.hooks/gitlab_ship.py` (`_resolve_gitlab_scope` and `verify_gitlab`), `.hooks/change_size.py` (`PROTECTED_NAMES` gains the Cargo and Go manifest and lock). Read only: `.hooks/change_size.py` (`bump_with_notes`, `_file_reason`), `.hooks/ship_record.py` (`route`).
Same cause: the earlier fix is #1211 (`features/bump-plan-message/PLAN.md`), which made `ship` ask the waiver; it hurt here, as `changed_only_versions` took any lock file that existed before and after ("a lock file may change freely"), so `ship` could now skip the review too. Callers of that rule: `bump_with_notes` (`check`, through `validate_plans`), `debt_change.dependency_bump` (`ship`, through `ship_size`, and the two debt checks in `.hooks/debt.py`), and `ship_status.reviewed`; the one line rule covers them all. The hotfix fault: `ship_size` took its point from the shipping branch, and GitHub's `plan_scope` and GitLab's `_resolve_gitlab_scope` each kept their own route fallback; both now call `plan_scope`.
Single source: `lock_lines` owns what counts as a version-only lock change, and `project_files.READ_LOCKS` names the locks it reads; `ship_scope` owns the comparison point and the hotfix target that `ship` uses on both forges.
Escaped bug: the fault is on develop b7fa64771, from #1211. The tests gate (`pytest`) should have caught it: the waiver's tests wrote lock files whose lines differ only in version numbers, so no test changed a lock source, a hash at the same version or a package line, and no test shipped a hotfix whose target differs from the shipping branch. The new cases fail on b7fa64771. Limits: the rule reads nine text lock formats by lines, indentation and URL parts, not by parsing each format; a URL counts only when it has a scheme and `://`; a bump that changes a release's wheel or file list changes the line count, so it needs a plan.
Decision: a binary lock ends the waiver, and a lock change that adds or removes a package line ends it — coordinator, "both decisions accepted. A binary lock ends the waiver, and a lock change that adds or removes a package line ends it (new packages entering the tree need the review).", 2026-12-13

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message of 2026-12-13: "Build #1257 now: new branch `fix/bump-waiver-sources` from origin/develop b7fa64771, failing test first for each, own commits, Complete, review, hook work, PR into develop."

## Acceptance + steps

- [ ] Regression: a lock change whose registry, source, URL scheme, host or registry path changes, whose hash changes at the same version, that adds or removes a package line, or that is a binary lock, needs a plan in `check` and keeps the plan and the independent review in `ship --stage ready` (#1257 Problem and Suggestion 1; the coordinator's rulings 1 and 2 and the decisions reply of 2026-12-13) → `tests/test_dependency_versions.py::test_a_lock_change_beyond_versions_needs_a_plan`, `tests/test_dependency_versions.py::test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan`, `tests/test_dependency_versions.py::test_ship_keeps_the_plan_and_review_for_a_lock_source_change`, fixing `.hooks/dependency_versions.py` with the new `.hooks/lock_lines.py`
- [ ] Regression: a lock the rule does not read needs a plan and reads "which always needs a plan" (the coordinator's ruling 3 of 2026-12-13) → `tests/test_dependency_versions.py::test_an_unread_lock_says_it_always_needs_a_plan`, fixing `.hooks/project_files.py`
- [ ] Regression: a small `Cargo.lock` or `go.sum` change without a plan is not small, as `Cargo.toml`, `Cargo.lock`, `go.mod` and `go.sum` join the protected names (the coordinator's message of 2026-12-13, Refs #1257) → `tests/test_change_size.py::test_big_change_still_needs_a_plan_and_names_why`, `tests/test_change_size.py::test_a_protected_file_names_the_version_only_exception_only_where_the_bump_rule_reads_it`, fixing `.hooks/change_size.py`
- [ ] Logic: a lock bump that moves versions with the release URLs, integrity and checksum lines of those packages needs no plan (#1257 Suggestion 1), for npm, bun, Cargo, uv, pub, Go, pnpm, yarn and Poetry; Poetry's content hash may change when a package version moved (the coordinator's ruling 3); a uv bump's size and upload time, a bare floor number and the package entry follow their Proposal rows → `tests/test_dependency_versions.py::test_a_lock_bump_with_its_urls_and_hashes_needs_no_plan`
- [ ] Logic: a manifest and lock bump that moves only versions still needs no plan in `check`, and `ship` still takes it with no plan and no review (#1211 and its comment of 2026-12-12) → `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone`, `tests/test_dependency_versions.py::test_ship_takes_a_version_only_bump_with_no_plan_or_review`
- [ ] Regression: a version-only hotfix into the default branch ships with no plan while an earlier hotfix still waits to join the shipping branch, on GitHub and GitLab through one `plan_scope` and `hotfix_target` (#1257 Suggestion 2; the coordinator's ruling 7; the reach follows its Proposal row) → `tests/test_ship_routes.py::test_a_version_only_hotfix_is_judged_against_its_target`, fixing `.hooks/ship_scope.py`, `.hooks/ship_actions.py`, `.hooks/shipping.py` and `.hooks/gitlab_ship.py`
- [ ] Logic: the `Escaped bug:` line names the tests gate and the limits of the new cases (the coordinator's build order of 2026-12-13: "Bug on the base branch, so also run the HE Learn escaped-bug step.") → N/A — plan text: the `Escaped bug:` and `Same cause:` lines
- [ ] Logic: each hook entry reads "counts head <= base: yes" (#1257 Suggestion 3; the coordinator's rulings 9 and 10) → N/A — counted, not a test: `uv run python hook_work.py --base origin/develop --case <installed project>` for session, stop, pre-push and guard; result in Verification

## Baseline + execution

Result: Passed
Evidence: On the b7fa64771 hooks with the new tests: 32 failed, 66 passed. The 28 lock refusal cases and the binary lock case pass the waiver and fail with "DID NOT RAISE"; among them are a source, host, scheme or registry path change for npm, bun, uv (index, sdist and wheel host, each beside a bump), pnpm, yarn, Cargo and pub, a hash at the same version, a second package beside a bump, an added and a removed npm package, Poetry's content hash alone, and an unread `deno.lock`. The `ship` case does not raise "a big change needs a plan"; the unread lock reads "which needs a plan unless only dependency versions change"; the hotfix case fails with "a big change needs a plan: it adds, deletes or renames the file fixed.txt", the earlier hotfix that develop lacks, and with only `.hooks/gitlab_ship.py` from b7fa64771 its GitLab step fails the same way. The 10 bump shapes pass on b7fa64771. The rule was also run on this repository's last 9 `uv.lock` commits: the 8 that keep their line count pass, and the one whose wheel list changed needs a plan.
Execution: One builder, this session; each fix starts with its failing test on b7fa64771; focused tests, ruff, ruff format, pyrefly and Semgrep `performance.yaml` on the changed hooks; then a rebase onto the newest develop and, together, `hook_work.py --base origin/develop --case <installed project>`, `challenge --local` until the review is clean, and `check --base origin/develop --plan-stage Complete`.

## Risks + recovery

A real bump that also adds a transitive package or a wheel, or that changes one of the seven unread lock formats, now needs a plan. Recovery: that is the rule the issue and the coordinator ask for; the plan is the way through.

## ux_reference

N/A — no visible UI.

## Verification

Result: Pending
Evidence: Pending
Retro: Pending
E2E: N/A — no user journey changes.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
