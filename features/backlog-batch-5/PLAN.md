# Backlog batch 5: the no-base history secret scan and the release flow cut

Status: Ready

## Outcome + scope

Two open issues each get a test that fails on develop and a fix at the owner of the fault: #1455 (the history secret scan with no base) and #1428 (release flow steps in a project that owes a debt cut). #1356 and #1378 left this batch by the coordinator ruling of 20 Dec 2026. Non-goals: any new check, mode, option, fallback, stored state or dependency.
Journeys: N/A — no person uses a screen or a message here; each fix changes a check, a printed line or a stored state file.

## Sources + coverage

Sources: the coordinator's builder brief of 20 Dec 2026 for this batch, read in full; issue #1356 (body), read in full; issue #1378 (body), read in full; issue #1455 (body and its two comments), read in full; issue #1428 (body and its acceptance list), read in full; the coordinator's review round 1 message of 20 Dec 2026, read in full.
Reviewer: A second reader read only the five sources and the first version of this plan. It found 20 missing items: the #1378 forms (Python environments, a lost `entry_points.txt`) and "the gate runs"; the #1455 forms of comments 1 and 2 and the local backup branches; the owner's order to cut the open issue count; and the brief's working ends. It found 7 rows with a wrong status: hook work and the "clear message" ask, which the brief puts off; `hard-eng/ship`, the hooks folder, the full disk and the `.gitleaksignore` rows, which rested on no source words. It found 11 rows whose line did not prove them, and 11 acceptance lines with no source for their rule. Each now has a row, a split row, a `Later — coordinator` row with the brief's words, or a line that cites its source; the base-history secret joined the #1455 test. The coordinator's review round 1 then took #1356 and #1378 out; their rows gave way to two scope lines.
Deliverables: None

- Brief, the owner's order that the open issue count goes down: In scope — gives, for each issue, which faults are gone and which stay open
- #1356: out of scope by the coordinator ruling of 20 Dec 2026; own pull request with a design of one lock and no second place for the pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1378: out of scope by the coordinator ruling of 20 Dec 2026; own pull request that repairs a damaged store entry when a scanner run fails on it, with no stamp and no scan: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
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
- #1455 review round 1, "the narrow range `<point>..HEAD` is used only when a branch point resolves and it is not HEAD itself": In scope — the narrow range `<point>..HEAD` is used only when a branch point resolves and it is not HEAD itself
- #1455 review round 1, "no base, a point equal to HEAD, a first push with no remote base, a first install": In scope — with no branch point, a point equal to HEAD, a first push with no remote base, or a first install, the scan is the wide one of today
- #1428, "When a cut is owed, the steps say to join the flow change to the next pull request that pays it, with the number.": In scope — a project that owes a cut gets steps that name the number and put the flow change in the PR that pays it
- #1428, "port them as a test commit and a fix commit if they still fit; do not merge that branch": In scope — the test of `fix/rolling-c-1217` (`9dc336f45`) and its fix (`122a33b07`), ported
- #1428 acceptance 1, "A test builds that project and reads the printed text.": In scope — a project that owes a cut gets steps that name the number
- #1428 acceptance 2, "A project that owes no cut gets the present steps.": In scope — a project that owes no cut, or whose debt file does not parse, gets the present steps
- #1428 acceptance 3, "No change to which PRs the debt rule counts or to the size of the cut.": In scope — `.hooks/debt.py` is unchanged
- #1428, "State the order for a project that also waits for a Hard Eng update": In scope — the Hard Eng update PR first, as it owes no cut
- #1428 review round 1, "the printed cut is the cut that the debt check itself will ask of that pull request": In scope — the number is the cut that the debt check itself asks of a PR into the release branch
- #1428 review round 1, after adopt on a task branch with 25 findings and no earlier PR: In scope — before and after `adopt`
- #1428 review round 1, a waiting mark on the release base: In scope — a waiting mark on the release base owes none, as `debt.waiting_problems` gives
- Brief, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines": In scope — no new module, check, option or dependency
- Brief, "No check becomes weaker. Name the tests that prove the old stops still stop.": In scope — the old stops still stop
- Brief, "No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — no suppression, skip marker, ignore comment, allowlist entry or baseline
- Brief, "No hook becomes slower." (coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, "Added work is allowed only when it is the fix itself and runs only in the fixed case": In scope — the added Git reads run only in a history scan with no base and on the failing path of the release flow check
- Brief, "Every line that a fix prints has a test of its words.": In scope — each printed line is asserted word for word
- Brief, "Where an issue names more than one form": In scope — with no base, the history scan reads the commits from the default branch point to HEAD
- Brief, "No code comment unless one terse line of "why" is needed. Never rewrite a whole file": In scope — no code comment
- Brief, "No project, client or person name and no local path": In scope — no project, client or person name and no local path
- Brief, "Remove dead old code only in the functions you touch": In scope — no old code removed
- Brief, "A failing assertion must not print a mapping built from the process environment": In scope — no assertion prints a mapping built from the process environment
- Brief, the escaped-bug step of `he-learn` at the smallest scope: In scope — each regression test failed on the unchanged code
- Brief, "If a red test cannot be made for an issue because the fault is already gone, do not change code for it.": In scope — each regression test failed on the unchanged code
- Brief, "One issue, one test commit, one fix commit." and "at most 30 commits": In scope — each fix commit follows its own test commit
- Brief, "check the size of each file you change": In scope — each changed file stays at or under 1,000 lines
- Brief, "Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete" and "Do not run the rest shard" (coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, "Say in your report which fixes touch code that a hook runs": In scope — the report names each fix that touches a hook path

## Repository context

Owners: `.hooks/gitleaks_scan.py` (`new_commits_command`) and `.hooks/gate_runner.py` (`adopt`) (#1455); `.hooks/release_deploys.py` (`owed_cut`, `move_steps`, `release_hits`) (#1428), which reads `.hooks/debt.py` (`debt_point`, `shrink_problems`) and does not change it.
Same cause: #1455 → the three callers of `new_commits_command` get the same range; #297 kept local-only refs out (helped) and stays; review round 1 found a first push whose branch point is HEAD itself, which the narrow range scanned as `HEAD..HEAD`. #1428 → `fix/rolling-c-1217` (`122a33b07`, `9dc336f45`) was never merged; ported here; review round 1 found that its own count of the cut asked one PR more after `adopt` and ignored a waiting mark, so the number now comes from the debt check's own call.
Single source: the default branch point → `change_size.judged_point`, reused; the cut → the debt check's own call, `debt.shrink_problems` at `debt.debt_point` of the release base, read from the number in its answer; no second count.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [ ] Regression: with no base, the history scan reads the commits from the default branch point to HEAD and prints one line that names the range; a first install, whose branch point has no Hard Eng, keeps the whole history, as the docstring's "scanned on entry" asks; with no default branch point, or a base that does not resolve, it scans every remote branch, tag and HEAD as before and prints one line that names that range and the `--base` step (issue #1455 comment 2: "print one line that names the scanned range and the step") → `tests/test_current_files_gitleaks.py::test_with_no_base_the_history_scan_starts_at_the_default_branch_point`; fixed file `.hooks/gitleaks_scan.py`
- [ ] Regression: an old secret on another remote branch, or in the base history, does not fail the no-base scan of this branch; a secret on this branch still fails it → `tests/test_current_files_gitleaks.py::test_an_old_secret_on_another_remote_branch_does_not_fail_this_branch`; fixed file `.hooks/gitleaks_scan.py`
- [ ] Logic: the narrow range `<point>..HEAD` is used only when a branch point resolves and it is not HEAD itself; with no branch point, a point equal to HEAD, a first push with no remote base, or a first install, the scan is the wide one of today, so a first push of `main` with Hard Eng to an empty remote finds a secret that a later commit removed (coordinator review round 1; the test landed in its own commit before the fix of that round, after the first change to the same file) → `tests/test_current_files_gitleaks.py::test_a_first_push_of_main_with_hard_eng_finds_a_secret_that_a_later_commit_removed`
- [ ] Logic: the added Git reads run only in a history scan with no base and on the failing path of the release flow check (brief: "Added work is allowed only when it is the fix itself") → N/A — the coordinator times hooks
- [ ] Regression: `adopt` loads its gates with the update base it knows, and with every group as before → `tests/test_check_controls.py::test_adopt_loads_its_gates_with_the_base_it_knows`; fixed files `.hooks/gate_runner.py`, `tests/test_update_biome.py` (its stub of `load_groups` takes the base)
- [ ] Logic: a check with a plan stage and no `--base` keeps the base that `plans.plan_base` gives → N/A — unchanged code
- [ ] Logic: a named base keeps its range, an unknown base still scans every commit a push can carry, and a local-only branch stays outside the range (brief: "No check becomes weaker") → `tests/test_current_files_gitleaks.py::test_history_scan_covers_only_commits_a_known_base_lacks`, `test_full_history_scan_skips_private_refs_and_keeps_detached_head` and `test_the_history_scan_covers_remote_branches_and_tags`
- [ ] Regression: a project that owes a cut gets steps that name the number and put the flow change in the PR that pays it, in this order: the Hard Eng update PR first, as it owes no cut, then the flow change, then the join of the release branch into `develop`, which the present steps already give; a project that owes no cut, or whose debt file does not parse, gets the present steps (the ported test's rows, brief: "port them … if they still fit"); the number is the cut that the debt check itself asks of a PR into the release branch, before and after `adopt`, read from `debt.shrink_problems` at `debt.debt_point` of the release base, with no second count; a waiting mark on the release base owes none, as `debt.waiting_problems` gives; `.hooks/debt.py` is unchanged (issue #1428 acceptance 1 to 3; coordinator review round 1) → `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`; the test of `fix/rolling-c-1217` (`9dc336f45`) and its fix (`122a33b07`), ported, and in review round 1 a test commit with the rows before adopt, after adopt and with a waiting mark, then its fix; fixed file `.hooks/release_deploys.py`
- [ ] Logic: a project with no debt file, or whose debt file does not parse, gets the present steps → `tests/test_release_deploys.py::test_a_project_with_no_readable_debt_record_gets_the_present_steps`
- [ ] Logic: the old stops still stop: an unknown history base, a secret on this branch, a secret that a later commit removed on a first push, and a production project based on its default branch → `tests/test_current_files_gitleaks.py::test_history_scan_covers_only_commits_a_known_base_lacks`, `tests/test_current_files_gitleaks.py::test_an_old_secret_on_another_remote_branch_does_not_fail_this_branch`, `tests/test_current_files_gitleaks.py::test_a_first_push_of_main_with_hard_eng_finds_a_secret_that_a_later_commit_removed` and `tests/test_release_deploys.py::test_a_production_project_based_on_its_default_branch_fails`
- [ ] Logic: each printed line is asserted word for word: the moved range, the fallback range with its `--base` step and the release flow steps → `tests/test_current_files_gitleaks.py::test_with_no_base_the_history_scan_starts_at_the_default_branch_point`, `tests/test_current_files_gitleaks.py::test_a_first_push_of_main_with_hard_eng_finds_a_secret_that_a_later_commit_removed` and `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`
- [ ] Logic: no new module, check, option or dependency; no suppression, skip marker, ignore comment, allowlist entry or baseline; no code comment; no project, client or person name and no local path; no old code removed; no assertion prints a mapping built from the process environment → N/A — the static and quick checks and the coordinator's review of the diff
- [ ] Logic: each fix commit follows its own test commit, after this plan; the coordinator's review round 1 adds one test commit and one fix commit for each must fix; each regression test failed on the unchanged code, and its failing output is in the builder's log; at most 30 commits; each changed file stays at or under 1,000 lines → N/A — the builder runs `plan_order.order_problem`, which must print `order: None`, and counts the lines of each changed file
- [ ] Logic: the report names each fix that touches a hook path, and gives, for each issue, which faults are gone and which stay open → N/A — the builder's final report to the coordinator

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on the clean branch at develop `2d71740f2` passed with exit 0 (no package reads the change; the secret scan found no leak).
Execution: One builder, issues in the order above. For each issue a test commit that fails on the unchanged code, then a fix commit. Focused tests after each fix; static and quick once at the end; the commit order check. The coordinator runs `hook_work.py`, the rest shard, `challenge`, the Complete check, push and delivery.

## Risks + recovery

The release flow steps read the number from the words of the debt check's answer, so a change to those words gives no number; `test_the_move_steps_name_the_cut_the_next_pr_owes` then fails. When HEAD equals the release base, the debt check asks nothing of an empty change, so the steps name no cut; the debt check names the cut on the next PR. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending — focused runs after each fix, then static and quick.
E2E: N/A — no user journey; each fix is proved by its unit or fixture test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — at task end. The escaped-bug step of HE Learn, at its smallest scope: each of the two faults passed every gate on develop, and its regression test at the test gate is the prevention, red on the unchanged code; no new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
