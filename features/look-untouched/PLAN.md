# Old findings fail nothing on an unchanged picture, and an equal tree keeps its records

Status: Draft
Hotfix: "fix all issues" — the task owner, brief for #1103 and #1101 (9 Dec)
Follow-up: None — both causes are fixed at their owners; the capture-record tree id is a Proposal row below.

## Outcome + scope

A change that draws the same pixels as its base (for example a class swap) was failed on the measure findings that its base already had, and a join of commits into fewer commits made every `challenge`, `look` and capture record stale on an equal tree (#1103, #1101). Now a picture whose bytes equal a clean capture at the branch point or before it fails nothing on measure findings, in `look`, in the record rule lines, and in the `N/A — unchanged:` pair; and a head whose tree equals the tree of a commit that holds a clean record carries that record. Non-goals: a changed picture, or one with no clean base capture, keeps today's rule; the `delivered` stage text; a tree id in capture records.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: hard-eng issue #1103, read in full; hard-eng issue #1101, read in full; the task owner's builder brief `look-untouched-BRIEF.md`, read in full; the task owner's message 1, read in full
Reviewer: Pending
Deliverables: None

- #1103 a byte-equal picture with old measure findings reaches the reviewer and can get a clean read: In scope — A picture with old measure findings and the bytes of a clean base capture reaches the reviewer and gets a clean read
- #1103 a picture that differs by one byte still fails: In scope — A changed picture or one with no clean base capture keeps today's rule
- #1103 a base capture from a dirty checkout does not count: In scope — A changed picture or one with no clean base capture keeps today's rule
- #1103 a picture with no base capture still fails: In scope — A changed picture or one with no clean base capture keeps today's rule
- #1103 print one line for each such picture: In scope — A picture with old measure findings and the bytes of a clean base capture reaches the reviewer and gets a clean read
- Brief item 3, the route works end to end: In scope — The route of a class swap on old pages works from `look` to `ship ready`
- #1101 an equal-tree squash carries the challenge review: In scope — An equal tree carries the clean challenge review, the look records and the captures
- #1101 an equal-tree squash carries the look records: In scope — An equal tree carries the clean challenge review, the look records and the captures
- #1101 an equal-tree squash carries the captures: In scope — An equal tree carries the clean challenge review, the look records and the captures
- #1101 a squash that changes one byte does not carry: In scope — An equal tree carries the clean challenge review, the look records and the captures
- #1101 a record whose commit git lost carries only with its stored tree: In scope — A review or look record whose commit git lost carries only with its stored tree
- #1101 store the tree id with each new record: Proposal — stored in challenge and look records; not stored in capture records, since `ui_measure.checkout_state` is in `capture_fresh.TAKING_FILES` and an edit there makes every older capture stale at an update, while git already carries a capture across an equal tree when it knows the commit; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief item 4, rule text is updated with least tokens: In scope — The ship checks text states both rules
- Reviewer-reported items of a measured kind on an old picture keep counting: Proposal — `Ends.reason` is not changed; `tests/test_look_ends.py::test_a_measured_item_counts_on_a_picture_in_a_closing_read_or_not_touched` holds it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief limits, at most 40 commits and no skip, suppression or lowered limit: In scope — Limits: the branch has at most 40 commits and no skip marker
- Brief, the Complete check: In scope — Logic: the Complete check passes

## Repository context

Owners: `.hooks/look_skipped.py` (`old_findings`, `measured_fails`), `.hooks/look_records.py` (`measure_verdict`, `code_fails`, `owner_lines`), `.hooks/ui_proof.py` (`_unchanged_width_problem`), `.hooks/challenge_tree.py` (new; equal-tree review lookup), `.hooks/challenge_carry.py` (`carried`), `.hooks/look_branch.py` (`equal_tree`, `branch_commits`). The same test, `look_ends.untouched`, decides "old" in `look` and in the ship pair.
Same cause: the other places that read a measure finding or a commit's place on the branch are `ui_proof.measured_digest_problem` (the changed-screen route, left as it is: a changed screen is new work), the `delivered` text `MERGE_ROUTE` (not changed, not checked) and the readers of `look_branch.branch_commits` (all gain the equal tree through that one function).
Single source: `look_ends.untouched` and `look_ends.clean_commits` decide "old" for `look` and for the ship pair; `look_branch.equal_tree` and `challenge_tree.equal_tree_review` decide "equal tree".
`capture_fresh.TAKING_FILES`: no listed file changed (`git diff --name-only e11f5d977..HEAD` holds none of the 15 names).

## Decisions + authorization

Blockers: The second reader has not run; the task owner starts it (`Reviewer: Pending`).
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Acceptance + steps

- [x] A picture with old measure findings and the bytes of a clean base capture reaches the reviewer and gets a clean read → `tests/test_look_fail_fast.py::test_a_picture_with_old_findings_and_the_bytes_of_a_base_capture_gets_a_read`
- [x] A changed picture or one with no clean base capture keeps today's rule → `tests/test_look_fail_fast.py::test_a_picture_that_differs_by_one_byte_from_the_base_capture_still_fails`, `tests/test_look_fail_fast.py::test_a_base_capture_from_a_dirty_checkout_does_not_count`, `tests/test_look_fail_fast.py::test_a_picture_with_no_base_capture_still_fails_on_its_findings`, `tests/test_look_fail_fast.py::test_a_head_with_no_branch_point_keeps_the_rule_for_old_findings`
- [x] The route of a class swap on old pages works from `look` to `ship ready` → `tests/test_look_fail_fast.py::test_a_findings_record_of_an_earlier_head_does_not_block_the_read_of_old_findings`, `tests/test_look_untouched.py::test_an_unchanged_pair_with_the_old_findings_of_its_base_is_accepted` and `tests/test_look_untouched.py::test_ship_ready_accepts_the_unchanged_line_when_the_pair_has_old_findings`
- [x] An equal tree carries the clean challenge review, the look records and the captures → `tests/test_equal_tree_carry.py::test_a_clean_review_carries_to_a_squash_with_an_equal_tree`, `tests/test_equal_tree_carry.py::test_a_clean_look_carries_to_a_squash_with_an_equal_tree`, `tests/test_equal_tree_carry.py::test_a_capture_carries_to_a_squash_with_an_equal_tree`; a changed byte does not: `tests/test_equal_tree_carry.py::test_a_squash_that_changes_one_byte_does_not_carry_a_review`, `tests/test_equal_tree_carry.py::test_a_squash_that_changes_one_byte_reads_the_pictures_again`, `tests/test_equal_tree_carry.py::test_a_capture_does_not_carry_to_a_squash_that_changes_one_byte`
- [x] A review or look record whose commit git lost carries only with its stored tree → `tests/test_equal_tree_carry.py::test_a_review_of_a_commit_that_git_lost_carries_only_with_its_stored_tree` and `tests/test_equal_tree_carry.py::test_a_look_record_of_a_commit_that_git_lost_carries_only_with_its_stored_tree`
- [x] The ship checks text states both rules → N/A — rule text in `.agents/skills/he-ship/references/checks.md`; the Reader check is recorded under Verification
- [x] Limits: the branch has at most 40 commits and no skip marker → N/A — a count: COMMITS commits on the branch, no `--no-verify`, no hooksPath change, no suppression
- [x] Logic: the Complete check passes → N/A — a run of `check --plan-stage Complete --base origin/develop`, recorded under Verification
- [x] Logic: hooks are no slower → N/A — counted, not a test; the counts are under Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `e11f5d977`. Each failing test came first in its own commit.
Execution: one builder; failing tests, then the fix, for #1103 (look), the ship pair, the challenge carry and the look carry.

## Risks + recovery

A capture whose commit git lost still counts as stale (Proposal row). An equal tree on another branch carries its records too; the code is the same. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool commands with no user journey; the tests drive the real `look`, `challenge` and `ship` code on git repositories.
Real service: N/A — no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
