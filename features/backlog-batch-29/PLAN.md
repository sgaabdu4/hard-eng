# Review repairs after repeated findings (#1588)

Status: Complete

## Outcome + scope

Change repair advice after consecutive findings in the same file, count origins and drop stale closing points after a base move.
Journeys: N/A — local review output and Git records only.

## Sources + coverage

Sources: issue #1588, read in full; issue #1133, read in full as background on item 1 only; builder-brief.md of 21 Dec 2026, read in full; Coordinator additions of 21 Dec 2026, read in full; Coordinator text rulings of 21 Dec 2026, read in full; Coordinator repair 1 rulings of 21 Dec 2026, read in full; Coordinator repair 2 ruling and its addition of 21 Dec 2026, read in full.
Reviewer: One reasoning reader saw only the three sources and plan. It found gaps in repeat advice, red and green proof, conditional limits, source handling, command restrictions and reporting. Added rows for these. Split out work already shipped under #1133, marked the cap unplanned and narrowed the carry and blocking claims to findings rounds and existing blockers.
Deliverables: None

- Coordinator 1: In scope — a fault that moved to another file is not seen
- Coordinator 2, repair: In scope — made by a repair
- Coordinator 2, first change: In scope — first change
- Coordinator 2, join: In scope — "made by a join": the line is not changed by the branch, and it was changed on the base after the base point of the last reviewed head
- Coordinator 2, base: In scope — not changed by the branch and already in the base at the last reviewed head
- Coordinator 3: In scope — Say in the plan whether those steps apply to these texts and what they ask.
- Coordinator 3, model runs: In scope — Do not start a model run for them
- Text ruling 1: In scope — Sentences that are not part of this change go back word for word
- Text ruling 2: In scope — say how they fit: in this round, fix or decline each listed `must fix` point
- Text ruling 3: In scope — Say when a finding on a base line is declined and when it is fixed
- Text ruling 4: In scope — Add one sentence, printed with it, that says what is counted and what each of the four words means
- Text ruling 5: In scope — Explain the words in the text itself
- Text ruling 6: In scope — say that the repeated-file check compares file names across consecutive reviews
- Text judge case: In scope — Add one reading case to the case module that `tests/agent_checks.py` uses
- Repair 1 ruling 1: In scope — a closing point is dropped only when its file was in the branch diff at the reviewed head and is not in the branch diff now
- Repair 1 ruling 1, restored test: In scope — Put that test back to its form on `dde2a93a9`
- Repair 1 ruling 2: In scope — a placed `must fix` on a path that a repair commit deleted counts as made by a repair
- Repair 1 ruling 3: In scope — A stored record with no `origins` key is an old record: print no origins line for it
- Repair 2 ruling: In scope — a deleted path is `first_change` only when P is yes and L is no

- #1588 item 1 and brief 1 (1): In scope — When two rounds in a row each have a `must fix` in one file, the text that `challenge` prints after the review names each such file.
- #1588 item 1 and brief 1 (2): In scope — stop case repairs in that file
- #1588 item 1 and brief 1 (3): In scope — name the one cause
- #1588 item 1 and brief 1 (4): In scope — write one closed rule for the whole family of inputs, with "every other case exactly as the base"
- #1588 item 1 and brief 1 (5): In scope — list the counterexamples
- #1588 item 1 and brief 1 (6): In scope — prove the rule with one generated table whose expected values come from a run on the base branch
- #1588 item 1 and brief 1 (7): In scope — or remove the added part
- #1588 item 1 and brief 1 (8): In scope — three records on one file (named)
- #1588 tests and brief 1 (1): In scope — records on three different files (no hot file named)
- #1588 tests and brief 1 (2): In scope — two rounds on one file with a clean round between them (not named: the rounds are not in a row)
- Brief 2 (1): In scope — After a review with findings, `challenge` prints one count line.
- Brief 2 (2): In scope — It sorts each placed `must fix` by its line, with Git facts only and no model call
- Brief 2 (3): In scope — on a line that a commit after the last reviewed head changed ("made by a repair")
- Brief 2 (4): In scope — on a line that the branch changed before that ("first change")
- Brief 2 (5): In scope — on a line that the branch did not change ("base", which the code already separates: see `NOT_COUNTED`)
- Brief 2 (6): In scope — In round one there is no "made by a repair" class.
- Brief 2 (7): In scope — The same counts go into the stored record, so a later reader can sum rounds by cause.
- Brief 2 (8): In scope — Use the record files that exist
- Brief 2 (9): In scope — add no new stored state beyond fields of that record.
- #1588 item 2 and brief 3 (1): In scope — in a repair round, fix or decline the listed `must fix` points and remove dead code only.
- #1588 item 2 and brief 3 (2): In scope — No new behaviour, no fix of a base fault, no rebase onto an unmerged branch.
- #1588 item 2 and brief 3 (3): In scope — Give the byte count of the printed text before and after.
- #1588 item 3 and brief 4 (1): In scope — Filter them to files in the diff.
- #1588 item 3 and brief 4 (2): In scope — a point on an unchanged line of a file that stays in the diff is kept.
- Brief, carried record (1): In scope — A clean record that is carried across a plan-only commit or a rebase must still carry after your change
- Brief, carried record (2): In scope — a carried round is not a "round with findings".
- Brief, carried record (3): In scope — Name the tests that prove both.
- Brief, why and ends (1): In scope — No fixed cap on rounds.
- Brief, why and ends (2): In scope — No real risk is skipped.
- Brief, why and ends (3): In scope — No check becomes weaker.
- Brief, why and ends (4): In scope — Name the tests that prove the old stops still stop.
- Brief, why and ends (5): In scope — Every line that a fix prints has a test of its words.
- #1588 suggestion and brief, ends (1): In scope — None adds an approval step, a stored state or always-loaded text.
- #1588 suggestion and brief, ends (2): In scope — The smallest change at the owner of the fault.
- #1588 suggestion and brief, ends (3): In scope — No new check, no new option, no new dependency.
- #1588 suggestion and brief, ends (4): In scope — No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.
- #1588 suggestion and brief, ends (5): In scope — No hook becomes slower.
- #1588 suggestion and brief, ends (6): In scope — Added work is allowed only when it is the fix itself and runs only in the fixed case
- #1588 suggestion and brief, ends (7): In scope — Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard).
- #1588 suggestion and brief, ends (8): In scope — No code comment unless one terse line of "why" is needed.
- #1588 suggestion and brief, ends (9): In scope — Never rewrite a whole file: small exact edits.
- #1588 suggestion and brief, ends (10): In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- #1588 suggestion and brief, ends (11): In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief, line limits (1): In scope — No file passes 1,000 lines.
- Brief, line limits (2): In scope — Move the printed texts to the module that owns them
- Brief, line limits (3): In scope — No new module unless a file would pass 1,000 lines
- Brief, line limits (4): In scope — move a test to a file with room before you squeeze one.
- Brief, where and flow (1): In scope — Work only there.
- Brief, where and flow (2): In scope — Do not call `gh` for them.
- Brief, where and flow (3): In scope — copy it there as `builder-brief.md` before you start the reader of step 2.
- Brief, where and flow (4): In scope — Keep it current after each part.
- Brief, where and flow (5): In scope — Follow `he-plan` (compact plan) and `he-build`.
- Brief, where and flow (6): In scope — One coverage row for each thing that a source asks for
- Brief, where and flow (7): In scope — Give it only the folder `b29/sources/` and a copy of your plan in that folder
- Brief, where and flow (8): In scope — Repair each one, then write what it found on the `Reviewer:` line.
- Brief, where and flow (9): In scope — Start no other subagent.
- Brief, where and flow (10): In scope — Run the plan check, then commit the plan alone as the first commit.
- Brief, flow 3 to 5 (1): In scope — the regression test is the prevention.
- Brief, flow 3 to 5 (2): In scope — Write no new rule text and build no new check for it.
- Brief, flow 3 to 5 (3): In scope — Say on the plan's Retro line what you did.
- Brief, flow 3 to 5 (4): In scope — One issue, one test commit, one fix commit.
- Brief, flow 3 to 5 (5): In scope — A failing assertion must not print a mapping built from the process environment: assert on the one value.
- Brief, flow 3 to 5 (6): In scope — After each fix run only its focused tests
- Brief, flow 3 to 5 (7): In scope — Guard an empty list: never run `pytest` with no file argument.
- Brief, flow 3 to 5 (8): In scope — If a red test cannot be made for a part because the fault is already gone, do not change code for it.
- Brief, flow 6 and 7, commands and report (1): In scope — static, then quick
- Brief, flow 6 and 7, commands and report (2): In scope — Repair every finding in its own commit
- Brief, flow 6 and 7, commands and report (3): In scope — Then check the commit order.
- Brief, flow 6 and 7, commands and report (4): In scope — Then run the rest shard one time
- Brief, flow 6 and 7, commands and report (5): In scope — run each changed test file one time with `CI=true`
- Brief, flow 6 and 7, commands and report (6): In scope — at most 30 commits on the branch.
- Brief, flow 6 and 7, commands and report (7): In scope — Stop and report.
- Brief, flow 6 and 7, commands and report (8): In scope — Do not push.
- Brief, flow 6 and 7, commands and report (9): In scope — Do not open a pull request.
- Brief, flow 6 and 7, commands and report (10): In scope — Do not run `challenge` on your own branch.
- Brief, flow 6 and 7, commands and report (11): In scope — leave `Status: Ready`.
- Brief, flow 6 and 7, commands and report (12): In scope — Never pipe a test or a check through `tail` or `head`.
- Brief, flow 6 and 7, commands and report (13): In scope — Never end your turn while one of your runs is going.
- Brief, flow 6 and 7, commands and report (14): In scope — Stop only your own processes, by PID.
- Brief, flow 6 and 7, commands and report (15): In scope — commit with the repo's set identity.
- Brief, flow 6 and 7, commands and report (16): In scope — No co-author line.
- Brief, flow 6 and 7, commands and report (17): In scope — Ask the person nothing.
- Brief, flow 6 and 7, commands and report (18): In scope — Call no secret tool.
- Brief, flow 6 and 7, commands and report (19): In scope — If a needed file is missing, stop and report its path.
- Brief, flow 6 and 7, commands and report (20): In scope — Anything you dropped, with the reason. What you did not check.
- #1588 reproduction and tests, brief 1 and 3 (1): In scope — Group the `must fix` places by file and by round.
- #1588 reproduction and tests, brief 1 and 3 (2): In scope — In place of the general round text it says, in few words
- #1588 reproduction and tests, brief 1 and 3 (3): In scope — Keep the text short
- #1588 reproduction and tests, brief 1 and 3 (4): In scope — Each change needs a red test first.
- Brief, limits and ends (1): In scope — If a part cannot be done without one of these, stop and report.
- Brief, limits and ends (2): In scope — read `.hooks/challenge_carry.py` first.
- Brief, limits and ends (3): In scope — before you add words
- Brief, limits and ends (4): In scope — check the size of each file you change
- Brief, limits and ends (5): In scope — if you add one, the plan has a row that says why.
- Brief, limits and ends (6): In scope — A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings.
- Brief, limits and ends (7): In scope — list the forms and give each a test row or a row that says it is open.
- Brief, limits and ends (8): In scope — Use plain made-up names.
- Brief, limits and ends (9): In scope — Record the proof (test name or code line) in your report.
- Brief, where and flow 1 to 3 (1): In scope — branch `fix/review-loop-hot-file-1588`
- Brief, where and flow 1 to 3 (2): In scope — Your handover note
- Brief, where and flow 1 to 3 (3): In scope — Your logs
- Brief, where and flow 1 to 3 (4): In scope — Read `AGENTS.md`, `AGENTS.override.md` and `.agents/skills/he/SKILL.md` in the worktree.
- Brief, where and flow 1 to 3 (5): In scope — with the acceptance words copied from the source, not rewritten.
- Brief, where and flow 1 to 3 (6): In scope — its decider is "Coordinator ruling, 20 Dec 2026"
- Brief, where and flow 1 to 3 (7): In scope — before the first code commit.
- Brief, where and flow 1 to 3 (8): In scope — with the model of the `reasoning` role in `.agents/models.json`.
- Brief, where and flow 1 to 3 (9): In scope — If the skill asks for more than a test, name what it asks in your report and do not build it.
- Brief, flow 4 to 6 (1): In scope — a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green.
- Brief, flow 4 to 6 (2): In scope — found by `command grep -rn "<function name>" tests/`
- Brief, flow 4 to 6 (3): In scope — When every issue is done, once: static, then quick
- Brief, flow 4 to 6 (4): In scope — also one that is not from your change.
- Brief, flow 4 to 6 (5): In scope — must print `order: None`.
- Brief, commands (1): In scope — use `python3`.
- Brief, commands (2): In scope — use `command grep`.
- Brief, commands (3): In scope — with the output written to a log file.
- Brief, commands (4): In scope — Read failures from the top of the log.
- Brief, commands (5): In scope — Start a long command as a background run and wait for its end notice.
- Brief, commands (6): In scope — Never `pkill` or `pgrep -f` by command text
- Brief, commands (7): In scope — One ref for each `git rev-parse`.
- Brief, report (1): In scope — in your final message
- Brief, report (2): In scope — The branch head and the commit count.
- Brief, report (3): In scope — the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path.
- Brief, report (4): In scope — which stated faults are now gone and which stay open, in words that I can post on the issue.
- Brief, report (5): In scope — Say "partly fixed" where a part stays open.
- Brief, report (6): In scope — What the second reader found and what you changed for it.
- Brief, report (7): In scope — The static and quick results with exit codes and log paths, and the commit order line.
- a required plan line for the rule: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "Not in this batch: a required plan line for the rule, a round cap, a change to the reviewer prompt (`PROMPT`), a new option or mode."
- a round cap (unplanned): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "Not in this batch: a required plan line for the rule, a round cap, a change to the reviewer prompt (`PROMPT`), a new option or mode."
- a change to the reviewer prompt (`PROMPT`): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "Not in this batch: a required plan line for the rule, a round cap, a change to the reviewer prompt (`PROMPT`), a new option or mode."
- a new option or mode: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "Not in this batch: a required plan line for the rule, a round cap, a change to the reviewer prompt (`PROMPT`), a new option or mode."
- #1133 item 1, delta, carry extensions, checks and round numbers: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "background on item 1 only; fix nothing else from it"
- #1133 items 2 and 6 and measurements (items 3 to 5 shipped): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "background on item 1 only; fix nothing else from it"
- Hook timing: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "The coordinator times them."
- Review, push and pull request: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief "A coordinator reviews, pushes and opens the pull request."

## Repository context

Owners: .hooks/challenge.py saves the verdict and shows the working session its findings. .hooks/challenge_label.py owns output. .hooks/challenge_tree.py reads Git line changes. .hooks/challenge_bundle.py selects closing points.
Same cause: #1642 helped show blockers, and #1533 helped limit new points. Neither compares consecutive files or filters old points after a base move. Searched the review, host, carry, bundle, tree and shipping paths including replay and failed retries.
Single source: Reuse finding_lines and undotted for places, the existing Git diff reader for origins and closing scope for both prompt data and verdict. Move repair text to challenge_label. No other definitions found in hooks.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous local implementation and commits under the batch 29 brief. Coordinator owns delivery.

## Acceptance + steps

- [x] Regression: #1588 item 1 and brief 1. “When two rounds in a row each have a `must fix` in one file, the text that `challenge` prints after the review names each such file.” “stop case repairs in that file” “name the one cause” “write one closed rule for the whole family of inputs, with "every other case exactly as the base"” “list the counterexamples” “prove the rule with one generated table whose expected values come from a run on the base branch” “or remove the added part” “three records on one file (named)” → `tests/test_challenge_rules.py::test_consecutive_findings_name_each_repeated_file` repeat advice replaces general advice from the second round. Files `.hooks/challenge.py`, `.hooks/challenge_label.py`.
- [x] Logic: #1588 tests and brief 1. “records on three different files (no hot file named)” “two rounds on one file with a clean round between them (not named: the rounds are not in a row)” → `tests/test_challenge_rules.py::test_separate_findings_keep_general_advice` no repeat advice. Control row: the base also gives no repeat advice for these inputs, and the test passes on the red commit `be49d6edc`. No part of this acceptance fails before the fix, so it has no `Regression:` test.
- [x] Regression: Brief 2. “After a review with findings, `challenge` prints one count line.” “It sorts each placed `must fix` by its line, with Git facts only and no model call” “on a line that a commit after the last reviewed head changed ("made by a repair")” “on a line that the branch changed before that ("first change")” “on a line that the branch did not change ("base", which the code already separates: see `NOT_COUNTED`)” “In round one there is no "made by a repair" class.” “The same counts go into the stored record, so a later reader can sum rounds by cause.” “Use the record files that exist” “add no new stored state beyond fields of that record.” → `tests/test_challenge_delta_round.py::test_placed_findings_by_origin` read the record and compare printed totals for two revisions. Files `.hooks/challenge.py`, `.hooks/challenge_host.py`, `.hooks/challenge_tree.py`.
- [x] Regression: #1588 item 2 and brief 3. “in a repair round, fix or decline the listed `must fix` points and remove dead code only.” “No new behaviour, no fix of a base fault, no rebase onto an unmerged branch.” “Give the byte count of the printed text before and after.” → `tests/test_challenge_rules.py::test_repair_scope` check the words, take the repair step and compare UTF-8 sizes. Files `.hooks/challenge_label.py`.
- [x] Regression: #1588 item 3 and brief 4. “Filter them to files in the diff.” “a point on an unchanged line of a file that stays in the diff is kept.” → `tests/test_challenge_delta_round.py::test_closing_points_after_the_base_moves` after the base moves only the surviving file has a point in the bundle and verdict. Files `.hooks/challenge.py`, `.hooks/challenge_bundle.py`, `.hooks/challenge_tree.py`.
- [x] Brief, carried record. “A clean record that is carried across a plan-only commit or a rebase must still carry after your change” “a carried round is not a "round with findings".” “Name the tests that prove both.” → `tests/test_challenge_rules.py::test_separate_findings_keep_general_advice` check that carry adds no findings round, plus `tests/test_challenge_carry.py::test_a_plan_only_commit_after_a_clean_review_ships_with_no_new_round` and `tests/test_challenge_carry.py::test_a_clean_review_carries_across_a_disjoint_base_rebase`.
- [x] Brief, why and ends. “No fixed cap on rounds.” “No real risk is skipped.” “No check becomes weaker.” “Name the tests that prove the old stops still stop.” “Every line that a fix prints has a test of its words.” → `tests/test_challenge_rules.py::test_each_place_of_a_weighted_finding_needs_its_own_answer_before_ship` existing blockers still stop shipping, including `tests/test_challenge_worth_fixing.py::test_a_must_fix_with_no_place_keeps_the_round_at_findings`.
- [x] #1588 suggestion and brief, ends. “None adds an approval step, a stored state or always-loaded text.” “The smallest change at the owner of the fault.” “No new check, no new option, no new dependency.” “No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.” “No hook becomes slower.” “Added work is allowed only when it is the fix itself and runs only in the fixed case” “Say in your report which fixes touch code that a hook runs (Stop, pre-push, session, guard).” “No code comment unless one terse line of "why" is needed.” “Never rewrite a whole file: small exact edits.” “No project, client or person name and no local path in a test, the plan, a commit message or a fixture.” “Remove dead old code only in the functions you touch, and only with proof that nothing calls it.” → N/A — checked on the diff from `dde2a93a9`: no approval step, no stored state beyond the `origins` field of the existing record and no always-loaded text; no new check, option or dependency; no suppression, skip marker, ignore comment, allowlist entry or baseline; no added code comment; small edits only; no project, client or person name and no local path. The fixes change `challenge` code and `comments.changed_lines`, which other modules also import; its new parameter is optional, so other callers keep their output. The origin work runs only after a review with placed `must fix` lines. Hook work on `5e6292bac` against `dde2a93a9`: the stop, pre-push, session, guard and guard-sibling entries each say yes for counts and yes for CPU time.
- [x] Brief, line limits. “No file passes 1,000 lines.” “Move the printed texts to the module that owns them” “No new module unless a file would pass 1,000 lines” “move a test to a file with room before you squeeze one.” → N/A — count lines and keep repair output in the existing challenge_label module because challenge has 997 lines. After the rebase onto `b0f901dda`, `comments.py` had 1,005 lines: 8 from this branch and 15 from the base. As a result of the rebase, a `Move:` commit moved `is_ancestor` and `whole_branch_balance` unchanged to `removed_tests.py`, which owns the assertion balance of removed tests. Now `comments.py` has 983 lines and `removed_tests.py` 834.
- [x] Brief, where and flow. “Work only there.” “Do not call `gh` for them.” “copy it there as `builder-brief.md` before you start the reader of step 2.” “Keep it current after each part.” “Follow `he-plan` (compact plan) and `he-build`.” “One coverage row for each thing that a source asks for” “Give it only the folder `b29/sources/` and a copy of your plan in that folder” “Repair each one, then write what it found on the `Reviewer:` line.” “Start no other subagent.” “Run the plan check, then commit the plan alone as the first commit.” → N/A — all work ran in the assigned checkout on the assigned branch with no `gh` call. The brief copy `builder-brief.md`, the source copies and the handover note are in the batch log folder. One source reader ran, and its gaps are on the `Reviewer:` line. No other subagent ran. The plan alone is the first commit.
- [x] Brief, flow 3 to 5. “the regression test is the prevention.” “Write no new rule text and build no new check for it.” “Say on the plan's Retro line what you did.” “One issue, one test commit, one fix commit.” “A failing assertion must not print a mapping built from the process environment: assert on the one value.” “After each fix run only its focused tests” “Guard an empty list: never run `pytest` with no file argument.” “If a red test cannot be made for a part because the fault is already gone, do not change code for it.” → N/A — each part and each ruling has a red test commit before its fix commit, and the order check prints `order: None`. The Retro line says what was done. No new rule text or check. Assertions compare single values, never a mapping from the process environment. Each fix ran only its focused tests, and each `pytest` run named its files. No code changed for a part without a red test.
- [x] Brief, flow 6 and 7, commands and report. “static, then quick” “Repair every finding in its own commit” “Then check the commit order.” “Then run the rest shard one time” “run each changed test file one time with `CI=true`” “at most 30 commits on the branch.” “Stop and report.” “Do not push.” “Do not open a pull request.” “Do not run `challenge` on your own branch.” “leave `Status: Ready`.” “Never pipe a test or a check through `tail` or `head`.” “Never end your turn while one of your runs is going.” “Stop only your own processes, by PID.” “commit with the repo's set identity.” “No co-author line.” “Ask the person nothing.” “Call no secret tool.” “If a needed file is missing, stop and report its path.” “Anything you dropped, with the reason. What you did not check.” → N/A — static 5 and quick 7 gates passed, then `order: None`, then the rest shard 22 gates once, and each changed test file once with `CI=true`. Each finding was repaired in its own commit, except the last types finding: at the commit limit it was amended into the last unpushed commit. The coordinator raised the limit from 30 to 34, and the branch has 34 commits. No push, no pull request, and `challenge` only where a coordinator brief asked for it. The plan stayed `Status: Ready` until the coordinator asked for Complete. No check through `tail` or `head`; runs waited for end notices; runs were stopped only by their own task. All commits use the repo identity with no co-author line. No question to the person, no secret tool and no missing file.

- [x] #1588 reproduction and tests, brief 1 and 3. Group the `must fix` places by file and by round. In place of the general round text it says, in few words Keep the text short Each change needs a red test first. → N/A — the repeat advice groups the `must fix` places by file over the last two findings rounds and replaces the general round text (`tests/test_challenge_rules.py::test_consecutive_findings_name_each_repeated_file`); `tests/test_challenge_rules.py::test_repair_scope` compares the byte sizes; each change had a red test commit first.
- [x] Brief, limits and ends. If a part cannot be done without one of these, stop and report. read `.hooks/challenge_carry.py` first. before you add words check the size of each file you change if you add one, the plan has a row that says why. A new `.hooks` module, if one is truly needed, must join `known_first_party` in the import sort settings. list the forms and give each a test row or a row that says it is open. Use plain made-up names. Record the proof (test name or code line) in your report. → N/A — no part needed a stop. `challenge_carry.py` was read first. Line counts were checked for each changed file; the largest are `challenge.py` with 997 and `comments.py` with 983 after the move. No new module, so no import sort change. The forms of the rulings have table rows in `tests/test_challenge_closing_scope.py::test_closing_points_by_diff_state_after_a_base_move` and `tests/test_challenge_delta_round.py::test_origin_of_each_path_state_and_change_time`. Names are made up, and each report named its proofs.
- [x] Brief, where and flow 1 to 3. branch `fix/review-loop-hot-file-1588` Your handover note Your logs Read `AGENTS.md`, `AGENTS.override.md` and `.agents/skills/he/SKILL.md` in the worktree. with the acceptance words copied from the source, not rewritten. its decider is "Coordinator ruling, 20 Dec 2026" before the first code commit. with the model of the `reasoning` role in `.agents/models.json`. If the skill asks for more than a test, name what it asks in your report and do not build it. → N/A — the work is on branch `fix/review-loop-hot-file-1588`, with the handover note and the logs in the batch log folder. The three instruction files were read. Acceptance words are copied in quotes, and the deferral rows name the coordinator ruling of 20 Dec 2026. The plan commit came before the first code commit, the source reader used the `reasoning` model, and the skill asked for nothing beyond tests.
- [x] Brief, flow 4 to 6. a test commit that is red on the unchanged code (run it, keep the failing output in your log), then a fix commit that makes it green. found by `command grep -rn "<function name>" tests/` When every issue is done, once: static, then quick also one that is not from your change. must print `order: None`. → N/A — each red test failed on the unchanged code with its output kept in a log, then its fix commit made it pass. Callers were found with `command grep -rn`. Static, then quick, ran once at the end of each pass, with no finding outside the change. The order check prints `order: None`.
- [x] Brief, commands. use `python3`. use `command grep`. with the output written to a log file. Read failures from the top of the log. Start a long command as a background run and wait for its end notice. Never `pkill` or `pgrep -f` by command text One ref for each `git rev-parse`. → N/A — runs used `python3` and `command grep`, wrote each output to a log and were read from the top. Long runs ran in the background with end notices. No `pkill` or `pgrep -f`, one ref for each `git rev-parse`, and no destructive Git command.
- [x] Brief, report. in your final message The branch head and the commit count. the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. which stated faults are now gone and which stay open, in words that I can post on the issue. Say "partly fixed" where a part stays open. What the second reader found and what you changed for it. The static and quick results with exit codes and log paths, and the commit order line. → N/A — each pass ended with a report to the coordinator: head, commit count, red lines, fix commit, files, focused pass counts, hook paths, open parts, reader result, static and quick exit codes with log names, the order line and what was not checked.

- [x] Coordinator 1. a fault that moved to another file is not seen → `tests/test_challenge_rules.py::test_move_to_another_file_states_the_limit` sees the warning and no guessed link. A partial move can match copied or unrelated lines. Git similarity and blame cannot prove a shared fault cheaply and exactly.
- [x] Coordinator 2, repair. made by a repair → `tests/test_challenge_delta_round.py::test_placed_findings_by_origin` counts a branch edit since the last reviewed head.
- [x] Coordinator 2, first change. first change → `tests/test_challenge_delta_round.py::test_placed_findings_by_origin` counts an earlier branch edit.
- [x] Coordinator 2, join. "made by a join": the line is not changed by the branch, and it was changed on the base after the base point of the last reviewed head → `tests/test_challenge_delta_round.py::test_join_origins_after_rebase` identifies the new base line even after a branch insertion. The old review holds its base in `covers`.
- [x] Coordinator 2, base. not changed by the branch and already in the base at the last reviewed head → `tests/test_challenge_delta_round.py::test_join_origins_after_rebase` distinguishes old base lines. This narrows brief 2.
- [x] Coordinator 3. Say in the plan whether those steps apply to these texts and what they ask. → N/A — AGENTS.override.md applies to FIX_RULES and ROUNDS because agents read these rules. Before independent review the coordinator runs the Writing Great Skills Reader, then one Claude and one Codex `tests/agent_checks.py --judge` case reading the changed text.
- [x] Coordinator 3, model runs. Do not start a model run for them → N/A — superseded by the coordinator ruling of 21 Dec 2026: the builder ran one Claude and one Codex `--judge` run of `repeat-file-advice` on each of five heads, with logs `judge-claude-r1.log` to `judge-claude-r4.log`, `judge-codex-r1.log` to `judge-codex-r4.log`, and `judge-claude.log` and `judge-codex.log` for round 5, in the batch log folder.
- [x] Logic: Text ruling 1. “Sentences that are not part of this change go back word for word” — what counts as a real finding, the `must fix` and `worth fixing` sentence, the smallest correct fix and its two ways out, the trace after a fix, the `Review declined` form and the owner's product choice with `<plan>:<line>` are the `dde2a93a9` sentences, byte for byte → `tests/test_challenge_rules.py::test_repair_scope` compares the whole printed repair text.
- [x] Logic: Text ruling 2. “say how they fit: in this round, fix or decline each listed `must fix` point”; for each mistake that you fix, fix every place in the change that has it, also a place that the reviewer did not cite; remove dead code; make no other repair → `tests/test_challenge_rules.py::test_repair_scope`.
- [x] Logic: Text ruling 3. “Say when a finding on a base line is declined and when it is fixed”: the base gives the same fault with no part of this change, so decline it in a `Review declined` line with that evidence; this change made the fault reachable, so fix the change; no new behaviour beyond the intended outcome; no rebase onto an unmerged branch → `tests/test_challenge_rules.py::test_repair_scope`.
- [x] Logic: Text ruling 4. “Add one sentence, printed with it, that says what is counted and what each of the four words means”, as `.hooks/challenge_tree.py` sorts. The counts keep the places that the round marks as not counted and leave out a `must fix` with no place; the text says so, so no code path changes → `tests/test_challenge_delta_round.py::test_placed_findings_by_origin` checks the words after the count line.
- [x] Logic: Text ruling 5. “Explain the words in the text itself”: case repairs, the shared cause, the rule with every other input as on the base, the table rows, the two sources of expected values, findings that do not share the cause and the way out → `tests/test_challenge_rules.py::test_consecutive_findings_name_each_repeated_file` checks the whole text.
- [x] Logic: Text ruling 6. “say that the repeated-file check compares file names across consecutive reviews” and cannot see the same fault after it moves to another file → `tests/test_challenge_rules.py::test_move_to_another_file_states_the_limit`.
- [x] Logic: Text judge case. “Add one reading case to the case module that `tests/agent_checks.py` uses”: `repeat-file-advice` gives the printed output of a first and a second findings round and grades what the agent does next; `judge_rubric` moves to `tests/judge_cache.py`, so the case module uses it with no circular import → `tests/test_agent_rule_cases.py::test_repeat_advice_prompt_holds_the_printed_text`, then one Claude and one Codex `--judge` run.

- [x] Logic: Repair 1 ruling 1. “after a base move, a closing point is dropped only when its file was in the branch diff at the reviewed head and is not in the branch diff now. Every other point is kept, exactly as on the base `dde2a93a9`.” “Only the row "yes, then no" drops.” “Round 2 must keep the point and end with findings.” → `tests/test_challenge_closing_scope.py::test_a_point_on_an_unchanged_caller_survives_a_rebase` and `tests/test_challenge_closing_scope.py::test_closing_points_by_diff_state_after_a_base_move`, a table of 8 rows whose kept rows match a run on the base.
- [x] Logic: Repair 1 ruling 1, restored test. “Put that test back to its form on `dde2a93a9`. It must pass in that form.” → `tests/test_challenge.py::test_earlier_findings_survive_a_rebase_onto_a_moved_base`.
- [x] Logic: Repair 1 ruling 2. “a placed `must fix` on a path that a repair commit deleted counts as made by a repair. On a path that the branch deleted before the last reviewed head it counts as first change. The old path of a rename is a deleted path. Every other finding is sorted as now. No added Git call.” → `tests/test_challenge_delta_round.py::test_a_finding_on_a_file_deleted_in_round_one_is_a_first_change`, `tests/test_challenge_delta_round.py::test_a_finding_on_a_file_a_repair_deleted_is_made_by_a_repair` and `tests/test_challenge_delta_round.py::test_origin_of_each_path_state_and_change_time`, a table of 15 rows.
- [x] Logic: Repair 1 ruling 3. “A stored record with no `origins` key is an old record: print no origins line for it. A record whose `origins` is null means that Git failed: keep the failure line.” → `tests/test_challenge_worth_fixing.py::test_an_old_record_prints_no_origins_and_a_git_failure_keeps_its_line`.
- [x] Logic: Repair 2 ruling. “A "deleted path" is a path that the diff from the review base to the reviewed revision deletes. The old path of a rename is a deleted path.” “P: the path exists at the previous base (the base that the last reviewed head covered). L: the path exists at the last reviewed head.” “a deleted path is `first_change` only when P is yes and L is no. Every other deleted path is `repair`.” “Take P from the diff `previous base..base` that `_base_changes` already reads (a path that this diff adds has P no).” → `tests/test_challenge_delta_round.py::test_origin_of_each_path_state_and_change_time`, run for a rebase, for a merge and for neither, with 12 added rows: the four rows of P and L, each for a deletion and for the old path of a rename, a path that the branch added and a repair removed, a path that the base move removed, and a file that only the moved base added when the branch took neither a rebase nor a merge; the test also counts 3 Git calls after a base move, 2 with neither and 1 in round 1. When the branch takes neither a rebase nor a merge, its merge base with the base branch does not move, so the previous base equals the base, `_base_changes` reads no diff, and every deleted path was at the previous base (P is yes).

## Baseline + execution

Result: Passed
Evidence: At `dde2a93a9`, `uv run pytest` on test_challenge_rules.py, test_challenge_delta_round.py and test_challenge_carry.py passed all 167 tests.
Execution: One builder starts with failing review cases, then fixes the four parts in brief order. Coordinator reviews.

## Risks + recovery

An origin count must not settle a finding. Compare saved verdicts and open points and undo a faulty change before delivery.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: The unchanged code failed 8 of 11 review cases and all 10 output cases. After repair, 12 review cases and 10 output cases passed, with one case in both runs. Ruff and Pyrefly passed on changed files. The 21-file run passed 939 cases and exposed one missing fixture file. The repaired rebase case and the stale-point case then both passed. Text rulings: the exact-output tests failed 15 of 19 on the unchanged text and passed after it. Second rulings: the exact-output tests failed 4 of 4 on the unchanged text and passed after it. Final ruling: the repair-rule test failed on the unchanged decline sentence and passed after it. Eight of the nine old repair sentences stay byte for byte; one is replaced by the scope and base sentences. Judge case `repeat-file-advice`: on `b7b3cd030` Claude passed and Codex failed the rule point; on `cb4b34375`, with a prompt that gave the base function and the requirement, both passed; on `8fc05fd32`, with the open prompt again and the sentence for a part that the base lacks, both failed the rule point and Codex also failed the scope point,. On `86bd358ee`, after the case rule (each point grades one sentence of the text, and the question asks for the cause and the rule), Claude failed only the table point, because it took the expected value of the EUR rate row from a base run, and Codex failed only the rule point, because its rule left the meaning of a comma to the requirement. On `d85394fce`, after the final case ruling (the prompt states the requirement and that no check reports the base fault; each rubric point has a closed fail condition; the decline sentence needs no check report), Claude and Codex both passed all six points: `judge-claude.log` and `judge-codex.log`. Each `sound` sentence has its source in the prompt or the printed text (`t4-sound.log`). Repair 1: ruling 1 tests failed 3 of 3 on the old filter; the base run of the 8-row table kept all 8 rows, so the 6 kept rows match it and only the 2 rows of a file that left the diff drop; the restored test equals its `dde2a93a9` form and passes. Ruling 2 tests failed 3 of 3, with 4 of 15 table rows wrong, all on deleted paths; all pass after the fix. Ruling 3 failed 1 of 2 (the old record) and passes after the fix. No printed sentence changed. End checks: 30 caller test files 1,296 passed; changed test files with `CI=true` 132 passed; static 5, quick 7 and rest 22 gates passed; commit order None. Repair 2: the table test failed 2 of 2 runs (rebase and merge), each on the 2 rows with P no and L no, and the Git counts held; after the fix the delta round file passed 46 of 46. The neither run passed with the same origins on the `2174e3811` hook files and on the fix. Final head `5e6292bac`: the six challenge test files passed 270 (120 and 150 in two runs); the 7 changed test files with `CI=true` passed 227; static 5, quick 7 and the rest shard 22 gates passed; the rest shard owes 5 regression proofs to the tests gate of another shard; the coordinator's red proof run gives RED for all 4 `Regression:` tests; the order check prints `order: None`. Review by another model family: three rounds. Round 1 on `4bd3ea3e7` gave findings; its record counts 5 first change and 0 base, from 4 `must fix` lines and one `worth fixing` line that quotes the words "must fix", which the base rule counts as blocking. Round 2 on `2174e3811` gave findings; its record counts 1 made by a repair. Round 3 on `5e6292bac` is clean, with 0 `must fix`. Hook work on `5e6292bac` against `dde2a93a9` (`light.log`): the stop, pre-push, session, guard and guard-sibling entries each print "counts head <= base: yes; CPU difference inside the control band: yes". After the rebase onto `b0f901dda`, `comments.py` had 1,005 lines and HE-FILE-LENGTH refused it. As a result of the rebase, the `Move:` commit moved `is_ancestor` and `whole_branch_balance` unchanged to `removed_tests.py`; `comments.py` has 983 lines and `removed_tests.py` 834. On the moved code, the 42 test files that import either module passed 2,338 tests; the one other test needs `swiftc`, which this machine lacks, and fails the same way before the move.
E2E: N/A — local CLI logic exercised with real Git and a stand-in reviewer.
Real service: N/A — no outside call changes.
AI calls: N/A — Git and existing review records supply the data.
Retro: The test gate missed repeats, repair scope, origins and stale points. The Regression cases above failed before repair and now pass. Local complexity and type findings were fixed under the existing lint and type checks. No new rule or gate. A missing fixture file made `tests/test_challenge.py::test_earlier_findings_survive_a_rebase_onto_a_moved_base` fail. The test now creates the cited file and keeps the same assertion. Failed checks on this branch: the types gate failed twice, in repair 1 on a test record typed too narrowly (fixed in its own commit) and in repair 2 on a round 1 call with `None` and a loop variable read after the loop (fixed in the last commit). The judge case failed in rounds 1 to 4 and passed in round 5 after the case rulings. Review round 1 found the closing point filter and the origin of a deleted path; round 2 found the origin of a path that the base added and a repair deleted. The coordinator's red proof found one `Regression:` row whose test passed before the fix; it is now a `Logic:` control row.
Delivery target: Merge
Delivery: Pending — coordinator review and remote checks.
