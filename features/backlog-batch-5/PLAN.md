# Backlog batch 5: two blockers and two false stops

Status: Ready

## Outcome + scope

Four open issues each get a test that fails on develop and a fix at the owner of the fault: #1356 (`check` in a read-only Git folder), #1378 (a damaged entry in the shared tool store), #1455 (the history secret scan with no base) and #1428 (release flow steps in a project that owes a debt cut). Non-goals: a real sandbox run; moving the shared tool store; any new check, option or dependency.
Journeys: N/A — no person uses a screen or a message here; each fix changes a check, a printed line or a stored state file.

## Sources + coverage

Sources: the coordinator's builder brief of 20 Dec 2026 for this batch, read in full; issue #1356 (body), read in full; issue #1378 (body), read in full; issue #1455 (body and its two comments), read in full; issue #1428 (body and its acceptance list), read in full.
Reviewer: A second reader read only the five sources and the first version of this plan. It found 20 missing items: the #1378 forms (Python environments, a lost `entry_points.txt`) and "the gate runs"; the #1455 forms of comments 1 and 2 and the local backup branches; the owner's order to cut the open issue count; and the brief's working ends. It found 7 rows with a wrong status: hook work and the "clear message" ask, which the brief puts off; `hard-eng/ship`, the hooks folder, the full disk and the `.gitleaksignore` rows, which rested on no source words. It found 11 rows whose line did not prove them, and 11 acceptance lines with no source for their rule. Each now has a row, a split row, a `Later — coordinator` row with the brief's words, or a line that cites its source; the base-history secret joined the #1455 test.
Deliverables: None

- Brief, the owner's order that the open issue count goes down: In scope — gives, for each issue, which faults are gone and which stay open
- #1356 end (a), `check` starts and finishes with a read-only Git folder: In scope — a full check in a checkout whose Git folder is read-only runs its gate and passes
- #1356 end (b), pre-push and `ship` read the same lock and pass record that `check` wrote, in both places: In scope — outside the sandbox, the check lock, the Stop reader, `ship` status and pre-push read the lock and the pass record that the sandboxed check wrote
- #1356 end (c), where the Git folder takes the write, nothing changes, same place: In scope — a Git folder that takes the write keeps the lock, and no second folder appears
- #1356 end (c), same file reads, same process starts: In scope — `state_path` starts the same Git process and opens the same files; the one added step is a status read of the moved lock's path
- #1356 end (d), the second place is used only when the Git folder refuses the write: In scope — a lock open that the Git folder refuses with EACCES (chmod), EPERM (Seatbelt) or EROFS (read-only mount) moves the lock
- #1356 end (d), the second place is writable in a stock workspace-write sandbox: In scope — moves the lock to `.hard-eng/git-state` in the checkout
- #1356 end (d), keyed by the checkout so two checkouts never share a record: In scope — a second worktree of the same repository reads no pass from it
- #1356, "no lost lock between two checks in one checkout": In scope — once the lock has moved, later runs in that checkout, also outside the sandbox, use the moved lock
- #1356, "no weaker check, no skipped gate": In scope — a failed check outside the sandbox removes that pass, so the next push runs the full check
- #1356 state `hard-eng-check.lock`: In scope — the check lock, the Stop reader
- #1356 state `hard-eng-passed`: In scope — the pass record that the sandboxed check wrote
- #1356 state `hard-eng-installed`: In scope — the install record sits beside the lock, so it moves with it
- #1356 state `hard-eng-gate-times.json`: In scope — a refused write of the gate times record is skipped
- #1356, the branch check record in the shared Git folder, which the read-only fixture also found: In scope — a refused write of the branch check record is skipped
- #1356 state `hard-eng-cited-runs`: In scope — a plan that cites a passing CI run is still accepted
- #1356 state `hard-eng/ship`: In scope — `ship` keeps its records in the Git folder as now
- #1356 state, Git's own hooks folder (read only): In scope — `hook_chain` only reads Git's hooks folder
- #1356, "Each linked worktree keeps its own state, as now.": In scope — a second worktree of the same repository reads no pass from it
- #1356, "a missing record gives the same result as today": In scope — the existing pass-record misses still run the full check
- #1356, "An older pushed revision that reads the old place still works.": In scope — the Git folder holds no pass record
- #1356, "No added hook work on the standard hook case" (coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1356, "Prove it with a real sandbox run with no extra writable folder, red before the fix and green after." (coordinator ruling, 20 Dec 2026, brief: "Not in scope: a real sandbox run (say so as not checked)."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1378, "before use, find a store package folder that lacks its metadata file and rebuild that one entry, with one clear printed line": In scope — the next use removes each store entry that holds a package folder with no `METADATA`
- #1378 form, an unpacked package that lost `METADATA` ("182 of 298 unpacked packages"): In scope — an unpacked package or a Python environment
- #1378 form, a Python environment that lost `METADATA` ("37 of 41 Python environments"): In scope — an unpacked package or a Python environment
- #1378 form, a package that lost another file, such as `entry_points.txt`, and kept `METADATA` (coordinator ruling, 20 Dec 2026, brief: "Smallest fix: before use, find a store package folder that lacks its metadata file"): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1378, "Do not move the store: older Hard Eng revisions read the same folder and must keep working.": In scope — the store stays in its folder
- #1378, "remove one metadata file; the next use rebuilds that entry": In scope — the next use removes each store entry that holds a package folder with no `METADATA`
- #1378, "and the gate runs": In scope — uv builds a removed entry again on its next run
- #1378, "a whole store costs no extra file read beyond one check that you can name": In scope — an intact store costs one stamp read
- #1378, "Keep long-lived tool data out of the temp folder on macOS" (coordinator ruling, 20 Dec 2026, brief: "Do not move the store"): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1378, "Fail with a clear message, never with "no report"" (coordinator ruling, 20 Dec 2026, brief: "Smallest fix: before use, find a store package folder that lacks its metadata file"): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1378, "Add a test that removes one METADATA file and proves the next run repairs it or names the fault.": In scope — the next use removes each store entry that holds a package folder with no `METADATA`
- #1455, "`adopt` passes its base": In scope — `adopt` loads its gates with the update base it knows, and with every group as before
- #1455 form, `adopt` ("`adopt` could not finish locally after an update"): In scope — `adopt` loads its gates with the update base it knows
- #1455 form, a whole check, a run with no plan stage, and `check --plan-stage Complete --full` with no `--base` (comments 1 and 2): In scope — with no base, the history scan reads the commits from the default branch point to HEAD
- #1455 form, a quick check with a plan stage and no `--base` (comment 1, "is narrowed"): In scope — a check with a plan stage and no `--base` keeps the base that `plans.plan_base` gives
- #1455, "with no base the scan starts from the default branch point": In scope — with no base, the history scan reads the commits from the default branch point to HEAD
- #1455, "the scanned range is printed": In scope — prints one line that names the range
- #1455, "an old secret on another remote branch does not fail `adopt` or a whole check of this branch": In scope — an old secret on another remote branch, or in the base history, does not fail the no-base scan of this branch
- #1455, "a secret on this branch still fails": In scope — a secret on this branch still fails it
- #1455 comment 2, "print one line that names the scanned range and the step": In scope — prints one line that names that range and the `--base` step
- #1455, "An old hit in the base history goes to its `.gitleaksignore` line. It never turns every run red.": In scope — an old secret on another remote branch, or in the base history, does not fail the no-base scan of this branch
- #1455, "other sessions' local backup branches": In scope — a local-only branch stays outside the range
- #1428, "When a cut is owed, the steps say to join the flow change to the next pull request that pays it, with the number.": In scope — a project that owes a cut gets steps that name the number and put the flow change in the PR that pays it
- #1428, "port them as a test commit and a fix commit if they still fit; do not merge that branch": In scope — the test of `fix/rolling-c-1217` (`9dc336f45`) and its fix (`122a33b07`), ported
- #1428 acceptance 1, "A test builds that project and reads the printed text.": In scope — a project that owes a cut gets steps that name the number
- #1428 acceptance 2, "A project that owes no cut gets the present steps.": In scope — a project that owes no cut, or whose debt file does not parse, gets the present steps
- #1428 acceptance 3, "No change to which PRs the debt rule counts or to the size of the cut.": In scope — `.hooks/debt.py` is unchanged
- #1428, "State the order for a project that also waits for a Hard Eng update": In scope — the Hard Eng update PR first, as it owes no cut
- Brief, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines": In scope — no new module, check, option or dependency
- Brief, "No check becomes weaker. Name the tests that prove the old stops still stop.": In scope — the old stops still stop
- Brief, "No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — no suppression, skip marker, ignore comment, allowlist entry or baseline
- Brief, "No hook becomes slower." (coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, "Added work is allowed only when it is the fix itself and runs only in the fixed case": In scope — the one added step is a status read of the moved lock's path
- Brief, "Every line that a fix prints has a test of its words.": In scope — each printed line is asserted word for word
- Brief, "Where an issue names more than one form": In scope — an unpacked package or a Python environment
- Brief, "No code comment unless one terse line of "why" is needed. Never rewrite a whole file": In scope — no code comment
- Brief, "No project, client or person name and no local path": In scope — no project, client or person name and no local path
- Brief, "Remove dead old code only in the functions you touch": In scope — no old code removed
- Brief, "A failing assertion must not print a mapping built from the process environment": In scope — no assertion prints a mapping built from the process environment
- Brief, the escaped-bug step of `he-learn` at the smallest scope: In scope — each regression test failed on the unchanged code
- Brief, "If a red test cannot be made for an issue because the fault is already gone, do not change code for it.": In scope — each regression test failed on the unchanged code
- Brief, "One issue, one test commit, one fix commit." and "at most 30 commits": In scope — one test commit and one fix commit for each issue
- Brief, "check the size of each file you change": In scope — each changed file stays at or under 1,000 lines
- Brief, "Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete" and "Do not run the rest shard" (coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, "Say in your report which fixes touch code that a hook runs": In scope — the report names each fix that touches a hook path

## Repository context

Owners: `.hooks/project_files.py` (`state_path`, moved here from `process_group.py`, which is at the 1,000-line limit; `open_check_lock`; `unless_refused`; `shared_tool_folder`), `.hooks/process_group.py` (`check_lock_file`, `passed_minutes`, `lock_and_pass`), `.hooks/branch_cache.py`, `.hooks/gate_times.py`, `.hooks/plan_ci_run.py`, `.hooks/push_text.py`, `.hooks/ship_status.py`, `.hooks/worktree_cleanup.py` (#1356); `.hooks/project_files.py` and `.hooks/tool_setup.py` (`provision_tools`) (#1378); `.hooks/gitleaks_scan.py` (`new_commits_command`) and `.hooks/gate_runner.py` (`adopt`) (#1455); `.hooks/release_deploys.py` (`move_steps`, `release_hits`) (#1428). Real uv results for #1378 are in the builder's log, outside the repository.
Same cause: #1356 → every write that `check` makes in the Git folder: the lock and the files beside it (pass and install records) move with the lock; the branch check record, the gate times record and the cited-run record are caches, so a refused write skips them; `hard-eng/ship` is written only by `ship`, outside the sandbox. #1378 → `uv cache clean <package>` and `uvx --refresh --reinstall` were tried on a damaged scratch cache and repair nothing (no effect); removing the damaged `archive-v0` entry helped. #1455 → the three callers of `new_commits_command` get the same range; #297 kept local-only refs out (helped) and stays. #1428 → `fix/rolling-c-1217` (`122a33b07`, `9dc336f45`) was never merged; ported here, with the cut computed in `release_deploys.py` because `debt.py` is near its size limit.
Single source: the read-only error codes → `project_files.unless_refused`, shared by the lock and the three cache writes; the second place → `project_files.GIT_STATE`, shared with `worktree_cleanup`; the default branch point → `plans.default_branch_point`, reused; the cut size → `debt.Record.allowed` and `counted`, reused.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [ ] Regression: a full check in a checkout whose Git folder is read-only runs its gate and passes (issue #1356, "Codex keeps the project's `.git` folder read-only inside its writable root"); outside the sandbox, the check lock, the Stop reader, `ship` status and pre-push read the lock and the pass record that the sandboxed check wrote, and the Git folder holds no pass record, so an older revision that reads only the Git folder runs the full check, as a missing record does today; a second worktree of the same repository reads no pass from it; a failed check outside the sandbox removes that pass, so the next push runs the full check → `tests/test_push_reuse.py::test_a_check_with_a_read_only_git_folder_keeps_one_lock_and_pass_for_the_push`; fixed files `.hooks/project_files.py`, `.hooks/process_group.py`, `.hooks/branch_cache.py`, `.hooks/gate_times.py`
- [ ] Regression: a lock open that the Git folder refuses with EACCES (chmod), EPERM (Seatbelt) or EROFS (read-only mount) moves the lock to `.hard-eng/git-state` in the checkout, inside the sandbox's writable root (issue #1356: the sandbox keeps `.git` read-only "inside its writable root"; brief: "only when the Git folder refuses the write"); a Git folder that takes the write keeps the lock, and no second folder appears → `tests/test_push_reuse.py::test_only_a_git_folder_that_refuses_the_lock_moves_it_to_the_checkout`
- [ ] Regression: a full disk at the lock still stops the check (brief: "No check becomes weaker") → `tests/test_push_reuse.py::test_a_full_disk_at_the_lock_still_stops_the_check`
- [ ] Logic: once the lock has moved, later runs in that checkout, also outside the sandbox, use the moved lock, so two checks in one checkout share one lock (issue #1356: "no lost lock between two checks in one checkout") → `tests/test_push_reuse.py::test_a_check_with_a_read_only_git_folder_keeps_one_lock_and_pass_for_the_push`
- [ ] Logic: `state_path` starts the same Git process and opens the same files; the one added step is a status read of the moved lock's path, which opens no file (brief, end (c)) → N/A — the coordinator counts opens and process starts with `hook_work.py`
- [ ] Logic: the install record sits beside the lock, so it moves with it; a refused write of the gate times record is skipped; a refused write of the branch check record is skipped; both are caches, so the check still runs every gate (issue #1356: "with no weaker check, no skipped gate") → `tests/test_push_reuse.py::test_a_check_with_a_read_only_git_folder_keeps_one_lock_and_pass_for_the_push`
- [ ] Regression: a plan that cites a passing CI run is still accepted when the Git folder refuses the cited-run record → `tests/test_plan_ci_proof.py::test_a_read_only_git_folder_accepts_a_passing_run_without_its_record`; fixed file `.hooks/plan_ci_run.py`
- [ ] Regression: worktree cleanup counts `.hard-eng/git-state` as Hard Eng's own state → `tests/test_worktree_cleanup.py::test_the_check_state_of_a_read_only_git_folder_leaves_no_kept_file`; fixed file `.hooks/worktree_cleanup.py`
- [ ] Logic: `ship` keeps its records in the Git folder as now, because it runs outside the sandbox (issue #1356: "Pre-push and ship, which run outside the sandbox"); `hook_chain` only reads Git's hooks folder (issue #1356: "read only, by `hook_chain`") → N/A — no code changes on those paths
- [ ] Logic: the existing pass-record misses still run the full check → `tests/test_push_check.py::test_the_push_check_runs_when_the_pass_does_not_cover_the_pushed_commit` and `tests/test_stop_reuse.py::test_a_stop_runs_its_check_when_no_full_pass_covers_it`, unchanged and passing
- [ ] Regression: the next use removes each store entry that holds a package folder with no `METADATA`, in an unpacked package or a Python environment (issue #1378: "182 of 298 unpacked packages and 37 of 41 Python environments"), and prints one line that names them; an intact entry stays, and the store stays in its folder → `tests/test_tool_store_repair.py::test_a_store_entry_without_its_metadata_is_removed_on_the_next_use`; fixed files `.hooks/project_files.py`, `.hooks/tool_setup.py`
- [ ] Logic: an intact store costs one stamp read a day: a fresh stamp skips the scan, and a stamp a day old, or none, starts it (brief: "a whole store costs no extra file read beyond one check that you can name"; the scan reads folders and file status, and opens no file) → `tests/test_tool_store_repair.py::test_an_intact_store_costs_one_stamp_read_a_day`
- [ ] Logic: uv builds a removed entry again on its next run, so the gate runs, also in an older Hard Eng revision that shares the store (brief: "the next use rebuilds that entry and the gate runs") → N/A — the test suite calls no package index; the builder ran real uv 0.14.0 on a scratch cache with five inputs, and the result of each matched this rule (log outside the repository)
- [ ] Regression: with no base, the history scan reads the commits from the default branch point to HEAD and prints one line that names the range; with no default branch point, or a base that does not resolve, it scans every remote branch, tag and HEAD as before and prints one line that names that range and the `--base` step (issue #1455 comment 2: "print one line that names the scanned range and the step") → `tests/test_current_files_gitleaks.py::test_with_no_base_the_history_scan_starts_at_the_default_branch_point`; fixed file `.hooks/gitleaks_scan.py`
- [ ] Regression: an old secret on another remote branch, or in the base history, does not fail the no-base scan of this branch; a secret on this branch still fails it → `tests/test_current_files_gitleaks.py::test_an_old_secret_on_another_remote_branch_does_not_fail_this_branch`
- [ ] Regression: `adopt` loads its gates with the update base it knows, and with every group as before → `tests/test_check_controls.py::test_adopt_loads_its_gates_with_the_base_it_knows`; fixed file `.hooks/gate_runner.py`
- [ ] Logic: a check with a plan stage and no `--base` keeps the base that `plans.plan_base` gives → N/A — unchanged code
- [ ] Logic: a named base keeps its range, an unknown base still scans every commit a push can carry, and a local-only branch stays outside the range (brief: "No check becomes weaker") → `tests/test_current_files_gitleaks.py::test_history_scan_covers_only_commits_a_known_base_lacks`, `test_full_history_scan_skips_private_refs_and_keeps_detached_head` and `test_the_history_scan_covers_remote_branches_and_tags`
- [ ] Regression: a project that owes a cut gets steps that name the number and put the flow change in the PR that pays it, in this order: the Hard Eng update PR first, as it owes no cut, then the flow change, then the join of the release branch into `develop`, which the present steps already give; a project that owes no cut, or whose debt file does not parse, gets the present steps (the ported test's rows, brief: "port them … if they still fit"); the number is the cut that HE-DEBT-SHRINK-ONLY asks of the next counted PR, and `.hooks/debt.py` is unchanged (issue #1428 acceptance 1 to 3) → `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`; the test of `fix/rolling-c-1217` (`9dc336f45`) and its fix (`122a33b07`), ported; fixed file `.hooks/release_deploys.py`
- [ ] Logic: the old stops still stop: a full disk at the lock, the pass-record misses, an unknown history base, a secret on this branch, an intact store entry, and a project that owes no cut → `tests/test_push_reuse.py::test_a_full_disk_at_the_lock_still_stops_the_check`, `tests/test_push_check.py::test_the_push_check_runs_when_the_pass_does_not_cover_the_pushed_commit`, `tests/test_current_files_gitleaks.py::test_history_scan_covers_only_commits_a_known_base_lacks`, `tests/test_current_files_gitleaks.py::test_an_old_secret_on_another_remote_branch_does_not_fail_this_branch`, `tests/test_tool_store_repair.py::test_a_store_entry_without_its_metadata_is_removed_on_the_next_use` and `tests/test_release_deploys.py::test_a_production_project_based_on_its_default_branch_fails`
- [ ] Logic: each printed line is asserted word for word: the moved range, the fallback range with its `--base` step, the store repair line and the release flow steps → `tests/test_current_files_gitleaks.py::test_with_no_base_the_history_scan_starts_at_the_default_branch_point`, `tests/test_tool_store_repair.py::test_a_store_entry_without_its_metadata_is_removed_on_the_next_use` and `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`
- [ ] Logic: no new module, check, option or dependency; no suppression, skip marker, ignore comment, allowlist entry or baseline; no code comment; no project, client or person name and no local path; no old code removed; no assertion prints a mapping built from the process environment → N/A — the static and quick checks and the coordinator's review of the diff
- [ ] Logic: one test commit and one fix commit for each issue, after this plan; each regression test failed on the unchanged code, and its failing output is in the builder's log; at most 30 commits; each changed file stays at or under 1,000 lines → N/A — the builder runs `plan_order.order_problem`, which must print `order: None`, and counts the lines of each changed file
- [ ] Logic: the report names each fix that touches a hook path, and gives, for each issue, which faults are gone and which stay open → N/A — the builder's final report to the coordinator

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on the clean branch at develop `2d71740f2` passed with exit 0 (no package reads the change; the secret scan found no leak).
Execution: One builder, issues in the order above. For each issue a test commit that fails on the unchanged code, then a fix commit. Focused tests after each fix; static and quick once at the end; the commit order check. The coordinator runs `hook_work.py`, the rest shard, `challenge`, the Complete check, push and delivery.

## Risks + recovery

`process_group.py` is at the 1,000-line limit, so `state_path` moves to `project_files.py`, which every hook already imports; its callers import it from there. A checkout whose lock moved keeps its state in `.hard-eng/git-state` until that folder is removed; then the next run uses the Git folder again and finds no pass, which runs the full check. The store scan runs at most once a day, so damage made less than a day after a scan stays until the next scan. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — focused runs after each fix, then static and quick.
E2E: N/A — no user journey; each fix is proved by its unit or fixture test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — at task end. The escaped-bug step of HE Learn, at its smallest scope: each of the four faults passed every gate on develop, and its regression test at the test gate is the prevention, red on the unchanged code; no new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
