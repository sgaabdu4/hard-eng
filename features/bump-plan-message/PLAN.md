# The size reason for a dependency file names the version-only exception

Status: Ready

## Outcome + scope

When a change is big because it changes a dependency manifest or lockfile, the size reason says that the file needs a plan unless only dependency versions change, in place of "which always needs a plan" (#1211). Every other protected file, such as a workflow or a gate configuration, keeps "which always needs a plan". Non-goals: a new message for a version-only change beside a plan (#1211's second suggestion, set aside in the Decision below). The PR closes #1211, as the coordinator asked ("Closes #1211"); the report names the waiting suggestion so the coordinator can keep or file it.
Journeys: N/A — one line of check output; no user screen.

## Sources + coverage

Sources: hard-eng issue #1211, read in full; the coordinator's message of 2026-12-12 and the common builder brief, read in full.
Reviewer: A second reader read only the issue, the coordinator's message and this plan. It found 8 items. Repaired: the plan now records that the PR closes #1211 at the coordinator's word while the second suggestion waits; the tests/ search for the old text; the Complete gate in Verification; Same cause names `bump_with_notes` beside its caller; the Baseline and hook_work commits are named. Declined: a `bun.lock` case, as `bun.lock` is in `DEPENDENCY_MANIFEST_FILES` and takes the same `_is_dependency_file` path as the tested `uv.lock`; a test that an unprotected `Cargo.toml` stays small, as that behavior is unchanged from develop; the delivery steps (pr-text, PR, head), which the Delivery lines and the ship step own; the "user" role on the Later row, which is the form's word for the person who directs the work, here the coordinator.
Deliverables: None
- #1211 the reason for a dependency file names the version-only exception: In scope — a dependency manifest or lockfile reads "which needs a plan unless only dependency versions change"
- #1211 every other protected file keeps its reason: In scope — a workflow file still reads "which always needs a plan"
- #1211 a version-only change beside a plan says no plan is needed: Later — user, the coordinator's message of 2026-12-12: "Change only the reason for dependency manifests and lockfiles, as the issue suggests; every other protected file keeps its text."

## Repository context

Owners: `.hooks/change_size.py` (`_file_reason`, `_is_dependency_file`), `.hooks/project_files.py` (`DEPENDENCY_MANIFEST_FILES`, and the lock and version-read manifest names moved here), `.hooks/dependency_versions.py` (`READERS`, which reads the moved names).
Review: the first review found that `deno.json`, `deno.jsonc` and `requirements*.txt` have no version reader, so the exception would be false for them; repaired with a test. The second review found that the reason loaded `dependency_versions`, with its regexes, for any protected file such as a workflow; the names now live in `project_files`, which `change_size` already imports.
Review declined: `.hooks/ship_scope.py:208` `.hooks/ship_scope.py:209` `.hooks/ship_scope.py:210` `.hooks/ship_scope.py:212` `.hooks/ship_actions.py:843` `.hooks/challenge.py:951` `.hooks/deliver.py:133` `ship` judges size alone and refuses a version-only bump with no plan that `check` takes :: develop refuses it the same way; a waiver would carry through the ship size check, its review gate and its help text, a behavior change the coordinator kept out ("Change only the reason for dependency manifests and lockfiles"); the report names it as the open part
Same cause: `_file_reason` gives every protected path the same reason, "which always needs a plan", though `dependency_bump_needs_no_plan`, through `bump_with_notes`, lets a version-only change of a dependency file through with no plan.
Single source: `project_files.VERSION_MANIFESTS` names each manifest the version-only rule reads once, with the dependency paths its check masks; `project_files` builds `VERSION_READ_FILES` and `DEPENDENCY_MANIFEST_FILES` from it and the lock names; `dependency_versions` picks a parser by file suffix, so no manifest is listed twice. The table is written as plain literals, so loading `project_files` runs no extra calls in any hook.
Review declined: `.hooks/change_size.py:102` `.hooks/ship_scope.py:208` `ship` prints the new reason when it refuses a version-only bump with no plan :: the `ship` result is develop's; only its message differs, and the `ship` part is reported to the coordinator as open
Decision: the change keeps to the reason text; a separate message for a version-only change beside a plan waits — coordinator, "Change only the reason for dependency manifests and lockfiles, as the issue suggests; every other protected file keeps its text.", 2026-12-12

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message of 2026-12-12: "Failing test first. Change only the reason for dependency manifests and lockfiles, as the issue suggests".

## Acceptance + steps

- [x] Regression: a dependency manifest or lockfile reads "which needs a plan unless only dependency versions change", and a workflow file still reads "which always needs a plan" → `tests/test_change_size.py::test_big_change_still_needs_a_plan_and_names_why`, fixing `.hooks/change_size.py`
- [x] Logic: only a lock file or a manifest that the version-only rule reads names the exception; `deno.json`, `deno.jsonc` and `requirements.txt` keep "which always needs a plan" → `tests/test_change_size.py::test_a_protected_file_names_the_version_only_exception_only_where_the_bump_rule_reads_it`
- [ ] Logic: the reason and the version-only rule read one list of manifest names; each version-only bump still needs no plan → `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone`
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
Evidence: The two changed cases failed on develop (2 failed, 8 passed in the selected tests), then `tests/test_change_size.py` 82 passed with the fix, and 82 passed again after the rebase onto develop 126fb2cbb; ruff, ruff format, pyrefly and Semgrep `performance.yaml` passed on `.hooks/change_size.py`, which stays at 1000 lines. A search of tests/ for "always needs a plan" found 3 hits: the `uv.lock` and `package.json` cases now expect the new reason, and the workflow case keeps the old one. After review round 1: the new reason cases failed 3 of 7 on the code before that fix, then passed. After review round 2: the pin test failed before the move (no `VERSION_MANIFESTS`), then passed. After review round 3, one list of manifest names, rebased onto develop af0621e66 at e5c47680a: dependency versions, change size and project files 160 passed; Semgrep `performance.yaml` clean on the three changed hooks; `DEPENDENCY_MANIFEST_FILES` keeps its 29 names; `hook_work.py --base origin/develop` against af0621e66: pre-push and guard counts equal, session 257,605 calls against 257,411, inside its 998-call noise, with equal imports and regex compiles; each hook says "counts head <= base: yes" and the CPU difference is inside the control band. Earlier final runs on c092f0f73, rebased onto develop 710100a8b: change size, dependency versions, ship routes and project files 180 passed; ruff, ruff format and Semgrep `performance.yaml` clean on `change_size.py`, `dependency_versions.py` and `project_files.py`; pyrefly on those files names only the existing empty-list line in `dependency_versions.py`, which the gate's type check passes; `change_size.py` stays at 1000 lines. `hook_work.py --base origin/develop` against 710100a8b: pre-push and guard counts equal, session 258,040 calls against 257,984, inside its 234-call noise, with equal imports and regex compiles; each hook says "counts head <= base: yes" and the CPU difference is inside the control band; Stop found nothing to check.
Retro: (1) Fault on develop: every protected path got "which always needs a plan", though a version-only dependency change needs no plan → `tests/test_change_size.py::test_big_change_still_needs_a_plan_and_names_why`. (2) A first edit put the dependency test ahead of the protected test, which would have made an unprotected `Cargo.toml` edit big; the reason now sits inside the protected branch. (3) The first fix named the exception for every protected dependency file, though the version rule reads no `deno.json` or `requirements.txt`; the review caught it → `tests/test_change_size.py::test_a_protected_file_names_the_version_only_exception_only_where_the_bump_rule_reads_it`. (4) A `ship` waiver grew into the review gate and help text, past the coordinator's scope; it was taken out and declined, and the open part goes to the coordinator. (5) The reason first loaded the version parsers for every protected file; the names moved to `project_files`.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
