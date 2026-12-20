# Two wrong answers of challenge about a review record

Status: Ready

## Outcome + scope

`challenge` finds the carried review at the commit where a branch was reset, so a plan-only commit after a history rebuild carries; a session with its own open request sees a review that became available at its head; and a branch whose head holds the tree of its branch point, with no join since and a clean checkout, gets one "nothing to review" line in both routes, before any step that can write a record. Not in scope: the release line, the list of unreviewed commits in `ship ready` and the `--base` refusal text of #1425 (Later rows), and every other branch of `ask`.
Journeys: N/A — `challenge` is a command-line step; no screen changes; it gains one printed line.

## Sources + coverage

Sources: [#1599](https://github.com/sgaabdu4/hard-eng/issues/1599) body and comment read in full; [#1425](https://github.com/sgaabdu4/hard-eng/issues/1425) body and comment read in full; the coordinator's builder brief of 20 Dec 2026 (batch 11) read in full; the coordinator's repair brief of 20 Dec 2026 (batch 11, review round 1) and the round 1 review read in full; the coordinator's repair brief of 20 Dec 2026 (batch 11, review round 2), its ruling on the walk and the round 2 review read in full.
Reviewer: A second reader (opus, given only the two issues, the brief and the plan) found 15 points. Accepted: a row for "No other branch of `ask` changes" (1); one `Regression:` row and test for each route, with "a task or a carried record" (2); the untracked file and the changed tracked file have a row for each route (3, 4); the acceptance 2 and acceptance 5 rows copy the issue's words (6, 7); the join row uses the brief's words "still gets a review" (9); rule (d) has its own row (10); the add-and-revert row is labelled by the brief and comment point 1 (11); the comment's two "not checked there" forms are test rows that pin today's answer, as the brief asks to list each form (8, 12, 13); the acceptance 5 line keeps the issue's rule and says what is added (14); the acceptance 2 line says why the named test proves it (15). Partly accepted: the Later rows keep `user`, which the plan check needs, and name the coordinator ruling as the place (5).
Deliverables: None.

- #1599 problem 1 and suggestion 1, a plan-only commit after a history rebuild loses the clean review: In scope — Regression: A plan-only commit after an equal-tree carry onto a branch that was moved by a reset carries with the reason `plan-only`
- #1599 problem 2 and suggestion 2, a session's own open request hides a carry: In scope — Regression: A session with an open request at a head sees a carry that became possible later at that head, and its request file is gone
- Brief #1599 (b), no other branch of `ask` changes: In scope — No other branch of `ask` changes
- Brief #1599 old stop, a branch made from the base: In scope — A branch made from the base with no review gets a round
- Brief #1599 old stop, a reset onto a plain findings record: In scope — A reset onto a commit whose record is a plain findings record gets a round
- Brief #1599 old stop, an open request with no review: In scope — A session with an open request and no review still sees "open, no review yet"
- #1599 comment, the order of every open pull request as a test in the tree: In scope — A clean review, then a plan-only commit carried as `plan-only`, then a rebase onto a base that changed a hook, then `challenge` carries with the reason `same-change-rebase`, after an open round and after a closing round
- #1599 comment, not checked there, two or more plan commits after the review: In scope — With two plan commits after the review, the same order carries with the reason `same-change-rebase`
- #1599 comment, not checked there, a plan commit made after the rebase but before `challenge` runs: In scope — A plan commit made after the rebase but before `challenge` runs gets a round today; the test pins that answer
- Brief #1425 tests and comment point 1, add and revert, the asking route: In scope — Regression: In the asking route, a branch whose only change was added and then reverted gets the one-line answer, and no task and no carried record
- Brief #1425 tests and comment point 1, add and revert, the local route: In scope — Regression: In the local route, a branch whose only change was added and then reverted gets the one-line answer, and no review and no carried record
- #1425 suggestion 1 and acceptance 1, a head equal to its branch point: In scope — `challenge` on a head equal to its branch point, with a clean tree, prints one "nothing to review" line, starts no task and writes no record
- Brief rule (d), one line, exit code, no record and no request file, a test of the whole line: In scope — The answer is one printed line with exit code 0, no record and no request file is written, and a test asserts the whole line
- Brief rule (a), the answer comes before any step that can write or carry a record, and its order with `shown()`: In scope — In each route, a head with nothing to review and an old record at that head prints the "nothing to review" line and writes nothing
- #1425 comment point 2 and brief rule (b), a join with the base tree: In scope — A join that holds the base tree after a hand-resolved conflict still gets a review, in each route
- #1425 comment point 3 and brief rule (c), the route's own status check: In scope — A host session with an untracked source file, or with a changed tracked file, is refused as today
- Brief #1425 tests, the local route with an untracked source file or a changed tracked file: In scope — In the local route, an untracked source file leaves the route as today, and a changed tracked file is refused as today
- #1425 acceptance 2: In scope — A stored "clean" record for an empty diff does not satisfy `ship` for a head that has a non-empty diff against the PR base
- #1425 suggestion 2, the release line: Later — user, Coordinator ruling, 20 Dec 2026: "The other points of the issue (the release line, the list of unreviewed commits in `ship ready`, the `--base` refusal text) are out of scope: each is a `Later` row with the decider" (brief)
- #1425 suggestion 3 and acceptance 3, `ship ready` lists unreviewed commits of a release: Later — user, Coordinator ruling, 20 Dec 2026: "The other points of the issue (the release line, the list of unreviewed commits in `ship ready`, the `--base` refusal text) are out of scope: each is a `Later` row with the decider" (brief)
- #1425 suggestion 4 and acceptance 4, the `--base` refusal text: Later — user, Coordinator ruling, 20 Dec 2026: "The other points of the issue (the release line, the list of unreviewed commits in `ship ready`, the `--base` refusal text) are out of scope: each is a `Later` row with the decider" (brief)
- #1425 acceptance 5: In scope — No hook entry makes more calls than before
- Review round 1 ruling 1, the walk starts at most one process for the review folder: In scope — Regression: In a linked worktree, one `last_completed_review` call finds the review folder with at most one Git start, and with none when it reads no entry
- Review round 1 ruling 2, the reset test holds a real finding: In scope — A reset onto a commit whose record is a plain findings record gets a round
- Review round 2 fault 1, the tree decides "nothing to review" for every `--base` value, in both routes: In scope — With the reviewed commit of an added and reverted change as `--base`, or a `--base` that does not resolve, each route prints the one line, exits 0, opens no request and writes no record
- Review round 2 fault 2, the walk never starts more Git processes than develop, for each reflog shape: In scope — In a linked worktree, one `last_completed_review` call starts no more Git processes for the review folder than develop, for each reflog shape

## Repository context

Owners: `.hooks/challenge_carry.py` (`last_completed_review`, read by `carried` and `carry_source`) finds the last review of a branch by walking `challenge.branch_reflog`, which ends at the entry that made or reset the branch (`RESETS`: "branch: Created from", "branch: Reset to"). `.hooks/challenge_host.py` (`host_review`, the one entry from `deliver.py`) leads to the local route (its `local or not session_marks()` branch, which ends in `challenge.challenge`) and to the asking route (`ask`).
Fields: a record "written by a carry" has `carried_from`, which only `challenge_carry.carry_to` sets; a record "names this exact commit" when its `revision` field equals the commit whose file it is.
Request kind: `request_for` writes `based` into the request file. A request made with no `--base` exists only because `shown` found nothing then, so `ask` runs `shown` first for it and removes it when a review is shown. A request made with `--base`, or one with no `based` field, keeps today's path and answers before an older review of the head, as `tests/test_challenge_host.py::test_an_open_request_is_reported_and_not_an_older_review_of_the_revision` and `tests/test_challenge_host.py::test_a_refused_review_is_reported_and_not_an_older_review_of_the_revision` require. No stored field told the two kinds apart before: a plain request in a delta round stores the same `start` as a `--base` request.
Places of the "nothing to review" answer, for every `--base` value, as the tree alone decides it: in `ask`, right after the `reviews_here` refusal and before `own_request`, `shown` (which can carry and write through `carried`) and `covered_point` (which can write through `clean_start`); in the local route, right after the `reviews_here` refusal and before the request cleanup, `shown` and `challenge`. Nothing before either place writes a record: `at_branch_point` calls `covered_point` only with a `--base`, which writes nothing. Order with #1599 (b): the "nothing to review" answer comes first, then `shown`; a head with nothing to review and an old record prints the one line.
Status: the answer needs a checkout with no changed tracked file and no untracked file (the asking route's `STATUS`); in any other case each route runs exactly as today, its own refusal included.
Exit code: 0, as nothing is owed. `ship` and the pre-push check read only review records, and the answer writes none, so neither reads it as a review.
Same cause: an earlier try of #1425 checked after `shown`, so a reverted branch got a carried record; this plan checks before it. Other places: `earlier_reviews` walks the same move log for the round's history; no source names it, and it stays.
Single source: The tree, join and status test lives in one function in `challenge_host.py`, used by both routes. Its tests go in a new file, `tests/test_challenge_nothing_to_review.py`: `tests/test_challenge_host.py` has 850 lines, and these tests would take it past 1,000.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 (batch 11): "You fix two open issues of the public repo `sgaabdu4/hard-eng` on one branch: #1599 and a part of #1425."

## Acceptance + steps

- [ ] Regression: A plan-only commit after an equal-tree carry onto a branch that was moved by a reset carries with the reason `plan-only` → `tests/test_equal_tree_carry.py::test_a_plan_only_commit_after_an_equal_tree_carry_onto_a_reset_branch_carries` fails on develop (a reviewer request) and passes after the change to `last_completed_review` in `.hooks/challenge_carry.py`.
- [ ] Regression: A session with an open request at a head sees a carry that became possible later at that head, and its request file is gone → `tests/test_equal_tree_carry.py::test_a_session_with_an_open_request_sees_a_later_carry_and_its_request_is_gone` fails on develop ("open, no review yet") and passes after the change to `ask` in `.hooks/challenge_host.py`.
- [ ] No other branch of `ask` changes → N/A — a diff and suite check: the change to `ask` touches only the `shown` condition, the removal of the session's own request and the new answer before it, `request_for` stores only the `based` field more, and every test of `tests/test_challenge_host.py` from develop passes unchanged.
- [ ] A branch made from the base with no review gets a round → `tests/test_equal_tree_carry.py::test_a_branch_made_from_the_base_with_no_review_gets_a_round`.
- [ ] A reset onto a commit whose record is a plain findings record gets a round → `tests/test_equal_tree_carry.py::test_a_reset_onto_a_plain_findings_record_gets_a_round` (the saved record holds one `must fix` finding that the plan does not answer).
- [ ] Regression: In a linked worktree, one `last_completed_review` call finds the review folder with at most one Git start, and with none when it reads no entry → `tests/test_equal_tree_carry.py::test_one_review_walk_in_a_linked_worktree_finds_the_review_folder_at_most_once` fails on develop (one start for each entry it reads) and passes after the change to `.hooks/challenge_carry.py`.
- [ ] In a linked worktree, one `last_completed_review` call starts no more Git processes for the review folder than develop, for each reflog shape → `tests/test_equal_tree_carry.py::test_one_review_walk_in_a_linked_worktree_finds_the_review_folder_at_most_once` (one case for each shape in the Risks table).
- [ ] With the reviewed commit of an added and reverted change as `--base`, or a `--base` that does not resolve, each route prints the one line, exits 0, opens no request and writes no record → `tests/test_challenge_nothing_to_review.py::test_an_added_and_reverted_change_gets_the_one_line_answer_for_any_base`.
- [ ] A session with an open request and no review still sees "open, no review yet" → `tests/test_equal_tree_carry.py::test_a_session_with_an_open_request_and_no_review_still_sees_it_open`.
- [ ] A clean review, then a plan-only commit carried as `plan-only`, then a rebase onto a base that changed a hook, then `challenge` carries with the reason `same-change-rebase`, after an open round and after a closing round → `tests/test_equal_tree_carry.py::test_a_plan_carry_then_a_rebase_onto_a_hook_change_carries_as_a_same_change_rebase` (the `open-round` and `closing-round` cases).
- [ ] With two plan commits after the review, the same order carries with the reason `same-change-rebase` → `tests/test_equal_tree_carry.py::test_a_plan_carry_then_a_rebase_onto_a_hook_change_carries_as_a_same_change_rebase` (the `two-plan-commits` case).
- [ ] A plan commit made after the rebase but before `challenge` runs gets a round today; the test pins that answer → `tests/test_equal_tree_carry.py::test_a_same_change_rebase_with_a_new_line_after_it_still_gets_a_round` (the `plan` case, on develop).
- [ ] Regression: In the asking route, a branch whose only change was added and then reverted gets the one-line answer, and no task and no carried record → `tests/test_challenge_nothing_to_review.py::test_an_added_and_reverted_change_gets_the_one_line_answer_in_the_asking_route` fails on develop (a carried record) and passes after the change to `.hooks/challenge_host.py`.
- [ ] Regression: In the local route, a branch whose only change was added and then reverted gets the one-line answer, and no review and no carried record → `tests/test_challenge_nothing_to_review.py::test_an_added_and_reverted_change_gets_the_one_line_answer_in_the_local_route` fails on develop (a carried record) and passes after the change to `.hooks/challenge_host.py`.
- [ ] `challenge` on a head equal to its branch point, with a clean tree, prints one "nothing to review" line, starts no task and writes no record → `tests/test_challenge_nothing_to_review.py::test_a_branch_with_no_change_past_its_branch_point_gets_no_review_and_no_record` (each route).
- [ ] The answer is one printed line with exit code 0, no record and no request file is written, and a test asserts the whole line → `tests/test_challenge_nothing_to_review.py::test_a_branch_with_no_change_past_its_branch_point_gets_no_review_and_no_record` (the whole printed output, exit 0, no request file, no record).
- [ ] In each route, a head with nothing to review and an old record at that head prints the "nothing to review" line and writes nothing → `tests/test_challenge_nothing_to_review.py::test_nothing_to_review_comes_before_an_old_record_of_the_head`.
- [ ] A join that holds the base tree after a hand-resolved conflict still gets a review, in each route → `tests/test_challenge_nothing_to_review.py::test_a_join_that_holds_the_base_tree_after_a_hand_resolution_takes_the_review_route`.
- [ ] A host session with an untracked source file, or with a changed tracked file, is refused as today → `tests/test_challenge_nothing_to_review.py::test_a_host_session_with_a_new_or_changed_file_at_the_branch_point_is_refused_as_today`.
- [ ] In the local route, an untracked source file leaves the route as today, and a changed tracked file is refused as today → `tests/test_challenge_nothing_to_review.py::test_the_local_route_with_a_new_or_changed_file_at_the_branch_point_runs_as_today`.
- [ ] A stored "clean" record for an empty diff does not satisfy `ship` for a head that has a non-empty diff against the PR base → `tests/test_pre_push_challenge_and_speed.py::test_pre_push_refuses_big_complete_change_before_spared_and_snapshot` (the `wrong-covers` case, on develop). `ship` and the pre-push check share `checked_review`, which needs the record's `covers` to equal the branch point against the PR base; a record stored for an empty diff covers its own head, and a head with a non-empty diff against the PR base has another branch point. The `wrong-covers` case stores a clean record with another `covers` and is refused.
- [ ] No hook entry makes more calls than before → N/A — a timing, not a test: the coordinator times the hooks. No hook entry gains a process call: `last_completed_review` (reached by the pre-push check and `ship` through `carried`) finds the review folder once for each call, where develop found it once for each entry it read, so a linked worktree starts fewer Git processes; the `challenge_host.py` changes run only in the `challenge` command.

## Baseline + execution

Result: Passed
Evidence: On develop `c7c6b04f0`: `tests/test_challenge_host.py`, `tests/test_equal_tree_carry.py`, `tests/test_challenge_carry.py` and `tests/test_pre_push_challenge_and_speed.py`: 262 passed. Read before the plan: `ask` skips `shown` for a session with its own request (`not mine and shown(...)`), and `last_completed_review` stops at a made-or-reset entry before it reads its record.
Execution: One builder (this session), on branch `fix/review-answers-1425-1599`, made from develop `c7c6b04f0`; the coordinator rebased it onto develop `9f97d5d6d`. Order: this plan; the #1599 test commit (red); a plan commit; the #1425 test commit (red); a plan commit; the review round 1 plan commit; the walk test (red); the #1599 fix; the #1425 fix; a duplicates repair; the Retro; the walk fix; the reset test repair; review round 2, added on top: a plan commit; the tests; the `--base` fix; the walk fix. Every test commit comes before every fix commit: the fixes share `.hooks/challenge_host.py` and `.hooks/challenge_carry.py`, and the order check reads the first change of a row's file. Static after each fix, then quick, order and red proof. One second reader on this plan.

## Risks + recovery

- A reset onto a commit that holds a clean record of its own, as when a branch is made at a reviewed head, now finds that record. The carry rules that follow are unchanged, so a different change still gets a round. Recovery: revert the #1599 fix commit.
- A session whose open request is removed because a review now exists loses nothing: the review answers it.
- A session's own request made with `--base`, at a head where a carry becomes possible later, still prints "open", as today. Brief rule (b) says "every session"; this plan narrows it to every session whose request has no `--base`, as the two tests named under Request kind keep a based request before an older review.
- On the default branch itself, a clean checkout now gets the one line and no review, as its head is its own branch point. `tests/test_challenge_look_order.py::test_a_commit_that_changes_no_screen_keeps_the_clean_look_of_the_head_before` ran `challenge` there, so the #1425 fix moves its commits to a branch; it still proves that the review starts.
- A reset onto a commit whose record is a plain findings record now finds that record, as it names its own commit. The round then comes from the carry rules, which do not carry open findings, and not from the stop at the reset entry.
- The walk reads no record at a made-or-reset entry that is the newest entry of the move log, and stops there before it finds the review folder. Git starts for the review folder in one call, in a linked worktree (develop, then this branch): the newest entry made or reset the branch and is the asked revision, 0 and 0; the newest entry made or reset the branch and is not the asked revision, 0 and 0; n entries before the made-or-reset entry, n and 1; a detached head, 0 and 0. A made-or-reset entry that is the newest and is not the asked revision belongs to another line of history, and develop answers empty there too. The #1599 case still reads the record, as a plan commit after the reset makes the made entry not the newest.
- A checkout with an untracked file at a head equal to its branch point keeps today's route, as rule (c) asks; in the local route that is a review of an empty change.

## ux_reference

N/A — no screen changes; `challenge` is a command-line step.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the tests drive `challenge` in fixture repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added; empty and carried cases start no reviewer.
Retro: Escaped-bug step at its smallest scope: both faults were on develop, and the prevention is the five Regression tests above, which fail on the tree before their fix. No rule or check is added here. Seen on the way: a Regression row that names no fix file by path gets no replay and no order verdict, and no check says so; the coordinator has the report.

Delivery target: Merge
Delivery: Pending — required remote proof.
