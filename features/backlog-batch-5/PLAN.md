# Backlog batch 5: the release flow cut

Status: Complete

## Outcome + scope

One open issue gets a test that fails on develop and a fix at the owner of the fault: #1428 (release flow steps in a project that owes a debt cut). #1356, #1378 and #1455 left this batch by the coordinator rulings of 20 Dec 2026. Non-goals: any new check, mode, option, fallback, stored state or dependency.
Journeys: N/A — no person uses a screen or a message here; each fix changes a check, a printed line or a stored state file.

## Sources + coverage

Sources: the coordinator's builder brief of 20 Dec 2026 for this batch, read in full; issue #1356 (body), read in full; issue #1378 (body), read in full; issue #1455 (body and its two comments), read in full; issue #1428 (body and its acceptance list), read in full; the coordinator's review round 1 message of 20 Dec 2026, read in full; the coordinator's review round 2 message of 20 Dec 2026, read in full; the coordinator's review round 3 ruling of 20 Dec 2026, read in full.
Reviewer: A second reader read only the five sources and the first version of this plan. It found 20 missing items: the #1378 forms (Python environments, a lost `entry_points.txt`) and "the gate runs"; the #1455 forms of comments 1 and 2 and the local backup branches; the owner's order to cut the open issue count; and the brief's working ends. It found 7 rows with a wrong status: hook work and the "clear message" ask, which the brief puts off; `hard-eng/ship`, the hooks folder, the full disk and the `.gitleaksignore` rows, which rested on no source words. It found 11 rows whose line did not prove them, and 11 acceptance lines with no source for their rule. Each now has a row, a split row, a `Later — coordinator` row with the brief's words, or a line that cites its source; the base-history secret joined the #1455 test. The coordinator's review round 1 then took #1356 and #1378 out; their rows gave way to two scope lines. Review round 2 took #1455 out the same way.
Deliverables: None

- Brief, the owner's order that the open issue count goes down: In scope — gives, for each issue, which faults are gone and which stay open
- #1356: out of scope by the coordinator ruling of 20 Dec 2026; own pull request with a design of one lock and no second place for the pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1378: out of scope by the coordinator ruling of 20 Dec 2026; own pull request that repairs a damaged store entry when a scanner run fails on it, with no stamp and no scan: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1455: out of scope by the coordinator ruling of 20 Dec 2026; own pull request where only a caller that knows its base passes it, and gate loading does no lookup and prints nothing: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1428, "When a cut is owed, the steps say to join the flow change to the next pull request that pays it, with the number.": In scope — a project that owes a cut gets steps that name the number and put the flow change in the PR that pays it
- #1428, "port them as a test commit and a fix commit if they still fit; do not merge that branch": In scope — the test of `fix/rolling-c-1217` (`9dc336f45`) and its fix (`122a33b07`), ported
- #1428 acceptance 1, "A test builds that project and reads the printed text.": In scope — a project that owes a cut gets steps that name the number
- #1428 acceptance 2, "A project that owes no cut gets the present steps.": In scope — a project that owes no cut, or whose debt file does not parse, gets the present steps
- #1428 acceptance 3, "No change to which PRs the debt rule counts or to the size of the cut.": In scope — `.hooks/debt.py` is unchanged
- #1428, "State the order for a project that also waits for a Hard Eng update": In scope — the Hard Eng update PR first, as it owes no cut
- #1428 review round 1, "the printed cut is the cut that the debt check itself will ask of that pull request": In scope — the number is the cut that the debt check itself asks of a PR into the release branch
- #1428 review round 1, after adopt on a task branch with 25 findings and no earlier PR: In scope — before and after `adopt`
- #1428 review round 1, a waiting mark on the release base: In scope — a waiting mark on the release base owes none, as `debt.waiting_problems` gives
- #1428 review round 3, "the repair uses no regex at all": In scope — `.hooks/release_deploys.py` imports no `re` and builds no pattern
- Brief, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines": In scope — no new module, check, option or dependency
- Brief, "No check becomes weaker. Name the tests that prove the old stops still stop.": In scope — the old stops still stop
- Brief, "No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — no suppression, skip marker, ignore comment, allowlist entry or baseline
- Brief, "No hook becomes slower." (coordinator ruling, 20 Dec 2026, brief: "The coordinator times them."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, "Added work is allowed only when it is the fix itself and runs only in the fixed case": In scope — the added Git reads run only on the failing path of the release flow check
- Brief, "Every line that a fix prints has a test of its words.": In scope — each printed line is asserted word for word
- Brief, "Where an issue names more than one form": In scope — before and after `adopt`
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

Owners: `.hooks/release_deploys.py` (`owed_cut`, `move_steps`, `release_hits`) (#1428), which reads `.hooks/debt.py` (`debt_point`, `shrink_problems`) and does not change it.
Same cause: #1428 → `fix/rolling-c-1217` (`122a33b07`, `9dc336f45`) was never merged; ported here; review round 1 found that its own count of the cut asked one PR more after `adopt` and ignored a waiting mark, so the number now comes from the debt check's own call.
Single source: the cut → the debt check's own call, `debt.shrink_problems` at `debt.debt_point` of the release base, read from the number in its answer; no second count.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Logic: `.hooks/release_deploys.py` imports no `re` and builds no pattern, and its import list is as on develop; `owed_cut` reads the decimal digits between `Fix ` and ` more recorded findings` in the debt check's answer with string methods, and no number in that form gives 0; a passing production workflow costs no regex compile more than on develop (coordinator review round 3: "Two project rules meet here: no constant regex built inside a function, and no added compile on a passing hook. So the repair uses no regex at all.") → `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`, unchanged; the builder's count of regex compiles of the import and `release_hits` on a passing production workflow (log outside the repository)
- [x] Logic: the added Git reads run only on the failing path of the release flow check (brief: "Added work is allowed only when it is the fix itself") → N/A — the coordinator times hooks
- [x] Regression: a project that owes a cut gets steps that name the number and put the flow change in the PR that pays it, in this order: the Hard Eng update PR first, as it owes no cut, then the flow change, then the join of the release branch into `develop`, which the present steps already give; a project that owes no cut, or whose debt file does not parse, gets the present steps (the ported test's rows, brief: "port them … if they still fit"); the number is the cut that the debt check itself asks of a PR into the release branch, before and after `adopt`, read from `debt.shrink_problems` at `debt.debt_point` of the release base, with no second count; a waiting mark on the release base owes none, as `debt.waiting_problems` gives; `.hooks/debt.py` is unchanged (issue #1428 acceptance 1 to 3; coordinator review round 1) → `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`; the test of `fix/rolling-c-1217` (`9dc336f45`) and its fix (`122a33b07`), ported, and in review round 1 a test commit with the rows before adopt, after adopt and with a waiting mark, then its fix; fixed file `.hooks/release_deploys.py`
- [x] Logic: a project with no debt file, or whose debt file does not parse, gets the present steps → `tests/test_release_deploys.py::test_a_project_with_no_readable_debt_record_gets_the_present_steps`
- [x] Logic: with no `origin/<release>` ref the debt check cannot judge the PR, so the steps name no cut → `tests/test_release_deploys.py::test_a_project_with_no_release_base_ref_gets_the_present_steps`
- [x] Logic: the old stops still stop: a production project based on its default branch → `tests/test_release_deploys.py::test_a_production_project_based_on_its_default_branch_fails`
- [x] Logic: each printed line is asserted word for word: the release flow steps → `tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`
- [x] Logic: no new module, check, option or dependency; no suppression, skip marker, ignore comment, allowlist entry or baseline; no code comment; no project, client or person name and no local path; no old code removed; no assertion prints a mapping built from the process environment → N/A — the static and quick checks and the coordinator's review of the diff
- [x] Logic: each fix commit follows its own test commit, after this plan; the coordinator's review round 1 adds one test commit and one fix commit for each must fix; each regression test failed on the unchanged code, and its failing output is in the builder's log; at most 30 commits; each changed file stays at or under 1,000 lines → N/A — the builder runs `plan_order.order_problem`, which must print `order: None`, and counts the lines of each changed file
- [x] Logic: the report names each fix that touches a hook path, and gives, for each issue, which faults are gone and which stay open → N/A — the builder's final report to the coordinator

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on the clean branch at develop `2d71740f2` passed with exit 0 (no package reads the change; the secret scan found no leak).
Execution: One builder, issues in the order above. For each issue a test commit that fails on the unchanged code, then a fix commit. Focused tests after each fix; static and quick once at the end; the commit order check. The coordinator runs `hook_work.py`, the rest shard, `challenge`, the Complete check, push and delivery.

## Risks + recovery

The release flow steps read the number from the words of the debt check's answer, so a change to those words gives no number; `test_the_move_steps_name_the_cut_the_next_pr_owes` then fails. When HEAD equals the release base, or the branch holds only uncommitted work, the debt check asks nothing of an empty change, so the steps name no cut (a stated limit, accepted by the coordinator on 20 Dec 2026); the debt check names the cut on the next PR. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: At the reviewed commit 58e193914 on develop f5a007a76: the static, quick and rest checks passed 5, 7 and 22 gates; the commit order check found no problem; the independent review by another model family ended clean in its fourth round at 08eb98595 and again clean after the rebase. At 08eb98595, before the rebase, with `.hooks/release_deploys.py` byte-equal to the reviewed commit: `tests/test_release_deploys.py`, `tests/test_strict_refusals.py` and `tests/test_gate_speed.py` gave `400 passed`; the module's import compiled 3 patterns on develop b34b8bc68, 4 at 964d9e321 and 3 at 08eb98595; `hook_work.py` against develop b34b8bc68 showed the counts of Stop, pre-push, session, guard and guard-sibling not above the base and each CPU difference inside the control band.
E2E: N/A — no user journey; each fix is proved by its unit or fixture test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Escaped fault from develop, now caught by a test that failed there: the release flow steps named no debt cut (`tests/test_release_deploys.py::test_the_move_steps_name_the_cut_the_next_pr_owes`). Process: three of four fixes left the batch, each after a review round found a new path in it, so each gets its own pull request with another design; the rule against a constant regex inside a function moved the pattern to module level, which then cost a compile on every passing check, and the repair uses no pattern; the hook work run did not see that cost, as its sample project has no production workflow (#1590). No new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
