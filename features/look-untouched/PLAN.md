# Old findings fail nothing on an unchanged picture, and an equal tree keeps its records

Status: Draft

## Outcome + scope

A change that draws the same pixels as its base (for example a class swap) was failed on the measure findings that its base already had, and a join of commits into fewer commits made every `challenge`, `look` and capture record stale on an equal tree (#1103, #1101). Now a picture whose bytes equal a clean capture at the branch point or before it fails nothing on measure findings, in `look`, in the record rule lines, and in the `N/A — unchanged:` pair; and a head whose tree equals the tree of a commit that holds a clean record carries that record. Non-goals: a changed picture, or one with no clean base capture, keeps today's rule; the `delivered` stage text; a tree id in capture records.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: hard-eng issue #1103, read in full; hard-eng issue #1101, read in full; the task owner's builder brief `look-untouched-BRIEF.md`, read in full; the task owner's message 1, read in full; the task owner's delegation message (quoted below, local paths left out), read in full; the task owner's message 2, read in full; the task owner's message 3, read in full
Reviewer: Pending
Deliverables: None
Owner message 1, word for word (the task owner's reply to the hand-back):
> 1. Your hand-back is accepted.
> 2. Your decisions:
>    - No tree id in capture records: accepted. `ship` runs in the developer's checkout, where git still has the old commits. Write it as a Proposal row with that reason.
>    - Drift between an old picture and a changed one: the Proposal row is accepted.
> 3. Your note that challenge does not wait for look is right for develop. `look_notice` (`challenge_host.py:170`) only prints a notice, since #995. The project that reported the block runs an older release. No change is needed.
> 4. Clean the history before any review:
>    - Fold `c446cc4d3` (the cache) into the commit that replaced it.
>    - Reword `dc3e19f85` to say what it does.
>    - Use no interactive rebase. Rebuild with cherry-pick from the branch point. Check with `git range-diff` that every other patch is unchanged, and that the final tree equals your head plus the reword.
> 5. Rule text: run the Reader check on the final `checks.md` wording, then the `readme-look-carry` judge case. Codex is out until about 08:44 UTC, so use Neon (agy), then Claude. Record which model ran, with the commit, in each log.
> 6. Pre-push: count its work through the real hook entry on a fixture, develop against your head: opens, process starts and git calls. Time it only if a count rises.
> 7. Plan: fill every row you can. Then tell me, and I will start the second reader. Its sources are your brief, #1103, #1101 and this message.
> 8. Hold the review round. The legacy debt branch merges into develop soon. When I tell you, rebase onto develop once, check `git range-diff`, then run `challenge --local` on your final head, the full suite once, and the Complete check.
> 9. Watch the size limits. `checks.md` has 1 byte of room and `look_records.py` 10 lines. If a rebase needs room, cut bytes or lines first.
Owner message 2, word for word (the task owner's second message):
> 1. Prove each static gate only through `check`: `python3 .hooks/hard-eng.py check --base origin/develop --quick --plan-stage <your plan's Status>` and `... --static ...`. The raw gate commands miss the check's strict types settings. The legacy debt branch passed them, then `check` found 8 pyrefly errors in its new code. If any Verification line rests on a raw run, run `check` on your head now and fix each finding in its own commit.
> 2. Never write a test string that holds a lint-ignore marker in one piece. The switch-off rule flags it even inside a string. Split it, as `test_strict_refusals` does.
Delegation message, word for word (the task owner's brief hand-off; the three local paths are left out):
> Act as the implementation sub-agent for this task.
>
> You are the builder for Hard Eng issues #1103 and #1101. Read <the brief file> in full and follow it exactly. Work only in <the builder's worktree> (branch fix/look-untouched). Never end your turn while a long run is going: start it in the background and wait for the host's end notice; with no notice, poll it in a foreground loop of under 9 minutes. Keep <the handover note> current after each step. Do not push, open a PR or merge; the owner does that. Report to the owner in your final message.
Owner message 3, word for word (a second part of it names the file of the reader's full report, to read before repairing):
> The second reader checked your plan at e3ded33dd and found 15 items. The report is in the reader thread's final message; I copy the rulings here. Item numbers are the reader's.
>
> 1. Item 1: add the delegation message to `Sources:` and cite it for "do not push, open a PR or merge". Prove it with `git ls-remote origin fix/look-untouched` showing nothing, logged with the commit.
> 2. Item 2: give owner message 1, item 7 its own acceptance line.
> 3. Item 3: run one more cold Reader read on the `checks.md` diff at your final text commit (Claude; Codex returns after 08:44 UTC, Neon is out). Correct the `agent-readme4.log` claim. Record the model and commit.
> 4. Item 4: name the three tests that did not come first in their own commit on line 96. For each, make red proof now: run it against the code before its fix (your red worktree or a detached checkout), and log the failure with the commit.
> 5. Item 5: run `hard-eng.py hot-paths` on the 9 changed hook files at your current hooks tree, log it with commit and tree, and add a row.
> 6. Item 6: look prints the same "carried across an equal tree from <sha>" line when it carries a verdict, with a test. Capture records: a Proposal row, because ship reads them and prints its own result. Use the common-rules Proposal form.
> 7. Item 7: add the row the reader describes. Name the date-only amend as the one intended change.
> 8. Item 8: add one test that runs `look`, then `challenge`, then `ship --stage ready` on one class-swap fixture, with the fake reviewer. Row 36 then cites it.
> 9. Item 9: a Later row under owner message 1, item 8; the full suite after the rebase covers it.
> 10. Item 10: count and time through `hard-eng.py pre-push`, never a direct function call. Do it once, after the rebase, on the final tree against develop, with forced runs and the cache removed. Until then, the row is Later with this message as the place.
> 11. Item 11: first try to remove the added file open. If the clean pre-push path imports the new module without needing it, import it only where a carry is checked. If the clean path needs it, write a Proposal row with the counts and a forced timing. Time the 20-review `challenge` case either way.
> 12. Item 12: lines 83 and 110 name `746ad4e67`, and say the final Complete check after the rebase is pending.
> 13. Item 13: rerun Semgrep at your current hooks tree with the command, configs, file list, exit code and commit in the log. Add the commit and hooks tree to each other log the plan cites.
> 14. Item 14: use the common-rules forms word for word. Later rows: `Later — coordinator — Authority: "<ADR 0003 words>" (docs/adr/0003-the-codebase-is-the-agents-own.md)`. Proposal answers: `yes — user, "<the same words>" (...)`. Keep "owner message N, item N" as the place that settled it.
> 15. Item 15: assert one line for each of the three pictures.
>
> Each code change keeps its red-then-fix order. Then hand back with the head, and I start one reader delta limited to these 15 items and owner messages 2 and 3. The rebase still waits for my word.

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
- #1101 store the tree id with each new record: Proposal — stored in challenge and look records; not stored in capture records, because `ship` runs in the developer's checkout, where git still has the old commits, and git already carries a capture across an equal tree when it knows the commit; also `ui_measure.checkout_state` is in `capture_fresh.TAKING_FILES`, so an edit there makes every older capture stale at an update; settled by owner message 1, item 2; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief item 4, rule text is updated with least tokens: In scope — The ship checks text states both rules
- Reviewer-reported items of a measured kind on an old picture keep counting: Proposal — `Ends.reason` is not changed; `tests/test_look_ends.py::test_a_measured_item_counts_on_a_picture_in_a_closing_read_or_not_touched` holds it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief limits, at most 40 commits and no skip, suppression or lowered limit: In scope — Limits: the branch has at most 40 commits and no skip marker
- Brief, the Complete check: In scope — Logic: the Complete check passes
- Delegation message, do not push, open a PR or merge (owner message 3, item 1): In scope — The branch is not pushed
- Brief, hooks no slower, counted against develop: In scope — Logic: hooks are no slower
- Brief, a new `.hooks` module joins `known_first_party`: In scope — Logic: the new hooks module joins `known_first_party`
- Brief item 3, `challenge` opens after the clean look: Proposal — no code stops `challenge` on look findings (it prints the `look_first` notice and goes on), so no test names that gate; the look and ship halves of the route are tested; settled by owner message 1, item 3 (`look_notice` at `challenge_host.py:170` only prints a notice since #995; the project that reported the block runs an older release; no change is needed); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Drift between an old picture and a changed one: Proposal — old pictures leave the drift check, so drift among the changed pictures and the pictures with no findings still fails, and drift between an old and a changed picture is not checked; settled by owner message 1, item 2; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Owner message 1, item 4, clean the history by cherry-pick from the branch point: In scope — History is rebuilt with cherry-pick: the cache commit folded into the commit that replaced it, `dc3e19f85` reworded, every other patch unchanged
- Owner message 1, item 5, Reader check then the `readme-look-carry` judge case on the final wording: In scope — The ship checks text states both rules
- Owner message 1, item 6, count and time the pre-push work through `hard-eng.py pre-push` on the final tree after the rebase (owner message 3, item 10): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Owner message 1, item 7, fill every plan row, then tell the owner (owner message 3, item 2): In scope — Owner message 1, item 7 is met: every row that can be filled is filled and the owner is told
- Owner message 1, item 8, the review round, the rebase onto develop, `challenge --local`, the full suite once and the Complete check: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Owner message 1, item 9, size limits: In scope — Size limits hold: `checks.md` and `look_records.py` stay inside their limits
- Owner message 2, item 1, prove each static gate only through `check`: In scope — Static gates are proved through `check` on the head
- Owner message 2, item 2, no test string holds a lint-ignore marker in one piece: In scope — No added test string holds a lint-ignore marker
- Owner message 3, item 3, one more cold read of `checks.md` at the final text commit: In scope — The ship checks text states both rules
- Owner message 3, item 4, red proof for the three tests that did not come first in their own commit: In scope — Red proof is logged for the three tests that did not come first in their own commit
- Owner message 3, item 5, `hard-eng.py hot-paths` on the changed hook files: In scope — Hot paths are clean on the changed hook files at the final head
- Owner message 3, item 6, `look` names the equal tree that it carries a verdict from: In scope — `look` prints the equal-tree line when it carries a verdict
- #1101 the capture record carried across an equal tree prints no label: Proposal — `ship` reads capture records and prints its own result, so a capture carried across an equal tree gets no label of its own; settled by owner message 3, item 6; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Owner message 3, item 7 and #1101 keep every other carry rule as it is: In scope — Every other carry rule stays, and the one intended change is the date-only amend
- Owner message 3, item 8, the route runs through `look`, `challenge` and `ship --stage ready` in one test: In scope — The route of a class swap on old pages works from `look` to `ship ready`
- Owner message 3, item 9, the broad test set and the full suite after the rebase: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Owner message 3, item 11, the tree lookup adds no pipe and no file open to the clean pre-push path: In scope — The tree lookup sends nothing on standard input
- Owner message 3, item 13, the Semgrep log and the check logs name their commit and hooks tree: In scope — The logs that the plan cites name their commit and hooks tree
- Owner message 3, item 15, one line for each of the three old pictures: In scope — The reviewer reads three pictures with old findings, and `look` prints one line for each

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
- [x] Limits: the branch has at most 40 commits and no skip marker → N/A — a count: 37 commits on the branch at this plan, no `--no-verify`, no hooksPath change, no suppression
- [x] History is rebuilt with cherry-pick: the cache commit folded into the commit that replaced it, `dc3e19f85` reworded, every other patch unchanged → N/A — `git range-diff` of the old head against the rebuilt head: every other patch `=`, and the two trees equal (`fb97c14cd`); the output is the log `range-diff-history.txt` in the scratch folder
- [x] Size limits hold: `checks.md` and `look_records.py` stay inside their limits → N/A — a count: `checks.md` is 36,000 bytes against the limit of 36,000 (no room left), `look_records.py` is 990 lines against 1,000; `tests/test_skill_links.py` passed
- [x] Logic: the Complete check passes → N/A — a run of `check --plan-stage Complete --base origin/develop`, recorded under Verification
- [x] Logic: hooks are no slower → N/A — counted, not a test; the counts are under Verification
- [x] The equal-tree lookup asks git once for the head tree and the commits → `tests/test_equal_tree_carry.py::test_the_equal_tree_lookup_asks_git_once_for_the_head_and_the_commits`: one `git cat-file --batch-check` and no other process
- [ ] The tree lookup sends nothing on standard input → `tests/test_equal_tree_carry.py::test_the_equal_tree_lookup_asks_git_once_for_the_head_and_the_commits`: the one process takes its commits as arguments, so no pipe opens for input
- [ ] `look` prints the equal-tree line when it carries a verdict → `tests/test_equal_tree_carry.py::test_look_names_the_equal_tree_that_it_carries_a_verdict_from`
- [ ] The reviewer reads three pictures with old findings, and `look` prints one line for each → `tests/test_look_fail_fast.py::test_a_picture_with_old_findings_and_the_bytes_of_a_base_capture_gets_a_read`
- [ ] The route of a class swap on old pages works from `look` to `ship ready` in one run → `tests/test_look_route.py::test_a_class_swap_on_old_pages_goes_through_look_challenge_and_ship_ready`
- [ ] The branch is not pushed → N/A — `git ls-remote origin fix/look-untouched` prints nothing, logged with the head
- [ ] Owner message 1, item 7 is met: every row that can be filled is filled and the owner is told → N/A — `check --quick --plan-stage Draft` accepts every row of this plan, and the hand-back message to the task owner names the head
- [ ] Red proof is logged for the three tests that did not come first in their own commit → N/A — each test run against the code before its fix, the failure logged with the commit
- [ ] Hot paths are clean on the changed hook files at the final head → N/A — `hard-eng.py hot-paths` on the changed hook files, logged with the commit and hooks tree
- [ ] Every other carry rule stays, and the one intended change is the date-only amend → N/A — `tests/test_challenge_carry.py` and `tests/test_look_carry.py` pass in full; the one changed carry test is `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_did_not_move`, which now changes a byte because a date-only amend keeps the tree and carries
- [ ] The logs that the plan cites name their commit and hooks tree → N/A — each cited log starts with its commit and hooks tree
- [x] Static gates are proved through `check` on the head → N/A — `check --base origin/develop --quick` and `--static` with `--plan-stage Draft` on head `e3ded33dd`, both exit 0 (`static-final4.log`)
- [x] No added test string holds a lint-ignore marker → N/A — a search of the added lines of the branch for each lint-ignore marker of ruff, the type checkers, bandit and Semgrep found none
- [x] The newest completed review of the tree decides → `tests/test_equal_tree_carry.py::test_a_newer_findings_review_of_the_same_tree_stops_the_carry`: a clean review, then a findings review of an amended commit with the same tree, then a squash; no carry (the first version of the lookup skipped the findings review and carried the older clean one).
- [x] A measured item that code confirms still counts on a picture with old findings → `tests/test_look_fail_fast.py::test_a_measured_item_of_the_reviewer_still_counts_on_a_picture_with_old_findings`: the outcome is findings, so real pages with a true measured fault still fail.
- [x] Old pictures leave the drift check to the changed pictures → `tests/test_look_untouched.py::test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew`: with one old picture, two other pictures that drift still fail.
- [x] The git common directory of a plain checkout starts no process → `tests/test_equal_tree_carry.py::test_the_common_directory_of_a_plain_checkout_starts_no_git_process`, and a linked worktree still asks git: `tests/test_reviewer_delay.py::test_a_folder_that_moves_to_another_repository_stores_its_records_there`.
- [x] Two tests that expected the old rule now expect the new one → `tests/test_local_ui_proof.py::test_local_complete_check_validates_unchanged_pair_when_dirty_and_skips_in_ci` (a pair with a finding on one side is accepted) and `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_did_not_move` (a date-only amend keeps the tree, so it now carries; the test now changes a byte).
- [x] Logic: the new hooks module joins `known_first_party` → N/A — `challenge_tree` is in `pyproject.toml`; `tests/test_updates.py` and the Complete check passed.

## Baseline + execution

Result: Passed
Evidence: Base develop `e11f5d977`. Each failing test came first in its own commit, except three that came with or after their fix: the drift test and the newest-review test (added with their fixes in `5dcde80b4`) and the one-batch test (added after its fix `bcd05869b`); red proof for each is logged against the code before its fix (see the red-proof line of Acceptance + steps).
Execution: one builder; failing tests, then the fix, for #1103 (look), the ship pair, the challenge carry and the look carry.

## Risks + recovery

A capture whose commit git lost still counts as stale (Proposal row). An equal tree on another branch carries its records too; the code is the same. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Final code `bcd05869b`, hooks tree `13ffed713`, develop `e11f5d977`; the commits after it changed only `checks.md`, this plan and one test file. Tests: at the last hook change, 408 passed in the 16 look, carry, ship and speed test files (`tests/test_equal_tree_carry.py`, `test_look_untouched.py`, `test_look_fail_fast.py`, `test_look_branch_lazy.py`, `test_look_branch_reads.py`, `test_look_base_reads.py`, `test_look_record_reads.py`, `test_look_carry.py`, `test_challenge_carry.py`, `test_gate_speed.py`, `test_local_ui_proof.py`, `test_pre_push_look.py`, `test_look.py`, `test_ui_drift.py`, `test_record_store_shared.py`, `test_capture_freshness.py`); the new one-batch test passed with the 14 others of `tests/test_equal_tree_carry.py` (15 passed) and failed on the code before the batch change; at an earlier hook head, the 74 test files that name a changed hook file with the new files, 1,820 passed; the full suite once at a still earlier head, 12,420 tests, 12,419 passed and 1 failed (`tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule`, an f-string with braces in a new `subprocess.run` call, fixed since and passed in the 1,820). Not run since the last hook change: the broad 74-file set and the full suite; the owner asked for the full suite once after the rebase onto develop. Static at the final head, proved through `check` (owner message 2, item 1); the raw `ruff` and Semgrep runs are extra, and no line rests on a raw gate command: `ruff format --check` and `ruff check` on the changed hook files, exit 0; Semgrep `performance.yaml` and `python.yaml` on the same files, exit 0; `check --quick` (format, lint, strict types), exit 0; `check --static` (complexity, dead code, duplicates, declarations, security), exit 0; logs `static-final.log` in the scratch folder; `check --quick` and `check --static` ran again after the last test commit, both exit 0 (`static-final3.log`), and again on head `e3ded33dd` (`static-final4.log`). `check --plan-stage Complete --base origin/develop` on a Complete copy of this plan (a stub on the `Reviewer:` line; the committed plan stays Draft with `Reviewer: Pending`): exit 0 at the final plan, log `complete5.log`; it leaves performance, tests and security to CI, which the runs above cover except the CI scan. Size limits: `checks.md` is 36,000 bytes against 36,000 (no room), `look_records.py` 990 lines against 1,000. Reader check (owner message 1, item 5): Neon (agy) did not run, its quota was out; Claude opus (effort high) read the diff of `checks.md` cold three times and the text was reworded after each read ("so does", "excepted, below", "needs no new", `look --all`, "files" to "content"); the Claude case `readme-look-carry --judge` passed at `0b2642d4c`, `a6831cf88` and the final text commit `199e73685`; Codex was out. Models and commits are in the scratch log `reader-model.txt`. History: rebuilt with cherry-pick, `git range-diff` shows every other patch unchanged and the tree of the rebuilt head equal to the old one (`range-diff-history.txt`). Counts of work (git calls, process starts and file opens, by a patched `subprocess.Popen` and `open` in test fixtures; develop to head `bcd05869b`): `look` on the next head 11 git calls to 6, opens 37 to 27; `look` first run with other branches' records 39 to 31 git calls, opens 117 to 102; `look` with 20 other records that have no `tree` 13 to 9, opens 62 to 55; `look` in a linked worktree 11 to 11, opens 37 to 37; `challenge` ask with no review 31 to 20, opens 50 to 28; `challenge` ask that carries across a base move 28 to 21, opens 50 to 36; `challenge` ask with 20 earlier reviews 35 to 25, opens 58 to 59 (one more, from the new module). Pre-push through the real hook entry (`push_text.commit_secrets_check`) on a fixture with 15 look records of commits that the branch does not hold, real commits, none with a `tree`: git calls 27 to 27, process starts 29 to 29, opens 97 to 98 (one more, the new module). The first count of this fixture was 27 to 28 git calls, from a second `cat-file` for the head tree; the head tree now goes in the same batch. Timing of the pre-push entry, a fresh process each time, compiled modules, CPU time with children, best of 40, two runs, develop, head and a second develop copy as control in turns: 331 to 340 ms on all three (control and head within 3 ms); the first version, before the batch, cost 8 to 14 ms more. The drops come from the plain-checkout fast path of `challenge.common_dir`; the added equal-tree work is one batched `git cat-file --batch-check`, which only runs when a record belongs to a commit that the branch does not hold. The route is joined from separate fixtures (look, ship pair, challenge carry), not one run.
E2E: N/A — agent tool commands with no user journey; the tests drive the real `look`, `challenge` and `ship` code on git repositories.
Real service: N/A — no outside service.
AI calls: N/A — the change adds no AI call.
Retro: No bug escaped to the base branch. Faults in this branch's own work, each now guarded: a `common_dir` cache broke a moved folder (`tests/test_reviewer_delay.py::test_a_folder_that_moves_to_another_repository_stores_its_records_there`), so the speed offset reads the folder instead; a date-only amend keeps the tree and now carries (`tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_did_not_move` now changes a byte); old findings masked the drift check for every picture (`tests/test_look_untouched.py::test_old_pages_leave_the_drift_check_to_the_pages_that_the_change_drew`); the equal-tree lookup used one `git cat-file` for the commits and a second for the head tree, which cost 8 to 14 ms more in the pre-push entry (the head tree now goes in the same batch; counted and timed above, and `tests/test_equal_tree_carry.py::test_the_equal_tree_lookup_asks_git_once_for_the_head_and_the_commits` holds it); the carry skipped a newer findings review of the same tree (`tests/test_equal_tree_carry.py::test_a_newer_findings_review_of_the_same_tree_stops_the_carry`).

Delivery target: Merge
Delivery: Pending — required remote proof.
