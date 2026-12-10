# Old findings fail nothing on an unchanged picture, and an equal tree keeps its records

Status: Draft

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
- Task owner's message 1, do not push, open a PR or merge: In scope — Limits: the branch has at most 40 commits and no skip marker
- Brief, hooks no slower, counted against develop: In scope — Logic: hooks are no slower
- Brief, a new `.hooks` module joins `known_first_party`: In scope — Logic: the new hooks module joins `known_first_party`
- Brief item 3, `challenge` opens after the clean look: Proposal — no code stops `challenge` on look findings (it prints the `look_first` notice and goes on), so no test names that gate; the look and ship halves of the route are tested; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Drift between an old picture and a changed one: Proposal — old pictures leave the drift check, so drift among the changed pictures and the pictures with no findings still fails, and drift between an old and a changed picture is not checked; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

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
- [x] Limits: the branch has at most 40 commits and no skip marker → N/A — a count: 25 commits on the branch, no `--no-verify`, no hooksPath change, no suppression
- [x] Logic: the Complete check passes → N/A — a run of `check --plan-stage Complete --base origin/develop`, recorded under Verification
- [x] Logic: hooks are no slower → N/A — counted, not a test; the counts are under Verification
- [x] The newest completed review of the tree decides → `tests/test_equal_tree_carry.py::test_a_newer_findings_review_of_the_same_tree_stops_the_carry`: a clean review, then a findings review of an amended commit with the same tree, then a squash; no carry (the first version of the lookup skipped the findings review and carried the older clean one).
- [x] A measured item that code confirms still counts on a picture with old findings → `tests/test_look_fail_fast.py::test_a_measured_item_of_the_reviewer_still_counts_on_a_picture_with_old_findings`: the outcome is findings, so real pages with a true measured fault still fail.
- [x] Old pictures leave the drift check to the changed pictures → `tests/test_look_untouched.py::test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew`: with one old picture, two other pictures that drift still fail.
- [x] The git common directory of a plain checkout starts no process → `tests/test_equal_tree_carry.py::test_the_common_directory_of_a_plain_checkout_starts_no_git_process`, and a linked worktree still asks git: `tests/test_reviewer_delay.py::test_a_folder_that_moves_to_another_repository_stores_its_records_there`.
- [x] Two tests that expected the old rule now expect the new one → `tests/test_local_ui_proof.py::test_local_complete_check_validates_unchanged_pair_when_dirty_and_skips_in_ci` (a pair with a finding on one side is accepted) and `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_did_not_move` (a date-only amend keeps the tree, so it now carries; the test now changes a byte).
- [x] Logic: the new hooks module joins `known_first_party` → N/A — `challenge_tree` is in `pyproject.toml`; `tests/test_updates.py` and the Complete check passed.

## Baseline + execution

Result: Passed
Evidence: Base develop `e11f5d977`. Each failing test came first in its own commit.
Execution: one builder; failing tests, then the fix, for #1103 (look), the ship pair, the challenge carry and the look carry.

## Risks + recovery

A capture whose commit git lost still counts as stale (Proposal row). An equal tree on another branch carries its records too; the code is the same. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Final code `6467da204`, hooks tree `b40cf92a2`, develop `e11f5d977`; no hook file changed after this tree (the last commit changed only a test). Tests: the 74 test files that name a changed hook file, with `tests/test_look_untouched.py`, `tests/test_equal_tree_carry.py`, `tests/test_reviewer_delay.py`, `tests/test_updates.py`, `tests/test_gate_speed.py` and `tests/test_skill_links.py`, 1,820 passed at the last hook change; the full suite once at an earlier head, 12,420 tests, 12,419 passed and 1 failed (`tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule`, an f-string with braces in a new `subprocess.run` call, fixed since and passed in the 1,820). Static: `all_static.py` on the checkout at this head, 0 failed; `ruff format` and `ruff check` passed; Semgrep `performance.yaml` and `python.yaml` on the 9 changed hook files, exit 0 (command and file list in the scratch log, at the last hook change, hooks tree `b40cf92a2`); `hot-paths` on the same files, 0 findings. `check --plan-stage Complete --base origin/develop` on a Complete copy of this plan: exit 0 at the check before the drift and newest-review commits, and run again on the final plan (see the report); it leaves performance, tests and security to CI, which the runs above cover except the CI scan. `checks.md` is 35,999 bytes against the 36,000 limit and `look_records.py` is 990 lines against 1,000. Reader check: a cold reader of the rule text found vague words and the text was reworded; the Claude case `readme-look-carry --judge` passed on the text before its last rewording, and the Codex case waits for 10 Dec 08:44. Counts of work (process starts by a patched `subprocess.Popen` in test fixtures, develop to head): `look` on the next head 11 to 6; `look` first run with other branches' records 40 to 31; `look` with 20 other records that have no `tree` 13 to 9; `look` in a linked worktree 11 to 11; `challenge` ask with no review 31 to 20; `challenge` ask that carries across a base move 28 to 21; `challenge` ask with 20 earlier reviews 35 to 25, with file opens 58 to 59 (one more). The drops come from the plain-checkout fast path of `challenge.common_dir`; the added equal-tree work is one `git cat-file --batch-check` for records without a `tree`. Not counted through the real pre-push hook entry; not timed; the route is joined from separate fixtures (look, ship pair, challenge carry), not one run.
E2E: N/A — agent tool commands with no user journey; the tests drive the real `look`, `challenge` and `ship` code on git repositories.
Real service: N/A — no outside service.
AI calls: N/A — the change adds no AI call.
Retro: No bug escaped to the base branch. Faults in this branch's own work, each now guarded: a `common_dir` cache broke a moved folder (`tests/test_reviewer_delay.py::test_a_folder_that_moves_to_another_repository_stores_its_records_there`), so the speed offset reads the folder instead; a date-only amend keeps the tree and now carries (`tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_did_not_move` now changes a byte); old findings masked the drift check for every picture (`tests/test_look_untouched.py::test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew`); the carry skipped a newer findings review of the same tree (`tests/test_equal_tree_carry.py::test_a_newer_findings_review_of_the_same_tree_stops_the_carry`).

Delivery target: Merge
Delivery: Pending — required remote proof.
