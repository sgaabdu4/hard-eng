# The size reason for a dependency file names the version-only exception

Status: Complete

## Outcome + scope

When a change is big because it changes a dependency manifest or lockfile, the size reason says that the file needs a plan unless only dependency versions change, in place of "which always needs a plan" (#1211). Every other protected file, such as a workflow or a gate configuration, keeps "which always needs a plan". `ship` asks the same version-only question as `check`, from the one rule: a version-only bump ships with no plan and no independent review, at `ship --stage ready` and in `ship --status`. Non-goals: a new message for a version-only change beside a plan (#1211's second suggestion, set aside in the Decision below). The PR closes #1211, as the coordinator asked ("Closes #1211"); the report names the waiting suggestion so the coordinator can keep or file it.
Journeys: N/A — one line of check output; no user screen.

## Sources + coverage

Sources: hard-eng issue #1211 with the coordinator's comment of 12 Dec, read in full; the coordinator's two messages of 2026-12-12 and the common builder brief, read in full.
Reviewer: A second reader read only the issue, the coordinator's message and this plan. It found 8 items. Repaired: the plan now records that the PR closes #1211 at the coordinator's word while the second suggestion waits; the tests/ search for the old text; the Complete gate in Verification; Same cause names `bump_with_notes` beside its caller; the Baseline and hook_work commits are named. Declined: a `bun.lock` case, as `bun.lock` is in `DEPENDENCY_MANIFEST_FILES` and takes the same `_is_dependency_file` path as the tested `uv.lock`; a test that an unprotected `Cargo.toml` stays small, as that behavior is unchanged from develop; the delivery steps (pr-text, PR, head), which the Delivery lines and the ship step own; the "user" role on the Later row, which is the form's word for the person who directs the work, here the coordinator.
Deliverables: None
- #1211 the reason for a dependency file names the version-only exception: In scope — a dependency manifest or lockfile reads "which needs a plan unless only dependency versions change"
- #1211 every other protected file keeps its reason: In scope — a workflow file still reads "which always needs a plan"
- #1211 ship asks the same question as check, from one place: In scope — `ship` takes a version-only bump with no plan and no independent review, as `check` takes it, and still refuses a big change that is not version-only
- #1211 a version-only change beside a plan says no plan is needed: Later — user, the coordinator's message of 2026-12-12: "Change only the reason for dependency manifests and lockfiles, as the issue suggests; every other protected file keeps its text."

## Repository context

Owners: `.hooks/change_size.py` (`_file_reason`, `_is_dependency_file`), `.hooks/project_files.py` (`DEPENDENCY_MANIFEST_FILES`, and the lock and version-read manifest names moved here), `.hooks/dependency_versions.py` (reads the moved names), `.hooks/ship_scope.py` (`delivery_scope`, the new `ship_size`), `.hooks/ship_actions.py` (`pass_review`), `.hooks/ship_status.py` (`reviewed`), `.hooks/deliver.py` (the `--plan` help). Read only: `.hooks/debt_change.py` (`dependency_bump`), `.hooks/challenge.py` (`shipping_note`, `checked_review`, which take a size verdict).
Review: the first review found that `deno.json`, `deno.jsonc` and `requirements*.txt` have no version reader, so the exception would be false for them; repaired with a test. The second review found that the reason loaded `dependency_versions`, with its regexes, for any protected file such as a workflow; the names now live in `project_files`, which `change_size` already imports.
Same cause: `_file_reason` gives every protected path the same reason, "which always needs a plan", though `dependency_bump_needs_no_plan`, through `bump_with_notes`, lets a version-only change of a dependency file through with no plan. `ship_scope.delivery_scope` and the ship review step (`shipping_note` → `checked_review`) ask only `size_verdict`, which has no version-only rule, so `ship` refuses the bump that `check` takes.
Single source: `project_files.VERSION_MANIFESTS` names each manifest the version-only rule reads once, with the dependency paths its check masks; `project_files` builds `VERSION_READ_FILES` and `DEPENDENCY_MANIFEST_FILES` from it and the lock names; `dependency_versions` picks a parser by file suffix, so no manifest is listed twice. The table is written as plain literals, so loading `project_files` runs no extra calls in any hook. `ship_scope.ship_size` is the one size verdict `ship` reads: `size_verdict`, and when that says big, `debt_change.dependency_bump`, which calls the same `bump_with_notes` that `check` calls; `delivery_scope`, `pass_review` and `ship --status` all pass that verdict in, and it prints nothing.
Review: the ship review found that `ship --status` ran before the step that loads the YAML runtime, so a `pubspec.yaml` bump on a host Python with no PyYAML stopped with an import error; the runtime step now runs before status too. It also found that `ship_size` loaded `debt_change` for a small change; the import now sits below the small-change return.
Review declined: `.hooks/ship_status.py:96` `.hooks/ship_scope.py:205` `ship --status` judges the working tree, so an uncommitted edit beside a committed bump asks for `challenge` :: develop's size check in `ship --status` reads the working tree the same way
Review declined: `.hooks/ship_scope.py:208` `.hooks/shipping.py:935` a stale local `origin/develop` can add upstream edits to the comparison :: develop's ship size check uses the same local base; a fetch, which `check` already does, fixes it
Review declined: `.hooks/ship_scope.py:209` `.hooks/change_size.py:423` `.hooks/dependency_versions.py:122` `tests/test_setup_rules.py:328` a lockfile replaced by a symlink to an identical lockfile earns the version-only waiver :: `check` takes the same change by the same rule on develop; a rare case outside this change
Review declined: `.hooks/ship_actions.py:846` `.hooks/challenge.py:952` `.hooks/ship_status.py:96` a recorded unresolved review on a version-only bump does not stop `ship ready` :: develop's review check skips any small change before it reads a stored review; a bump now takes the same path
Review declined: `.hooks/ship_actions.py:845` `.hooks/ship_scope.py:219` `ship ready` sizes the checkout twice, once for the plan and once for the review :: one extra size check on a `ship` command, never in a hook; passing the verdict through would change `Shipment`
Review declined: `.hooks/ship_scope.py:209` `.hooks/ship_scope.py:210` the bump check looks up the base and lists the changed files again after `size_verdict` :: it runs only when `size_verdict` already says big, on a `ship` command, never in a hook; reusing the listing would change the `size_verdict` signature in a file at its line limit
Decision: `ship` takes a version-only bump as `check` does — coordinator, "Make sure your #1211 fix covers ship too, with one shared decision (no second copy), and add a test that runs `delivery_scope` on a version-only bump.", 2026-12-12
Decision: the change keeps to the reason text and the ship decision; a separate message for a version-only change beside a plan waits — coordinator, "Change only the reason for dependency manifests and lockfiles, as the issue suggests; every other protected file keeps its text.", 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message of 2026-12-12: "Failing test first. Change only the reason for dependency manifests and lockfiles, as the issue suggests"; and the coordinator's later message of 2026-12-12: "Make sure your #1211 fix covers ship too, with one shared decision (no second copy)".

## Acceptance + steps

- [x] Regression: a dependency manifest or lockfile reads "which needs a plan unless only dependency versions change", and a workflow file still reads "which always needs a plan" → `tests/test_change_size.py::test_big_change_still_needs_a_plan_and_names_why`, fixing `.hooks/change_size.py`
- [x] Logic: only a lock file or a manifest that the version-only rule reads names the exception; `deno.json`, `deno.jsonc` and `requirements.txt` keep "which always needs a plan" → `tests/test_change_size.py::test_a_protected_file_names_the_version_only_exception_only_where_the_bump_rule_reads_it`
- [x] Logic: the reason and the version-only rule read one list of manifest names; each version-only bump still needs no plan → `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone`
- [x] Regression: `ship` takes a version-only bump with no plan and no independent review, as `check` takes it, and still refuses a big change that is not version-only → `tests/test_dependency_versions.py::test_ship_takes_a_version_only_bump_with_no_plan_or_review`, fixing `.hooks/ship_scope.py`, `.hooks/ship_actions.py` and `.hooks/ship_status.py`
- [x] Logic: an update branch with a project edit to `package.json` names the version-only exception → `tests/test_change_size.py::test_update_branch_needs_no_plan_for_files_the_update_wrote`

## Baseline + execution

Result: Passed
Evidence: `tests/test_change_size.py` on develop 6e3f195a8: 82 passed.
Execution: One builder, this session; reviews through `challenge`.

## Risks + recovery

An agent could read the new reason as leave to skip a plan for a dependency change that is not version-only. Recovery: the size rule still asks for the plan; only the text changes.

## ux_reference

N/A — no visible UI.

## Verification

Result: Passed
Evidence: The two changed cases failed on develop (2 failed, 8 passed in the selected tests), then `tests/test_change_size.py` 82 passed with the fix, and 82 passed again after the rebase onto develop 126fb2cbb; ruff, ruff format, pyrefly and Semgrep `performance.yaml` passed on `.hooks/change_size.py`, which stays at 1000 lines. A search of tests/ for "always needs a plan" found 3 hits: the `uv.lock` and `package.json` cases now expect the new reason, and the workflow case keeps the old one. After review round 1: the new reason cases failed 3 of 7 on the code before that fix, then passed. After review round 2: the pin test failed before the move (no `VERSION_MANIFESTS`), then passed. After the ship review round at fcae0c774: the ship test, now also checking `ship --status`, passed 3 of 3; the tests that reach the runtime step, ship status and ship routes (dependency versions, ship status, tool environment, poetry gates, git env, capture freshness, shard local, ship routes, merge refusal) 691 passed; ruff, ruff format, pyrefly and Semgrep `performance.yaml` clean on `deliver.py` and `ship_scope.py`. After the ship fix at 5356fe42f, on develop e861c421e: the ship test failed on the lock-only and manifest-plus-lock bumps with "a big change needs a plan", then all 3 cases passed; the tests that reach the ship and size code (dependency versions, change size, project files, ship routes, ship status, merge refusal, challenge, join merge, ship cleanup, ship freshness, ship review findings, merge landing, challenge carry, challenge delta, equal tree carry, plan runs, repointed old plans, delivered design, look carry) 1,138 passed; ruff, ruff format and pyrefly clean on the four ship files; Semgrep `performance.yaml` found nothing on the seven changed hook files. `hook_work.py --base origin/develop`, run against a newer develop (c6239c5) than the branch: counts equal on pre-push and guard and lower on session (257,611 against 257,617), each "counts head <= base: yes"; the CPU check read "no" for pre-push (+39.0 then -27.9 ms) and session (+33.6 then +78.9 ms, control -1.8 then +75.8 ms), which change sign between runs at equal calls; the final count runs at the merge slot, as the coordinator set. Earlier, after review round 3, one list of manifest names, rebased onto develop af0621e66 at e5c47680a: dependency versions, change size and project files 160 passed; Semgrep `performance.yaml` clean on the three changed hooks; `DEPENDENCY_MANIFEST_FILES` keeps its 29 names; `hook_work.py --base origin/develop` against af0621e66: pre-push and guard counts equal, session 257,605 calls against 257,411, inside its 998-call noise, with equal imports and regex compiles; each hook says "counts head <= base: yes" and the CPU difference is inside the control band. Earlier final runs on c092f0f73, rebased onto develop 710100a8b: change size, dependency versions, ship routes and project files 180 passed; ruff, ruff format and Semgrep `performance.yaml` clean on `change_size.py`, `dependency_versions.py` and `project_files.py`; pyrefly on those files names only the existing empty-list line in `dependency_versions.py`, which the gate's type check passes; `change_size.py` stays at 1000 lines. `hook_work.py --base origin/develop` against 710100a8b: pre-push and guard counts equal, session 258,040 calls against 257,984, inside its 234-call noise, with equal imports and regex compiles; each hook says "counts head <= base: yes" and the CPU difference is inside the control band; Stop found nothing to check.
Retro: (1) Fault on develop: every protected path got "which always needs a plan", though a version-only dependency change needs no plan → `tests/test_change_size.py::test_big_change_still_needs_a_plan_and_names_why`. (2) A first edit put the dependency test ahead of the protected test, which would have made an unprotected `Cargo.toml` edit big; the reason now sits inside the protected branch. (3) The first fix named the exception for every protected dependency file, though the version rule reads no `deno.json` or `requirements.txt`; the review caught it → `tests/test_change_size.py::test_a_protected_file_names_the_version_only_exception_only_where_the_bump_rule_reads_it`. (4) Fault on develop: `ship` judged size alone, at its plan check and its review check, and refused a version-only bump that `check` took; a first waiver at the plan check alone missed the review check → `tests/test_dependency_versions.py::test_ship_takes_a_version_only_bump_with_no_plan_or_review`. (5) The reason first loaded the version parsers for every protected file; the names moved to `project_files`.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
