# The version-only waiver ends at a changed lock source and compares a hotfix with its target

Status: Draft

## Outcome + scope

(1) The version-only dependency waiver from #1211 takes a lock file change only when the file keeps its lines, and every changed line differs only in version numbers, hashes, and the two-character folders, sizes and upload times that a registry gives each released file. A changed line that holds a URL or changes more than its version numbers counts only inside a package entry whose own version, outside any URL, also changed: the line itself, else the nearest entry around it by indentation, else its blank-line block, never the whole file. A changed registry, source or URL line, an added or removed package line, a hash that changes at the same version, and a binary lock that cannot be read each end the waiver, so `check` and `ship --stage ready` ask for the plan and the review (#1257). (2) For a hotfix pull request into the default branch, `ship` judges the waiver against the pull request's target branch, not the shipping branch, so a dependency-only hotfix into main is not asked for a plan while an earlier hotfix still waits to join develop (#1257). Non-goals: a reader per lock format; the rule reads lines, version numbers and hashes, the same for every lock file.
Journeys: N/A — check and ship output; no user screen.

## Sources + coverage

Sources: hard-eng issue #1257, read in full; the coordinator's message of 2026-12-13 and the common builder brief, read in full.
Reviewer: [TODO: second reader result]
Deliverables: None
- #1257 a lock change whose sources move at the same versions keeps the plan and the review: In scope — a lock change whose registry, source or URL changes at the same version, whose hash changes at the same version, that adds or removes a package line, or that is a binary lock, needs a plan
- #1257 the waiver takes only version, integrity or checksum lines of packages whose version changed: In scope — a lock change that only moves versions, with the URLs, integrity and checksum lines of those packages, still needs no plan
- #1257 a hotfix is compared with the PR's resolved target: In scope — a version-only hotfix into the default branch ships with no plan while an earlier hotfix still waits to join the shipping branch
- #1257 no hook gets slower: In scope — no hook gains work

## Repository context

Owners: `.hooks/dependency_versions.py` (`changed_only_versions`, and the new line rule for lock files), `.hooks/ship_scope.py` (`ship_size`, `plan_scope`), `.hooks/ship_actions.py` (`pass_review`), `.hooks/shipping.py` (`Shipment` gains the hotfix target, which `verify` sets; `Shipment.base` is the shipping branch, so `pass_review` cannot use it), `.hooks/ship_record.py` (`route` reads the hotfix test from one new `is_hotfix`, which `verify` also calls, so a normal ship makes no added `gh` or git call). Read only: `.hooks/change_size.py` (`bump_with_notes`).
Same cause: `changed_only_versions` returns True for any lock file that existed before and after ("a lock file may change freely"), so no line of a lock file is read; and `ship_size` takes its comparison point from the shipping branch, though `plan_scope` already knows the pull request's route and target. The search for other places with the same cause found `bump_with_notes` (`check`, through `validate_plans`), `debt_change.dependency_bump` (`ship`) and `ship_status.reviewed`; all three reach `changed_only_versions`, so the one line rule covers them. `ship_status.reviewed` keeps the shipping branch as its point: it is a local status line with no pull request, so it cannot know the route.
Single source: `dependency_versions` owns what counts as a version-only change, for manifests and now lock files; `ship_scope.ship_size` owns the comparison point `ship` uses.
Escaped bug: the fault is on develop b7fa64771. The tests of the waiver wrote lock files whose lines differ only in version numbers, so no test changed a lock source, a hash at the same version, or a package line, and no test shipped a hotfix whose target differs from the shipping branch. The new cases change each of these, and fail on b7fa64771.
Decision: a binary lock ends the waiver, because its lines cannot be read; Bun writes text `bun.lock` files by default — coordinator, "The waiver may take only version, integrity or checksum lines of packages whose version changed.", 2026-12-13
Decision: a lock change that adds or removes a package line ends the waiver, as such a line is not a version, integrity or checksum line; a bump whose release has a different wheel or file list also adds or removes lines, so it needs a plan — coordinator, "The waiver may take only version, integrity or checksum lines of packages whose version changed.", 2026-12-13
Decision: a checksum with no version in its own entry, as in a CocoaPods `SPEC CHECKSUMS` list, ends the waiver, because the rule cannot tie it to a package whose version moved — coordinator, "The waiver may take only version, integrity or checksum lines of packages whose version changed.", 2026-12-13
Decision: only the waiver's comparison moves to the hotfix target; the size verdict keeps the shipping branch, so no other hotfix changes what `ship` asks for — coordinator, "the waiver compares a hotfix with the shipping branch, not the PR's resolved target.", 2026-12-13

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message of 2026-12-13: "Build #1257 now: new branch `fix/bump-waiver-sources` from origin/develop b7fa64771, failing test first for each, own commits, Complete, review, hook work, PR into develop."

## Acceptance + steps

- [ ] Regression: a lock change whose registry, source or URL changes at the same version, whose hash changes at the same version, that adds or removes a package line, or that is a binary lock, needs a plan → `tests/test_dependency_versions.py::test_a_lock_change_beyond_versions_needs_a_plan`, `tests/test_dependency_versions.py::test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan`, fixing `.hooks/dependency_versions.py`
- [ ] Logic: a lock change that only moves versions, with the URLs, integrity and checksum lines of those packages, still needs no plan → `tests/test_dependency_versions.py::test_a_lock_bump_with_its_urls_and_hashes_needs_no_plan`
- [ ] Regression: a version-only hotfix into the default branch ships with no plan while an earlier hotfix still waits to join the shipping branch → `tests/test_ship_routes.py::test_a_version_only_hotfix_is_judged_against_its_target`, fixing `.hooks/ship_scope.py`, `.hooks/ship_actions.py`, `.hooks/shipping.py` and `.hooks/ship_record.py`
- [ ] Logic: no hook gains work → N/A — counted, not a test: `hook_work.py --base origin/develop`; result in Verification

## Baseline + execution

Result: Passed
Evidence: On develop b7fa64771 with the new tests: the 13 lock refusal cases (npm source and hash at the same version, npm source with a bump, bun registry, Cargo checksum, uv index and pub hash at the same version, an added npm package, an npm tarball that moves while its version stays, a second npm package, Cargo package or Go module whose hash changes at its same version beside a bump, and a CocoaPods checksum list) and the binary lock case pass the waiver and fail the test (14 failed, each "DID NOT RAISE"); the 6 bump shapes (npm, bun, Cargo, uv with the file folders, size and upload time of a real uv bump, pub, Go) pass. The hotfix case fails with "a big change needs a plan: it adds, deletes or renames the file fixed.txt", the earlier hotfix that develop lacks.
Execution: One builder, this session; each fix starts with its failing test on b7fa64771; focused tests, ruff, ruff format, pyrefly and Semgrep `performance.yaml` on the changed hooks; then, together, `hook_work.py --base origin/develop`, `challenge --local` until the review is clean, and `check --base origin/develop --plan-stage Complete`.

## Risks + recovery

A real bump that also adds a transitive package now needs a plan. Recovery: that is the rule the issue asks for; the plan is the way through.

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
