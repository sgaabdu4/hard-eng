# Backlog batch 14: the old plans under features/ go

Status: Complete

## Outcome + scope

Every old plan under `features/` goes, with the files beside them, in one last commit; the plan of this change stays. Before that, each machine reader of an old plan gets what it needs without it: one test gets its own copy of the table it reads, and two texts that name a plan path get new words. New plans are still written under `features/<slug>/PLAN.md`, and every plan rule stays. Non-goals: no change to a plan rule or check; no change to what an update writes in an installed project; no code removed that serves old plans in installed projects.
Journeys: N/A — no person uses a screen or a message here; the change removes repository documents.

## Sources + coverage

Sources: the owner's order of 20 Dec 2026, typed in the coordinator thread: "remove the entire plans folder as so many stale stuff now and any new we can add it there I guess", read in full; the coordinator's builder brief of 20 Dec 2026 for this batch (`builder-brief.md`), which gives the coordinator's reading of the order, read in full; the coordinator's task message of 20 Dec 2026 (`coordinator-message.md`), read in full; the coordinator's rebase step of 20 Dec 2026 (`brief-b14-rebase.md`), read in full.
Reviewer: One second reader read only the brief, which quotes the owner's order, and the first version of this plan. It found 15 missing items: the same behaviour for a new plan, the history rules and the release range, the read of `ship_actions.py`, `ship_status.py` and the he-ship skill, the named link tests, the put-off rows (the pull request text, the rest shard, the hook timing, push and delivery), the commit form of the test input move, the checks after each commit, the tests that prove the old stops still stop, the reason for a new test file, the hook-path report, the printed lines, the repair of findings in their own commits, the bound on test runs, and the proof of no new process start. It found 9 rows with a wrong status or basis and 4 lines with an unmarked rule. Each is now repaired: new rows and lines, corrected pointers, lines marked as the builder's choice, a refusal case in the lone-plan test, and the coordinator's task message as a source, which asks for the release answer first.
Deliverables: None

- Owner's order, "remove the entire plans folder as so many stale stuff now": In scope — the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change
- Owner's order, "any new we can add it there I guess": In scope — a new plan on a tree with no other plan passes the Ready plan check
- Brief, "All of it goes. New plans are still written under `features/<slug>/PLAN.md`, as today; the place and every plan rule stay.": In scope — a new plan on a tree with no other plan passes the Ready plan check
- Brief, "After this change, `features/` holds the plan of this change and nothing else, but for a file that a named machine reader still needs.": In scope — the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change
- Brief, "Each kept file has one line in the plan: the file, its reader with file and line, and why the reader cannot do without it.": In scope — the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change
- Brief, ""Stale" is not judged plan by plan. Every old plan goes, also the plans that merged today.": In scope — the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change
- Brief, "Search `tests/`, `.hooks/`, `.agents/`, `docs/`, `.github/`, the root `*.py` files, `AGENTS.md`, `README.md` and the templates for `features/` and for the names of plan folders.": In scope — the list of readers
- Brief, reader kind 1, "Give the test its own input in the test tree (the smallest text that proves the same outcome), then the plan goes. Say for each such test what it protects; do not delete a test.": In scope — the usability test reads its own copy of the gate table
- Brief, reader kind 2, "Prove on the branch that it passes with the plans gone, and that a branch which deletes many plans is judged right: a deleted plan is not a changed plan to judge.": In scope — the plan checks pass on the branch that deletes the old plans
- Brief, reader kind 2, "If a check refuses the deletion itself, that is a fault of the check: red test first, then the fix, in their own commits.": In scope — the plan checks pass on the branch that deletes the old plans
- Brief, reader kind 3, "Remove or reword the link so no link is dead; run the link tests": In scope — no doc, ADR, skill or test text names a deleted plan path
- Brief, reader kind 4, "If a release can ship with no plan path, or with another existing input, say how, and that plan goes too.": In scope — a release ships with no plan path
- Brief, reader kind 5, "Find the reader of each kind (look records, `ux_reference` rows of other plans, tests). With the plans gone, a picture that only its own plan showed goes too.": In scope — no file beside an old plan has a machine reader
- Brief, "Also say whether an installed project is touched: this change deletes files of this repository only; no update step, template or hook may start deleting a project's own plans.": In scope — no update step writes or deletes a project's plans
- Brief, "A test proves that a new plan under `features/` on a tree with no other plan passes the Ready plan check.": In scope — a new plan on a tree with no other plan passes the Ready plan check
- Brief, "No code that serves old plans in installed projects is removed (for example the exemption for a plan written before a rule). Do not widen this change.": In scope — no code that serves old plans in installed projects is removed
- Brief, "No hook gets a new process start. With fewer plan files, listings get smaller; say what you measure for `plans.plan_files` before and after, if it is cheap.": In scope — the plan listing time is measured before and after
- Brief, "The 3 old plans that hold a local path (#1618, point 3) go with the rest. The history keeps them; the pull request text says so.": In scope — the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change
- Brief, "Plan first. Then each test input move or check fix as its own test and fix commit. The deletion of the old plans is one commit at the end, with nothing else in it. At most 10 commits.": In scope — the deletion of the old plans is the last commit, alone
- Brief, "After the deletion commit run static and quick again, and the tests of every file in your reader list. Count the lines of each changed hook file after each commit (limit 1,000).": In scope — static and quick pass after the deletion commit
- Brief, "A change that fixes no bug writes `Same cause: N/A — <reason>`.": In scope — this change fixes no bug
- Brief, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines": In scope — the lone-plan test is a new test file
- Brief, "No check becomes weaker. Name the tests that prove the old stops still stop. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — a new plan on a tree with no other plan passes the Ready plan check
- Brief, "No project, client or person name and no local path in a test, the plan, a commit message or a fixture.": In scope — no code that serves old plans in installed projects is removed
- Brief, "Second reader, before the first code commit.": In scope — the `Reviewer:` line says what the second reader found
- Brief, "the escaped-bug step of `.agents/skills/he-learn/SKILL.md` applies to each ... Say on the plan's Retro line what you did.": In scope — the `Reviewer:` line says what the second reader found
- Brief, "Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete": In scope — the builder does not push, open a PR or run `challenge`
- Brief, "Three files near you are close to 1,000 lines on other branches; check the size of each file you change": In scope — the deletion of the old plans is the last commit, alone
- Rebase step, "the last commit removes every tracked file under `features/` that is in the tree of `origin/develop` at the rebase, but for `features/backlog-batch-14/PLAN.md`. A plan that lands on develop after this rebase stays; it is a new plan, and the pull request text says so.": In scope — the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change
- Rebase step, "Run the reader search again only for the added folder (`backlog-batch-11`): tests, docs, skills, hooks.": In scope — the list of readers
- Brief, "Every plan rule and check behaves the same for a new plan.": In scope — a new plan on a tree with no other plan passes the Ready plan check
- Brief, reader kind 2, "(`plans.plan_files`, the order check, the history rules, the release range)": In scope — the plan checks pass on the branch that deletes the old plans
- Brief, reader kind 4, "Read what `ship` needs from that plan for a release pull request (`ship_actions.py`, `ship_status.py`, the he-ship skill).": In scope — a release ships with no plan path
- Brief, reader kind 3, "run the link tests (`tests/test_skill_links.py` and each test that reads the edited file; grep `tests/` for its path)": In scope — no doc, ADR, skill or test text names a deleted plan path
- Brief, "Then each test input move or check fix as its own test and fix commit.": In scope — the test input move is one commit
- Brief, "After each fix commit, before you go on: the tests of the touched files and of each test file that names a function or file you changed, then `check --base origin/develop --static --plan-stage Ready`.": In scope — the test input move is one commit
- Brief, "Name the tests that prove the old stops still stop.": In scope — a new plan on a tree with no other plan passes the Ready plan check
- Brief, "No new module unless a file would pass 1,000 lines; if you add one, the plan has a row that says why.": In scope — the lone-plan test is a new test file
- Brief, "Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). The coordinator times them.": In scope — no change touches code that a hook runs
- Brief, "Every line that a fix prints has a test of its words.": In scope — no change touches code that a hook runs
- Brief, "Repair every finding in its own commit, also one that is not from your change. Then check the commit order.": In scope — static and quick pass after the deletion commit
- Brief, "Never run the whole test suite. Never run `check --full`.": In scope — the list of readers
- Coordinator's message, "say first whether the release step can ship without `features/hook-work-names/PLAN.md`": In scope — a release ships with no plan path
- Coordinator's message, "static and quick take `--plan-stage Ready`; there is one source, the owner's order, so a second reader is your choice": In scope — static and quick pass after the deletion commit
- Brief, "The history keeps them; the pull request text says so.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."
- Brief, "Do not run the rest shard: the coordinator runs it, because one heavy lock serves every branch.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "Do not run the rest shard"
- Brief, "The coordinator times them.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). The coordinator times them."
- Brief, "A coordinator reviews, pushes and opens the pull request. You do not push.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request. You do not push."

## Repository context

Owners: `features/` (the plan documents, read by `plans.plan_files` and the plan checks); `tests/test_ui_quality.py` with `tests/fixtures/ui_quality/` (the usability proof kinds); `tests/test_look_pictures.py` and `docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md` (text that named a plan path); `.hooks/ship_scope.py` (`plan_scope`, the release route with no plan).
Same cause: N/A — this change fixes no bug; it removes old plan documents and gives their one test reader its own input.
Single source: the usability proof kinds of the gate table → `tests/fixtures/ui_quality/proof-kinds.md`, read only by `tests/test_ui_quality.py`; the plan of an old change → the history.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decision: the release step needs no plan file (the coordinator's message asks for this answer first). `ship` gives no plan to a pull request on the `release` route (`ship_scope.plan_scope`), so the coordinator ships a release without `--plan`, and `features/hook-work-names/PLAN.md` goes with the rest.
Authority: Autonomous — the owner's order of 20 Dec 2026 and the coordinator's builder brief of 20 Dec 2026 authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Logic: the list of readers: a search of `tests/`, `.hooks/`, `.agents/`, `docs/`, `.github/`, the root `*.py` files, `AGENTS.md`, `README.md` and the templates for `features/` and for each plan folder name finds three texts that name a real plan, and after the rebase no test, doc, skill or hook names the folder of batch 11 (`tests/test_ui_quality.py` reads `features/ui-quality-enforcement/PLAN.md`; `tests/test_look_pictures.py` names `features/next-wave/PLAN.md` in its docstring; ADR 0005 names `features/old-screen-items/PLAN.md`); every other hit is a rule about the place, a fixture plan in a temporary folder, or a link at a fixed commit (ADRs 0001 to 0003); 175 test files that reach this tree (of 580, so not the whole suite, and no `check --full`), run on a copy with every plan removed, fail only in the usability test (brief, find every reader) → N/A — the builder's search and runs, listed in the report
- [x] Logic: the usability test reads its own copy of the gate table: `tests/fixtures/ui_quality/proof-kinds.md` holds the Item and Kind columns of the gate table of the UI quality change, and the test still proves that the proof kinds of each Usability rule in `ui_measure.PROOF_KINDS` match that table (brief, reader kind 1) → `tests/test_ui_quality.py::test_every_usability_rule_has_a_proof_kind_that_matches_the_plan_table`
- [x] Logic: a new plan on a tree with no other plan passes the Ready plan check, and the old stops still stop: the same plan as Draft is refused there; the plan rule tests write their own plans in temporary trees and pass on a copy with every plan removed (brief) → `tests/test_lone_plan.py::test_a_new_plan_on_a_tree_with_no_other_plan_passes_the_ready_plan_check_and_a_draft_is_refused`
- [x] Logic: the lone-plan test is a new test file: `tests/test_plans.py` has 999 lines, and the plan test files with room are about other rules; a test file is not a `.hooks` module (builder's choice) → N/A — the diff
- [x] Logic: a release ships with no plan path: `ship_actions.run` takes no plan when `--plan` is left out; for a pull request on the `release` route, `ship_scope.plan_scope` gives no plan; the ready stage (`shipping.verify` with no plan), the merge (`ship_actions.merge` with no plan) and the delivered stage run with none; `ship_status.CHECK` is the plan stage of `check`, not a plan file; the he-ship skill says a change with no plan ships without `--plan`; so the coordinator omits `--plan` and `features/hook-work-names/PLAN.md` goes too (brief, reader kind 4; the coordinator's message) → `tests/test_ship_routes.py::test_a_release_or_join_passes_ship_with_a_merge_commit_beyond_the_commit_limit`, `tests/test_join_merge.py::test_ship_merge_sends_a_join_through_the_protection_step_and_a_release_around_it`, `tests/test_shipping_delivered.py::test_delivered_without_a_plan_passes_for_a_release_that_carries_plans`
- [x] Logic: no doc, ADR, skill or test text names a deleted plan path: ADR 0005 links the plan at a fixed commit, as ADRs 0001 to 0003 do, and the docstring of `tests/test_look_pictures.py` names the plan without its path (builder's choice of words); the skills name only the place `features/<slug>/PLAN.md` (brief, reader kind 3) → N/A — the builder's search after the deletion, and the runs of `tests/test_skill_links.py`, `tests/test_doc_checks.py`, `tests/test_decisions.py`, the other test files that read `docs/adr` and `tests/test_look_pictures.py`, listed in the report
- [x] Logic: no file beside an old plan has a machine reader: the brief expected pictures, mocks and records, but `git ls-files features` without the plan files gives 23 files that are notes, raw logs, a patch and a wayfinder map of two old changes, with no picture and no look record; a search of `tests/`, `.hooks/`, `.agents/`, `docs/` and the root `*.py` files for each file name finds no reader, so they go (brief, reader kind 5) → N/A — the builder's search, listed in the report
- [x] Logic: no update step writes or deletes a project's plans: `update.INSTALLED_FILES`, `update.RULE_FILES` and the folders of `update.maybe_installed` (`.hooks/`, `.agents/skills/`, `.claude/skills/`, `.claude/rules/`, `.claude/output-styles/`) hold no `features/` path, and this change deletes files of this repository only (brief) → N/A — the builder's read of `.hooks/update.py`
- [x] Logic: the plan checks pass on the branch that deletes the old plans: `plans.plan_files` lists only plan files that exist, so a deleted plan is not judged; the release range takes only added and changed plans (`ship_scope.branch_plans`, `--diff-filter=AM`); the history rules of the order check run on the branch; the plan check, the order check, static and quick pass on the branch; no check refused the deletion, so no check fix is needed (brief, reader kind 2) → N/A — the builder's runs after the deletion commit
- [x] Logic: this change fixes no bug: the plan's `Same cause:` line gives that reason, and the plan has no `Regression:` row (brief) → N/A — this plan
- [x] Logic: the test input move is one commit: the usability test and its fixture move together, as the move fixes no fault, so there is no separate fix commit; after it and after the text commit, the touched tests and static with `--plan-stage Ready` run before the next step (brief) → N/A — the builder's logs
- [x] Logic: the plan listing time is measured before and after: `plans._plan_files`, the uncached listing behind `plans.plan_files`, takes a median of 6.4 ms with the 387 old plans and 0.9 ms with none, on this machine (brief) → N/A — the builder's timing
- [x] Logic: no change touches code that a hook runs: the diff changes tests, a fixture, an ADR and plan files only, so no hook gets new code or new recurring work and no fix prints a new line; a push of this branch reads each deleted plan once in the move check of the plan judge (388 `git show` starts, counted by the reviewer), while the compared range holds the deletions (brief; review round 1) → N/A — the diff
- [x] Logic: the deletion removes every file under `features/` that develop held at the rebase, but the plan of this change: 411 files at develop `fde48ec39`, which are the 387 plans and 23 other files of the branch point and the plan of batch 11 that landed since; no file is kept for a reader, so no kept-file line follows; a plan that lands on develop after the rebase stays, as a new plan, and the pull request text says so; the 3 old plans that hold a local path (#1618, point 3) go with the rest, and the history keeps them (brief, the closed rule; the coordinator's rebase step) → N/A — `git ls-files features` after the deletion commit
- [x] Logic: the deletion of the old plans is its own commit, after every other change and before the Complete plan commit; the plan is the first commit; at most 10 commits; each changed file stays at or under 1,000 lines, counted after each commit; `plan_order.order_problem` prints `order: None` (brief) → N/A — the builder's log
- [x] Logic: static and quick pass after the deletion commit, with `--plan-stage Ready`, and the tests of every file in the reader list pass; each finding is repaired in its own commit (brief; the coordinator's message) → N/A — the builder's logs
- [x] Logic: no code that serves old plans in installed projects is removed, and, as the builder's choice, no code is removed at all; no check, option or dependency is added; no suppression, skip marker, ignore comment, allowlist entry or baseline; no project, client or person name and no local path (brief) → N/A — the static and quick checks and the coordinator's review of the diff
- [x] Logic: the `Reviewer:` line says what the second reader found; the Retro line says what the escaped-bug step asked (brief) → N/A — this plan
- [x] Logic: the builder does not push, open a PR or run `challenge`, and leaves the plan Ready; the report says first whether a release ships without `features/hook-work-names/PLAN.md` (brief; the coordinator's message) → N/A — the builder's final report to the coordinator

## Baseline + execution

Result: Passed
Evidence: The branch point `df13b1704` is the tip of develop (its CI not checked here). On this machine 123 test files that reach this tree passed on it (5,743 passed); on a copy with every plan removed, the same files gave one failure, the usability test, and 52 more such files all passed there (1,935 passed) (builder's logs).
Execution: One builder. The plan, a test input commit, a test commit for the lone new plan, a text commit, then the deletion commit; the touched tests and static after each; static and quick after the deletion. The coordinator runs the rest shard, the review, push and delivery.

## Risks + recovery

A reader outside this repository, such as a coordinator note or a shell history line, can still name an old plan path; the history keeps every plan, and a link at a fixed commit still opens it. Recovery: revert the deletion commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Coordinator's runs at `a321309c1` on develop `fde48ec39`: static, quick and the rest shard exit 0 with 5, 7 and 22 gates; `order: None`; the deletion commit holds 411 deletions and nothing else; `tests/test_ui_quality.py`, `tests/test_lone_plan.py`, `tests/test_look_pictures.py`, `tests/test_ship_routes.py`, `tests/test_shipping_delivered.py`, `tests/test_join_merge.py` and `tests/test_plans.py` 282 passed. Review round 1 by another model family: clean, with one point worth fixing, taken in the hook row above. Read in `ship_scope.plan_scope`: a release needs no plan path. Not checked: macOS before CI, and a real release run with no plan path. On a trial of the deletion commit, the same as the last commit of this branch but for this plan text: static and quick with `--plan-stage Ready` exit 0, `order: None`, and the reader tests (`tests/test_ui_quality.py`, `tests/test_lone_plan.py`, `tests/test_look_pictures.py`, `tests/test_skill_links.py`, the 11 test files that read `docs/adr`, `tests/test_ship_routes.py`, `tests/test_shipping_delivered.py`, `tests/test_join_merge.py`) 1,224 passed; `git ls-files features` then lists only this plan (builder's logs). After each earlier commit, its touched tests and static passed. After the rebase onto develop `fde48ec39`, static, quick, the order check and the changed reader tests ran again at the final head; their results are in the builder's report.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: None — no escaped bug: the change removes documents and fixes no fault, so the escaped-bug step asks for nothing; the one hidden tie between a test and a plan now has its own fixture, found by running the tests that reach this tree on a copy with no plans.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
