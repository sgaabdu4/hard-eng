# Backlog batch 35: the trial join of several ready branches, in landing order (#1401, first slice)

Status: Ready

## Outcome + scope

A new command `hard-eng.py candidate --base <ref> <member> ...` joins the members onto the remote base tip in landing order, with no checkout, and names, for each member that does not join, the base, the first earlier member, or the earlier members that only together conflict with it. Non-goals: the replay of regression proofs, a run of `check` on the joined tree, the comparison of dependency changes and schema steps, a stored record, the use by `challenge` or `ship`, any skill or rule text, and the batch landing.
Journeys: N/A — a command prints lines and an exit code; no person uses a screen or a message.

## Sources + coverage

Sources: issue #1401 (`1401.md`), with its two notes, read in full; the coordinator's builder brief of 21 Dec 2026 for this batch (`builder-brief.md`), read in full.
Reviewer: A second reader read only the two sources and the first version of this plan. It found these missing items: five report items, the hook report, "no suppression", "plain made-up names", the brief's `merge-tree` cost sentence, the focused-test grep and empty-list guard, the repair of each finding, the red log, the `gh` ban, five Commands rules, "keep each list true" with its grep, "say in the plan which function you reuse", the decision not to merge the two join helpers, two sentences of step 3, the scope note's lead ask, and the issue's Problem and Reproduction. It found these rows with a wrong status or basis: the scope note acceptance and "name the first pair" were in scope only in part; suggestion 1, the review half of suggestion 2 and the note of 16 and 17 Dec quoted words that did not put them off; the property test is conditional; the hook rows claimed no added work; and the call count went past the brief's sentence. It found 3 acceptance lines with an unmarked rule: the rename rule, exit 2 for a member with no shared history, and pair joins with joined members only. It found 2 quotes cut short. Each now has a row, a "partly" status with its reason, the brief's scope words "This slice: … the first pair that cannot go together" and "The issue stays open." with the decider date of brief flow 1 (20 Dec) for items outside the non-goal list and 21 Dec for the non-goals, or a mark as the builder's design. A member with no shared history now does not join, with exit 1, as brief step 5 gives. The put-off rows keep the form that the plan check takes (`Later — coordinator — Authority:`), with the brief's decider after it.
Deliverables: None

- #1401 scope note, "Build the candidate in the intended landing order.": In scope — It joins the members onto the base tip in the given order, without a checkout and without a change of any branch, index or work tree.
- #1401 scope note, acceptance (partly: conflicts of text only; branches that join and then fail a check together are the next slice): In scope — two branches that each pass alone and conflict when combined are found before the closing review of either starts.
- #1401 scope note, "the checks of the combined release run early, on the real base, before the costly reviews start." (partly: the join runs on the real base tip; no check runs on it): In scope — It makes sure the base is the real remote tip
- #1401 scope note, "and name the first pair that cannot go together" (partly: for conflicts of text; for dependency changes and schema steps see the Later row): In scope — else the first earlier member, in landing order, whose join with this member alone fails, with the files
- #1401 Problem and Reproduction, "The second and third must rebase and rerun review, hook work and the final check. After the second merge, the third does it again.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This slice: one new command that makes the trial join and names the first pair that cannot go together" and "The issue stays open."
- #1401 scope note, "Replay the affected regression proofs on it, with proof that each failure existed before its fix.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the replay of the regression proofs of the members on the joined tree;"
- #1401 scope note, "Compare dependency changes and schema steps of the members": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the comparison of dependency changes and schema steps of the members;"
- #1401 scope note, "A moved base makes the candidate void.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a stored record of the candidate, and the rule that a moved base makes it void (this slice stores nothing, so each run reads the base anew);"
- #1401 suggestion 1, "Take a set of green PRs and rebase them in order once." (partly: the trial join in landing order, with no rebase of any branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "It joins the members onto the base tip in the given order, without a checkout and without a change of any branch, index or work tree." and "The issue stays open."
- #1401 suggestion 2, "Run one combined check": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a run of `check` on the joined tree;"
- #1401 suggestion 2, "and one review of the combined delta.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This slice: one new command that makes the trial join and names the first pair that cannot go together" and "The issue stays open."
- #1401 suggestion 3, "Merge them in order. If any member fails, the batch stops and names it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the batch landing of step 3 of the issue's suggestion."
- #1401 note of 16 and 17 Dec, "Ask: batch Hard Eng releases. Or let `ship` accept the release that was newest when the review started, inside a set time window.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "This slice: one new command that makes the trial join and names the first pair that cannot go together" and "The issue stays open."
- Brief, the command and its name: In scope — `hard-eng.py candidate --base <ref> <member> <member> ...` (choose a better plain name if the code base has a clear word for it; say why).
- Brief, members: In scope — A member is a branch name or any commit name that Git resolves. The order of the members is the landing order.
- Brief step 1: In scope — It makes sure the base is the real remote tip, in the same way as the owner of that step for `check --base` or `ship` does it. Reuse that function; write no second fetch.
- Brief step 1, "Say in the plan which function you reuse.": In scope — `ship_actions.remote_base` is the function it reuses
- Brief step 2: In scope — It joins the members onto the base tip in the given order, without a checkout and without a change of any branch, index or work tree.
- Brief step 2, the join owner: In scope — Reuse `ship_record._merge_tree` or `ship_scope._merged`
- Brief step 2, "merge these two into one owner only if that is a small move in files that no open branch changes": In scope — the two helpers stay apart
- Brief step 2, files on other branches: In scope — `shipping.py` and `challenge.py` are open on other branches: read them, do not change them.
- Brief step 3: In scope — A member that joins is part of the candidate. A member that does not join is left out of the candidate, and the members after it are still tried. So a member with no link to the conflict keeps its own result.
- Brief step 4, base: In scope — the base (the member alone does not join onto the base tip: it needs a rebase)
- Brief step 4, pair: In scope — else the first earlier member, in landing order, whose join with this member alone fails, with the files
- Brief step 4, set: In scope — else the set of earlier members that only together fail with it.
- Brief step 5, lines: In scope — It prints one line for each member and one end line.
- Brief step 5, end line: In scope — The end line gives the base commit, the tree id of the candidate and the members in it.
- Brief step 5, limit line: In scope — It also prints one line that says what this command did not check
- Brief step 5, exit codes: In scope — Exit 0 when every member joins, exit 1 when one does not, exit 2 for a name that Git cannot resolve or a base that cannot be reached.
- Brief step 5, words and size: In scope — Each printed line has a test of its words. Give the byte count of the output for three members.
- Brief acceptance: In scope — three branches that each pass alone; two of them cannot go together; the third has no link to them. One run names the pair and its files, and reports the third as joined.
- Brief acceptance, "The run needs no review to have started.": In scope — The run needs no review to have started.
- Brief cost limits, hooks (partly: the parser build of each hook entry gains one list comparison, and `DELIVER_COMMANDS` one name, as for `reuse`; the coordinator times it): In scope — No hook runs this command. It adds no work to Stop, pre-push, session start or the command guard.
- Brief cost limits, proof for hooks: In scope — Prove it: no import of the new module from a hook path.
- Brief cost limits, "The work is one `git merge-tree` call for each member, plus the pair calls only for a member that does not join." (partly: also 1 `cat-file` for all names and 1 `commit-tree` for each joined member that has a later member, which the stacked case needs; and, only for the set answer, 1 `git diff` for each earlier joined member): In scope — The work is one `git merge-tree` call for each member, plus the pair calls only for a member that does not join.
- Brief cost limits, call count: In scope — State the call count as a formula in the plan and pin it in a test for the case of no conflict.
- Brief cost limits, additions: In scope — No new dependency. No stored record in this slice: the command reads Git and prints. No option beyond `--base` and the members.
- Brief, what this slice proves: In scope — It finds conflicts of text (the same lines, a file removed on one side and changed on the other, a rename against a change).
- Brief, what it does not prove: In scope — It does NOT run a check or a test on the joined tree.
- Brief non-goal, "the replay of the regression proofs of the members on the joined tree;": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the replay of the regression proofs of the members on the joined tree;"
- Brief non-goal, "a run of `check` on the joined tree;": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a run of `check` on the joined tree;"
- Brief non-goal, "the comparison of dependency changes and schema steps of the members;": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the comparison of dependency changes and schema steps of the members;"
- Brief non-goal, "a stored record of the candidate, and the rule that a moved base makes it void": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a stored record of the candidate, and the rule that a moved base makes it void (this slice stores nothing, so each run reads the base anew);"
- Brief non-goal, "the use of the result by `challenge` or `ship`, and any skill or rule text about it;": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the use of the result by `challenge` or `ship`, and any skill or rule text about it;"
- Brief non-goal, "the batch landing of step 3 of the issue's suggestion.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the batch landing of step 3 of the issue's suggestion."
- Brief, issue state: In scope — The issue stays open. Use `Refs #1401` in commit messages.
- Brief rulings, new module: In scope — no existing file owns a join of more than two tips, and `shipping.py` is at 994 lines.
- Brief rulings, escaped bug: In scope — This is new behaviour, not a fault on the base branch. The escaped-bug step of `he-learn` does not apply. The red-test rule still holds: each test commit is red before its code commit.
- Brief rulings, registration: In scope — The command is registered in `.hooks/deliver.py`
- Brief rulings, command lists: In scope — Find every test and document that lists the commands (`command grep -rn "shard-times" tests/ .agents/ docs/ README.md`) and keep each list true.
- Brief rulings and Commands, import sort: In scope — A new `.hooks` module joins `known_first_party` in the import sort settings.
- Brief rulings, test repositories: In scope — Tests build real scratch repositories in a temp folder
- Brief rulings, case list: In scope — the acceptance case; the order of the members changes which member is named as the one that does not join; a member that conflicts with the base; a member that fails only with two earlier members together; a member that already holds an earlier member (a stacked branch joins); a member equal to the base; a rename on one side against an edit on the other; an unknown name gives exit 2 and changes nothing.
- Brief rulings, "One property test, if `hypothesis` is already a test dependency" (partly: `hypothesis` is not a test dependency, so the condition does not hold; a test of all six orders of three members stands in): In scope — a member that shares no file with any other member joins in every order.
- Brief rulings, state after each case: In scope — After every case: the branches, the index, the work tree and `git stash list` of the scratch repository are as before. Assert it once in a shared helper.
- Brief ends, scope: In scope — The smallest change at the owner of the fault.
- Brief ends, stops: In scope — No check becomes weaker. Name the tests that prove the old stops still stop. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- Brief ends, hook work: In scope — No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same.
- Brief ends, hook report: In scope — Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard).
- Brief ends, proof of lines: In scope — Every line that a fix prints has a test of its words.
- Brief ends, forms: In scope — Where an issue names more than one form ("and the other forms that … already knows"), list the forms and give each a test row or a row that says it is open.
- Brief ends, comments and edits: In scope — No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits.
- Brief ends, privacy: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Use plain made-up names.
- Brief ends, dead code: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief flow 1: In scope — The plan holds the line `Delivery target: Merge`.
- Brief flow 2: In scope — You may start exactly one subagent for this, with the model of the `reasoning` role in `.agents/models.json`.
- Brief flow 3: In scope — Run the plan check, then commit the plan alone as the first commit.
- Brief flow 4: In scope — One issue, one test commit, one fix commit.
- Brief flow 4, red log: In scope — a test commit that is red on the unchanged code (run it, keep the failing output in your log)
- Brief flow 4, assertions: In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Brief flow 5: In scope — After each fix run only its focused tests: the test files that call the changed function, found by `command grep -rn "<function name>" tests/`. Guard an empty list: never run `pytest` with no file argument.
- Brief flow 6: In scope — When every issue is done, once: static, then quick
- Brief flow 6, findings: In scope — Repair every finding in its own commit, also one that is not from your change.
- Brief flow 6, rest shard and hosted runs: In scope — Then run the rest shard one time (`check --base origin/develop --shard rest --plan-stage Ready`, about 20 seconds)
- Brief flow 6, `CI=true`: In scope — Also run each changed test file one time with `CI=true` in the environment of pytest
- Brief flow 7: In scope — Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`.
- Brief commit count: In scope — at most 14 commits on the branch.
- Brief commit count, file sizes: In scope — check the size of each file you change, and move a test to a file with room before you squeeze one.
- Brief Where: In scope — Work only there.
- Brief Where, sources: In scope — Do not call `gh` for them.
- Brief Where, handover: In scope — Keep it current after each part.
- Brief Commands, order: In scope — must print `order: None`.
- Brief Commands, processes: In scope — Stop only your own processes, by PID.
- Brief Commands, runs: In scope — Never pipe a test or a check through `tail` or `head`. Never end your turn while one of your runs is going.
- Brief Commands, Git: In scope — commit with the repo's set identity. No co-author line. One ref for each `git rev-parse`.
- Brief Commands, contact: In scope — Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path.
- Brief report: In scope — The branch head and the commit count.
- Brief report, each issue: In scope — the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path.
- Brief report, issue words: In scope — which stated faults are now gone and which stay open, in words that I can post on the issue. Say "partly fixed" where a part stays open.
- Brief report, reader: In scope — What the second reader found and what you changed for it.
- Brief report, checks: In scope — The static and quick results with exit codes and log paths, and the commit order line.
- Brief report, drops: In scope — Anything you dropped, with the reason. What you did not check.

## Repository context

Owners: `.hooks/ship_actions.py::remote_base` is the step of `ship` that reads the base tip on origin (`ls-remote`, then a fetch of that one commit only when it is not here; it moves no ref). `check --base` reads the ref as given and fetches nothing, so `ship` owns this step. `.hooks/ship_record.py::_merge_tree` runs `git merge-tree --write-tree -z --name-only --no-messages` and returns the tree, the conflict flag and the files; `debt_change.py` already imports it. `.hooks/deliver.py` registers the commands that run no gates; `gate_runner.py` builds its parsers for every command but `check`, so a hook pays for each parser that is not guarded by `sys.argv`, as `reuse` and `real-service` are.
Same cause: N/A — new behaviour by coordinator ruling, not a fault on the base branch.
Single source: Searched `.hooks/` for `merge-tree`: `ship_record._merge_tree`, `ship_scope._merged` and `tidy_guards.py` each run it. This change calls `_merge_tree` and adds no copy; the merge of `_merge_tree` and `_merged` stays out, because `ship_scope.py` callers sit beside `shipping.py`, which is open on other branches. The base tip comes from `remote_base` only. The command name lives in `DELIVER_COMMANDS` and the guarded parser.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 21 Dec 2026 assigns the plan, the local commits and the checks to the builder. The coordinator reviews, pushes and owns delivery.

## Acceptance + steps

Design, the builder's choice where no source states it:

- Name: `candidate`, the word of the scope note ("Build the candidate"); "join" already names the main-into-develop join of hotfixes in this code base.
- `--base origin/develop` and `--base develop` both name the branch `develop` on origin.
- Join: `_merge_tree(candidate commit, member)`. For each joined member that has a later member, `git commit-tree` writes a commit with the parents (candidate, member) and a fixed name, address and date, so the next join finds the real merge bases and a stacked member joins. Git writes objects only; no ref moves.
- Cause: with no earlier joined member, the failed join is the base answer. Else one join of the member alone onto the base tip; else one pair join with each earlier joined member, in order; else the earlier joined members that change a conflicting file (one `git diff` each); when fewer than two do, all earlier joined members. Only joined members are tried as the earlier member, because a member left out is not in the candidate and so cannot be the cause.
- Call count, every member joins, n members: 1 `cat-file --batch-check` (all names), the calls of `remote_base`, n `merge-tree`, n − 1 `commit-tree`. A member that does not join adds at most 1 + j `merge-tree` calls and, for the set, j `git diff` calls (j = earlier joined members).
- A member that shares no history with the base: Git cannot join it, so it does not join (exit 1) and the members after it are still tried.

Rows:

- [ ] Logic: three branches that each pass alone; two of them cannot go together; the third has no link to them. One run names the pair and its files, and reports the third as joined. (brief acceptance) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` checks the five lines word for word and exit 1.
- [ ] Logic: two branches that each pass alone and conflict when combined are found before the closing review of either starts. (#1401 scope note, acceptance) The run needs no review to have started. (brief acceptance) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` runs on branches with no review record.
- [ ] Logic: `hard-eng.py candidate --base <ref> <member> <member> ...` (choose a better plain name if the code base has a clear word for it; say why). A member is a branch name or any commit name that Git resolves. The order of the members is the landing order. (brief) → `tests/test_candidate.py::test_a_member_equal_to_the_base_joins` names a member by its commit id; `tests/test_candidate.py::test_the_landing_order_decides_which_member_is_named`.
- [ ] Logic: It makes sure the base is the real remote tip, in the same way as the owner of that step for `check --base` or `ship` does it. Reuse that function; write no second fetch. (brief step 1) → `tests/test_candidate.py::test_the_base_is_the_remote_tip_not_the_stale_tracking_ref` checks the end line names the tip on origin while the local `origin/develop` is older. `ship_actions.remote_base` is the function it reuses (brief step 1).
- [ ] Logic: It joins the members onto the base tip in the given order, without a checkout and without a change of any branch, index or work tree. (brief step 2, #1401 scope note) Reuse `ship_record._merge_tree` or `ship_scope._merged` (brief step 2, the join owner) → `tests/test_candidate.py::test_a_stacked_member_joins`, and each test of that file asserts the unchanged state in its shared helper. The command calls `_merge_tree`; the two helpers stay apart, because `ship_scope._merged` serves the hotfix join beside `shipping.py`, which is open on other branches (brief step 2).
- [ ] Logic: `shipping.py` and `challenge.py` are open on other branches: read them, do not change them. (brief step 2) → N/A — inspect the diff: neither file changes.
- [ ] Logic: A member that joins is part of the candidate. A member that does not join is left out of the candidate, and the members after it are still tried. So a member with no link to the conflict keeps its own result. (brief step 3) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` puts the third member after the conflicting one and checks the end line.
- [ ] Logic: the base (the member alone does not join onto the base tip: it needs a rebase) (brief step 4, base) → `tests/test_candidate.py::test_a_member_that_conflicts_with_the_base_needs_a_rebase` checks the line, also when an earlier member joined.
- [ ] Logic: else the first earlier member, in landing order, whose join with this member alone fails, with the files (brief step 4, pair; #1401 scope note) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` and `tests/test_candidate.py::test_the_landing_order_decides_which_member_is_named`.
- [ ] Logic: else the set of earlier members that only together fail with it. (brief step 4, set) → `tests/test_candidate.py::test_a_member_that_fails_only_with_two_earlier_members_together` checks that each pair joins and that the line names the two members and the file, and not an earlier member with no link (that last part is the builder's design).
- [ ] Logic: It prints one line for each member and one end line. The end line gives the base commit, the tree id of the candidate and the members in it. It also prints one line that says what this command did not check (brief step 5) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` checks the tree id against Git's own merge of the joined members.
- [ ] Logic: Exit 0 when every member joins, exit 1 when one does not, exit 2 for a name that Git cannot resolve or a base that cannot be reached. (brief step 5) → `tests/test_candidate.py::test_members_that_share_no_file_join_in_every_order` (0), `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` (1), `tests/test_candidate.py::test_an_unknown_name_exits_2_and_changes_nothing` and `tests/test_candidate.py::test_a_base_that_cannot_be_reached_exits_2` (2).
- [ ] Logic: a member with no history shared with the base does not join, with its own line, and exit 1, as brief step 5 gives for a member that does not join. (builder's design for a case that no source names) → `tests/test_candidate.py::test_a_member_with_no_shared_history_does_not_join`.
- [ ] Logic: Each printed line has a test of its words. Give the byte count of the output for three members. (brief step 5) Every line that a fix prints has a test of its words. (brief ends, proof of lines) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` and the tests above check each line word for word; the report gives the byte count.
- [ ] Logic: No hook runs this command. It adds no work to Stop, pre-push, session start or the command guard. Prove it: no import of the new module from a hook path. (brief cost limits; partly: one list comparison in each parser build, and one name in `DELIVER_COMMANDS`) → `tests/test_candidate.py::test_no_hook_entry_loads_the_candidate_module` builds the parsers as the Stop, session and pre-push entries do and finds no `candidate` parser and no `candidate` module.
- [ ] Logic: The work is one `git merge-tree` call for each member, plus the pair calls only for a member that does not join. State the call count as a formula in the plan and pin it in a test for the case of no conflict. (brief cost limits; the `cat-file` and `commit-tree` calls of the formula above are the builder's design) → `tests/test_candidate.py::test_a_run_with_no_conflict_makes_one_merge_tree_call_for_each_member` counts 1 `cat-file`, 3 `merge-tree` and 2 `commit-tree` calls for three members.
- [ ] Logic: No new dependency. No stored record in this slice: the command reads Git and prints. No option beyond `--base` and the members. (brief cost limits) → N/A — inspect the diff: `pyproject.toml` gains only the import sort name; the module writes no file.
- [ ] Logic: It finds conflicts of text (the same lines, a file removed on one side and changed on the other, a rename against a change). (brief, the forms) Where an issue names more than one form ("and the other forms that … already knows"), list the forms and give each a test row or a row that says it is open. (brief ends, forms) → same lines: `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined`; removed against changed: `tests/test_candidate.py::test_the_landing_order_decides_which_member_is_named`; rename against a change: `tests/test_candidate.py::test_a_rename_on_one_side_against_an_edit_on_the_other` (Git's own rule, which the test shows: an edit of other lines follows the rename and joins; an edit of the lines that the rename also changed conflicts).
- [ ] Logic: It does NOT run a check or a test on the joined tree. (brief) The forms it does not find (two additions that pass a size limit together, a test of one member for code that the other changes) stay open for the next slice → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` checks the limit line.
- [ ] Logic: The issue stays open. Use `Refs #1401` in commit messages. (brief) → N/A — inspect the commit messages.
- [ ] Logic: no existing file owns a join of more than two tips, and `shipping.py` is at 994 lines. (brief rulings, new module) → N/A — the reason for the new module `.hooks/candidate.py`.
- [ ] Logic: This is new behaviour, not a fault on the base branch. The escaped-bug step of `he-learn` does not apply. The red-test rule still holds: each test commit is red before its code commit. (brief rulings; it replaces the escaped-bug words of brief flow 3) → N/A — the test commit fails on the unchanged code; the log keeps the output.
- [ ] Logic: The command is registered in `.hooks/deliver.py` (brief rulings) → `tests/test_candidate.py::test_one_run_names_the_pair_and_its_files_and_reports_the_third_as_joined` runs it through `gate_runner.main`.
- [ ] Logic: Find every test and document that lists the commands (`command grep -rn "shard-times" tests/ .agents/ docs/ README.md`) and keep each list true. (brief rulings, command lists) → N/A — the grep finds one list, the README command table: it gains a row and its count goes from 21 to 22. The other hits are a message in `tests/test_shard_workflow.py` and a file name in `env-config.md`, not lists. The `deliver.py` docstring names the command; `doc_checks` reads `DELIVER_COMMANDS`.
- [ ] Logic: A new `.hooks` module joins `known_first_party` in the import sort settings. (brief rulings and Commands) → N/A — `pyproject.toml` `known-first-party`; the static run proves the sort.
- [ ] Logic: Tests build real scratch repositories in a temp folder (brief rulings) → `tests/test_candidate.py::test_members_that_share_no_file_join_in_every_order` and every other test of the file build an origin and a clone with `conftest.init` and `conftest.commit`.
- [ ] Logic: the acceptance case; the order of the members changes which member is named as the one that does not join; a member that conflicts with the base; a member that fails only with two earlier members together; a member that already holds an earlier member (a stacked branch joins); a member equal to the base; a rename on one side against an edit on the other; an unknown name gives exit 2 and changes nothing. (brief rulings, case list) → `tests/test_candidate.py::test_a_stacked_member_joins` and the tests named above, one for each case.
- [ ] Logic: a member that shares no file with any other member joins in every order. (brief rulings, property test) → `tests/test_candidate.py::test_members_that_share_no_file_join_in_every_order` runs all six orders of three members; `hypothesis` is not a test dependency, so no property test is added.
- [ ] Logic: After every case: the branches, the index, the work tree and `git stash list` of the scratch repository are as before. Assert it once in a shared helper. (brief rulings) → `tests/test_candidate.py::test_an_unknown_name_exits_2_and_changes_nothing` and every other test of the file run through one helper that compares every ref, `HEAD`, the index, `git status` and `git stash list` before and after each run.
- [ ] Logic: The smallest change at the owner of the fault. (brief ends, scope) → N/A — inspect the diff: one module, the registration, the README row, the import sort name, one test file.
- [ ] Logic: No check becomes weaker. Name the tests that prove the old stops still stop. No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline. (brief ends, stops) → `tests/test_reuse_evidence.py::test_a_job_that_did_its_work_on_this_tree_is_reused` and `tests/test_ci_usage.py` still pass through the same parsers; no check changes.
- [ ] Logic: No hook becomes slower. Added work is allowed only when it is the fix itself and runs only in the fixed case; every other run costs the same. (brief ends, hook work) Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard). (brief ends, hook report) → N/A — `deliver.py` is on the hook path; the parser is guarded by `sys.argv`; the report says so; the coordinator times it.
- [ ] Logic: No code comment unless one terse line of "why" is needed. Never rewrite a whole file: small exact edits. (brief ends) → N/A — inspect the diff.
- [ ] Logic: No project, client or person name and no local path in a test, the plan, a commit message or a fixture. Use plain made-up names. (brief ends, privacy) → N/A — inspect the diff and the commit messages.
- [ ] Logic: Remove dead old code only in the functions you touch, and only with proof that nothing calls it. (brief ends) → N/A — inspect the diff.
- [ ] Logic: The plan holds the line `Delivery target: Merge`. (brief flow 1) → N/A — the Verification section.
- [ ] Logic: You may start exactly one subagent for this, with the model of the `reasoning` role in `.agents/models.json`. (brief flow 2) → N/A — the `Reviewer:` line.
- [ ] Logic: Run the plan check, then commit the plan alone as the first commit. (brief flow 3) → N/A — inspect the history.
- [ ] Logic: One issue, one test commit, one fix commit. (brief flow 4) a test commit that is red on the unchanged code (run it, keep the failing output in your log) (brief flow 4) A failing assertion must not print a mapping built from the process environment: assert on the one value. (brief flow 4) → N/A — inspect the history, the tests and the red log.
- [ ] Logic: After each fix run only its focused tests: the test files that call the changed function, found by `command grep -rn "<function name>" tests/`. Guard an empty list: never run `pytest` with no file argument. (brief flow 5) → N/A — the logs.
- [ ] Logic: When every issue is done, once: static, then quick (brief flow 6) Repair every finding in its own commit, also one that is not from your change. (brief flow 6) Then run the rest shard one time (`check --base origin/develop --shard rest --plan-stage Ready`, about 20 seconds) (brief flow 6) Also run each changed test file one time with `CI=true` in the environment of pytest (brief flow 6) → N/A — the logs, the exit codes and the history.
- [ ] Logic: Stop and report. Do not push. Do not open a pull request. Do not run `challenge` on your own branch. Do not set the plan to Complete: leave `Status: Ready`. (brief flow 7) → N/A — check the branch and the plan state.
- [ ] Logic: at most 14 commits on the branch. (brief commit count) check the size of each file you change, and move a test to a file with room before you squeeze one. (brief commit count) → N/A — count the commits and the lines of each changed file.
- [ ] Logic: Work only there. (brief Where) Do not call `gh` for them. (brief Where) Keep it current after each part. (brief Where, handover) Stop only your own processes, by PID. (brief Commands) → N/A — the worktree, the handover note and the logs.
- [ ] Logic: Never pipe a test or a check through `tail` or `head`. Never end your turn while one of your runs is going. (brief Commands) commit with the repo's set identity. No co-author line. One ref for each `git rev-parse`. (brief Commands) Ask the person nothing. Call no secret tool. If a needed file is missing, stop and report its path. (brief Commands) → N/A — the logs and the history.
- [ ] Logic: must print `order: None`. (brief Commands) → N/A — the order check line in the report.
- [ ] Logic: The branch head and the commit count. (brief report) the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. (brief report) which stated faults are now gone and which stay open, in words that I can post on the issue. Say "partly fixed" where a part stays open. (brief report) What the second reader found and what you changed for it. (brief report) The static and quick results with exit codes and log paths, and the commit order line. (brief report) Anything you dropped, with the reason. What you did not check. (brief report) → N/A — the final message.

## Baseline + execution

Result: Passed
Evidence: On unchanged code at `4975f45be`, the tests of the deliver parsers, the merge-tree helper and the remote base (`tests/test_pre_push_challenge_and_speed.py`, `tests/test_merged_ui_route.py`, `tests/test_ship_status.py`, `tests/test_shipping_delivered.py`, `tests/test_nightly_e2e_contract.py`, `tests/test_ci_usage.py`, `tests/test_reuse_evidence.py`) gave 287 passed.
Execution: One builder; the one second reader of the sources and this plan. The coordinator runs the review through `challenge`, the push and the pull request.

## Risks + recovery

A future Git could change the `merge-tree` output. `_merge_tree` already stops on Git older than 2.38; the tests run real Git. Recovery: the command writes no ref, so a wrong answer costs one rerun.

## ux_reference

N/A — no visual surface changes; a command prints lines.

## Verification

Result: Pending
Evidence: Builder's runs: on the unchanged code the 14 tests of `tests/test_candidate.py` failed on their assertions (argparse refused the command; the hook test found no name in `DELIVER_COMMANDS`). With the change, the 14 passed; the 12 test files that read `deliver.py` plus `tests/test_reuse_evidence.py` gave 499 passed; the doc-check tests that read the command set gave 164 passed. The output for the three members of the acceptance case is 288 bytes. Pending — static, quick, the order check and the rest shard.
E2E: N/A — a local command with no interactive journey; the tests run it on real scratch repositories.
Real service: N/A — no outside service; Git runs against a local origin.
AI calls: N/A — no model call.
Retro: Pending — at task end, by HE Learn's Retro section; the escaped-bug step does not apply (new behaviour).
Delivery target: Merge
Delivery: Pending — required remote proof.
