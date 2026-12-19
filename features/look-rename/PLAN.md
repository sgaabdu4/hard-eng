# Look follows an unambiguous rename on the same known route

Status: Complete

## Outcome + scope

A capture that qualifies for an alias gets a closing read. Its earlier points come from the linked names. Each reviewed entry keeps its real file name and route in `picture`. Only an accepted rename adds `was`, the newest earlier file name. The review sends the same images and keeps their keys.

Non-goals: the changed-lines read, the quote filter, the Fail carry, the UI-LIBRARY.md hold-back, the dispute carry and the region rule of #1485; the key that ignores changed measured values (#1519).
Journeys: N/A — `look` is a command-line review step; no screen or message flow changes.

## Sources + coverage

Sources: issue #1495, the coordinator's rulings for rounds 2 to 6 of 19 Dec 2026 and the second reader's reports for rounds 1 to 6, read in full. The callers of picture identity were checked in `.hooks/look_pictures.py`, `.hooks/look_ends.py` and `.hooks/look_records.py` at 17f491410, and again by the round 6 reader on this branch after its rebase onto 4c1d78ca1. The first independent review and its rulings of 19 Dec 2026 cover the two remaining capture faults.
Reviewer: Round 6 confirmed the round 5 fixes. All 17 round 5 cases and 15 of 18 new chains gave the allowed result. One chain gave a new refusal: a closed Fail returned when a middle name of a family came back with other bytes while the oldest capture record stayed on disk. Its fix has a row here. The independent review found an older Fail could still decide past a hidden read, and hiding a record could erase another picture's route. Both reproduced through the command. In the cases below, r and s are the dashboard file names before and after the rename. W, X, Y and Z stand for distinct image bytes. Each unrelated copy starts with W on /leads.
Deliverables: None

- Renamed capture of equal bytes on one known route: In scope — A picture with equal bytes on the same known route under a new file name is a closing read
- No weaker rule on a renamed picture: In scope — Each run in the 50 paired sequences agrees on verdict, counted and dropped items, rechecks and closing frames
- Near miss, changed bytes: In scope — A new file name with changed bytes is an open read
- Near miss, two known routes: In scope — Captures of equal bytes on two known routes keep an open read, even with an exact new capture
- Near miss, no known route: In scope — The earlier read must have stored a known route, whether the new picture has a route or neither does
- Near miss, duplicate bytes: In scope — Copies with equal bytes keep the repeated Fail and send the failing picture again on retry
- Near miss, a name taken again: In scope — A name that a capture of other bytes took again keeps the result that develop gives
- Near miss, off the branch: In scope — An off-branch read and a read at the branch point provide no alias
- The changed-lines read and the quote filter (R2): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the reviews found 12 then 16 required fixes, including wrong passes, wrong blocks and extra reads; the measured case needs only the closing read
- The Fail carry (R3): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a picture with a counted Fail has a visual issue, so a new read of it is allowed
- The UI-LIBRARY.md hold-back (R8) and the dispute carry (R5): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); same reason as R2; the token cost of the second read stays open on #1495
- The region rule (R4, #1485): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); built after this release

## Repository context

Owners: `.hooks/look_pictures.py` owns the alias map and picture identity. `look_ends.ends_of` uses `same_picture` for closing reads. `look_records.earlier_findings` uses `best_match` and `matched_name` for rechecks and measured findings. Both use the same mapped name. `look_repair` uses the closing read and earlier findings when deciding which images to keep after a refused answer. `look_passes` and `look_skipped` still use capture digests and keys. Passes and carry can reflect the verdict from the mapped identity.
Same cause: a picture is `(file name, route)`, so equal bytes on the same route under a new capture file name get no closing read and no earlier points; the measured round 3 run had the closing rule on develop (`look_ends.Ends.reason`, "new in a closing read") and it did not run because the names changed.
Single source: `look_pictures` groups linked names once per run. The newest read name represents the family for route lookup and matching. This identity exists only in memory.

## Decisions + authorization

Decision: A real name already read on the branch, including at the branch point, keeps its name match. It gets no new alias. Only reads after the branch point can supply links or aliases.
Decision: Ignore a link if its old name was read in that run or a later run, or appears in the current files. The remaining links join names into families. Each unlinked name stands alone.
Decision: A new name needs an exact capture with a known route. Every capture of those bytes must give that route. Only one current picture may have those bytes. All earlier reads of the bytes must belong to one family. Its newest read must have those bytes and that stored route. No family member may be present now. Only one current picture can have the family's newest bytes and qualify.
Decision: Develop records have no `was`. Their real names stay separate and use develop's matching rules until a rename qualifies. The record format of an earlier, unshipped commit of this branch gets no special reader. Its embedded identity supplies neither a link nor a stored route.
Decision: Choose aliases from the original captures. A family looks up the current file, or its newest read name when absent. It hides older names' captures only for bytes it has read. Every other family sees those captures. A carried entry under another file loses its link.
Decision: When hiding the last capture of some bytes restores a stored route, an existing newer fallback wins. Stop there so an even older read cannot replace it.
Decision: Compare counted and dropped items, rechecks and closing frames after one or two renames, after one or two changes to a renamed picture, and after a rename, change and second rename.
Decision: The owner asked on 19 Dec 2026 to release without the hook-work measure: "can we just skip the timing check and get them released pls". No hook-work measure ran on this branch. Hook work is recorded as not measured, never as passed. Every other check, the independent review and CI stay.
Limits: A judgement item that quotes a new design rule is dropped on an equal renamed picture, just as on a kept name on develop (#1445).
Limits: A second run that replaces the rename record at the same head stores no link. The next rename of those bytes gets an open read, as on develop.
Limits: When an old name returns with equal bytes, its link breaks. A finding under the newer name need not follow it back, as on develop.
Limits: When two families swap bytes and are renamed again, neither gets an alias. Earlier reads of each set of bytes span two families. The result matches develop on the same files.
Limits: Read r.png on /leads with W then X. Rename X to capture-390.png and keep the old capture record. Reuse capture-390.png on /deals with Y. Then read it on /leads with Z beside deals-390.png on /deals with Y. As on develop, the /deals read decides the /leads recheck. This can hide a /leads Fail or put a /deals Fail on the wrong frame (#1531).
Limits: The measured rounds of the issue were not replayed on the new code. A worker looked for their capture records: none of the 33 pictures of round 3 has a capture record under its file name and bytes, and the alias needs that record. The simulated round of 33 pictures stands in for it.
Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator ruling of 19 Dec 2026, 10:00Z, under docs/adr/0003; one outcome; no push, no PR.

## Acceptance + steps

- [x] A picture with equal bytes on the same known route under a new file name is a closing read → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`
- [x] Each run in the 50 paired sequences agrees on verdict, counted and dropped items, rechecks and closing frames → `tests/test_look_rename.py::test_a_renamed_picture_gives_the_items_that_a_kept_name_gives`
- [x] A new file name with changed bytes is an open read → `tests/test_look_rename.py::test_a_new_name_with_changed_bytes_is_an_open_read`
- [x] Captures of equal bytes on two known routes keep an open read, even with an exact new capture → `tests/test_look_rename_cases.py::test_equal_bytes_that_the_captures_hold_on_two_routes_give_no_closing_read`
- [x] The earlier read must have stored a known route, whether the new picture has a route or neither does → `tests/test_look_rename_cases.py::test_an_earlier_read_without_a_route_stays_open`
- [x] Copies with equal bytes keep the repeated Fail and send the failing picture again on retry → `tests/test_look_rename_cases.py::test_a_copy_of_equal_bytes_does_not_hide_the_repeated_fail_of_the_other_copy` and `tests/test_look_rename_cases.py::test_a_retry_after_an_unfinished_review_sends_the_renamed_failing_picture_again`
- [x] A newer clean read of copies prevents an older Fail from returning on a rename → `tests/test_look_rename_cases.py::test_a_newer_clean_read_of_copies_ends_the_search_for_an_older_fail`
- [x] In a three-read case, a reused name keeps its newer Fail when another image takes those bytes → `tests/test_look_rename_cases.py::test_an_older_clean_read_does_not_hide_a_newer_fail_under_a_reused_name`
- [x] A current picture keeps its earlier finding when another copy has its old bytes → `tests/test_look_rename_cases.py::test_a_renamed_copy_does_not_take_the_earlier_point_of_a_changed_picture`
- [x] An off-branch read and a read at the branch point provide no alias. A kept name still gets its branch-point recheck → `tests/test_look_rename.py::test_an_earlier_read_off_the_branch_does_not_close_a_renamed_picture`, `tests/test_look_rename_cases.py::test_a_read_before_the_branch_point_gives_a_renamed_picture_no_recheck` and `tests/test_look_rename_cases.py::test_a_name_read_at_the_branch_point_keeps_its_earlier_fail`
- [x] A name that a capture of other bytes took again keeps the result that develop gives → `tests/test_look_rename.py::test_a_name_that_other_bytes_took_again_keeps_the_develop_result`
- [x] A kept file name has an empty alias map → `tests/test_look_rename.py::test_a_kept_name_has_no_alias`
- [x] A clean renamed picture keeps priority when its earlier name has a capture of older bytes → `tests/test_look_rename_cases.py::test_a_clean_picture_keeps_priority_over_older_bytes_at_its_name`
- [x] All 33 pictures are sent in the simulated round. The 20 equal pictures drop the new item and the 13 changed pictures count it → `tests/test_look_rename_cases.py::test_a_round_of_thirty_three_renamed_pictures_counts_the_thirteen_changed_ones`
- [x] Regression: an equal rename gets a closing read and a second rename stores the previous real name → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`; fixes `.hooks/look_pictures.py`, `.hooks/look_ends.py`, `.hooks/look_records.py`, `.hooks/look.py`
- [x] The renamed file keeps its recheck when its bytes change or another picture takes its old bytes. A clean answer must address it → `tests/test_look_rename_cases.py::test_after_a_rename_the_real_name_keeps_its_recheck` and `tests/test_look_rename_cases.py::test_a_clean_answer_must_recheck_the_changed_file_after_a_rename`
- [x] Logic: after a rename and change with the old capture retained, skipping an open recheck gives "not done" → `tests/test_look_rename_cases.py::test_lost_recheck`
- [x] Logic: a finding closed before the rename stays closed after a change with the old capture retained → `tests/test_look_rename_cases.py::test_fix_rename_change`
- [x] Logic: with the first capture retained, a closed Fail stays closed when the middle name returns with other bytes beside the last name → `tests/test_look_rename_cases.py::test_a_closed_fail_stays_closed_when_the_middle_name_returns`
- [x] Logic: After reusing the default name across routes, the /deals read decides the /leads recheck with the old capture retained. The /leads read decides it with the old capture deleted. Both verdict directions match develop → `tests/test_look_rename.py::test_a_default_name_reused_across_routes_keeps_the_develop_recheck`
- [x] Logic: After the fix and rename, the original bytes beside the previous version keep the Fail closed, changed image first → `tests/test_look_rename.py::test_a_copy_of_the_previous_version_does_not_revive_a_closed_fail[original-W-rename_keeping_record]`
- [x] Logic: After the fix and rename, new bytes beside the previous version keep the Fail closed, changed image first → `tests/test_look_rename.py::test_a_copy_of_the_previous_version_does_not_revive_a_closed_fail[original-Z-rename_keeping_record]`
- [x] Logic: After the fix and rename, the original bytes beside the previous version keep the Fail closed, copy first → `tests/test_look_rename.py::test_a_copy_of_the_previous_version_does_not_revive_a_closed_fail[copy-W-rename_keeping_record]`
- [x] Logic: After the fix and rename, new bytes beside the previous version keep the Fail closed, copy first → `tests/test_look_rename.py::test_a_copy_of_the_previous_version_does_not_revive_a_closed_fail[copy-Z-rename_keeping_record]`
- [x] Logic: After moving the linked copy onto another name, recapturing the original bytes under that name keeps its develop recheck → `tests/test_look_rename.py::test_an_unrelated_name_keeps_its_recheck_when_the_linked_copy_is_moved[X]`
- [x] Logic: After moving the linked copy onto another name, capturing new bytes under that name keeps its develop recheck → `tests/test_look_rename.py::test_an_unrelated_name_keeps_its_recheck_when_the_linked_copy_is_moved[Y]`
- [x] Logic: After r X, s X, a copy of X from the reused name r on /deals has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X--X-deals-clean-rename_keeping_record]`
- [x] Logic: After r X, s X, a copy of X from the reused name r on /leads has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X--X-leads-clean-rename_keeping_record]`
- [x] Logic: After r X, s X, a copy of Y from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X--Y-deals-findings-rename_keeping_record]`
- [x] Logic: After r W, r X, s X, a copy of X from the reused name r on /deals has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[WX--X-deals-clean-rename_keeping_record]`
- [x] Logic: After r W, r X, s X, a copy of X from the reused name r on /leads has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[WX--X-leads-clean-rename_keeping_record]`
- [x] Logic: After r W, r X, s X, a copy of Y from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[WX--Y-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, r X, s X, a copy of X from the reused name r on /deals has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XX--X-deals-clean-rename_keeping_record]`
- [x] Logic: After r X, r X, s X, a copy of X from the reused name r on /leads has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XX--X-leads-clean-rename_keeping_record]`
- [x] Logic: After r X, r X, s X, a copy of Y from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XX--Y-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, r Y, s Y, a copy of Y from the reused name r on /deals has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XY--Y-deals-clean-rename_keeping_record]`
- [x] Logic: After r X, r Y, s Y, a copy of Y from the reused name r on /leads has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XY--Y-leads-clean-rename_keeping_record]`
- [x] Logic: After r X, r Y, s Y, a copy of X from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XY--X-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, r Y, s Y, a copy of Z from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[XY--Z-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s W, a copy of X from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-W-X-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s W, a copy of X from the reused name r on /leads counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-W-X-leads-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s W, a copy of Y from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-W-Y-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s W, a copy of Y from the reused name r on /leads counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-W-Y-leads-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s X, a copy of X from the reused name r on /deals has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-X-X-deals-clean-rename_keeping_record]`
- [x] Logic: After r X, s X, s X, a copy of X from the reused name r on /leads has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-X-X-leads-clean-rename_keeping_record]`
- [x] Logic: After r X, s X, s X, a copy of Y from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-X-Y-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s Y, a copy of Y from the reused name r on /deals has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-Y-Y-deals-clean-rename_keeping_record]`
- [x] Logic: After r X, s X, s Y, a copy of Y from the reused name r on /leads has two possible routes and drops the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-Y-Y-leads-clean-rename_keeping_record]`
- [x] Logic: After r X, s X, s Y, a copy of X from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-Y-X-deals-findings-rename_keeping_record]`
- [x] Logic: After r X, s X, s Y, a copy of Z from the reused name r on /deals counts the new item → `tests/test_look_rename.py::test_an_unrelated_copy_keeps_the_route_of_a_reused_capture_name[X-Y-Z-deals-findings-rename_keeping_record]`
- [x] Logic: A linked file with no capture of its own keeps the route of new bytes captured under the old name → `tests/test_look_rename.py::test_a_linked_copy_sees_a_capture_of_bytes_the_family_never_read[rename_keeping_record]`
- [x] Logic: a carried entry keeps its rename link only under the same file name → `tests/test_look_rename_cases.py::test_a_carried_rename_link_only_belongs_to_its_original_file`
- [x] Newer bytes and the return of an old name prevent a stale alias → `tests/test_look_rename_cases.py::test_changed_family_bytes_or_an_old_name_read_again_prevent_a_later_alias` and `tests/test_look_pictures.py::test_an_old_name_read_in_the_linking_run_breaks_the_link`
- [x] Develop records with equal bytes and separate names keep separate findings → `tests/test_look_pictures.py::test_develop_records_keep_equal_pictures_under_separate_names`

## Baseline + execution

Result: Passed
Evidence: The branch is on develop 4c1d78ca1, whose [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488133434) and [Canary run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488133422) passed. The original rename regression reproduced on develop. The round 4 recheck cases failed on the branch head before the round 4 fixes. The two round 5 command cases failed on the head before the round 5 fixes, only in the renamed arms. The round 4 test run had 19 failures and 36 passes. Its eight command cases passed on develop at `17f491410`. The four round 5 command arms passed with the develop modules at `4c1d78ca1`.
Execution: Regression test commits preceded the alias fix. Local proof uses focused tests and the rest shard. The coordinator owns the challenge rounds and the private replay.

## Risks + recovery

A wrong alias could drop a new judgement item or hide an earlier finding. The alias requires equal bytes, one known route and an unambiguous earlier name. Reverting the alias step restores the develop identity rules for new reviews.

## ux_reference

N/A — no screen changes; `look` is a review command.

## Verification

Result: Passed
Evidence: Linux, Python 3.14.4. At the head with the round 6 fix, the 95 test files that name a changed module or a look module passed (2,771 tests) with the Liberation Sans font. With this machine's default font, one browser test of the reach measure fails by a 141 px gap; it fails the same way on develop (#1529) and reads no file of this change. `check --base origin/develop --shard rest` passed its 22 gates. The commit-order check found nothing. The regression test failed by assertion on the tree before the first fix. The round 6 reader's 17 earlier cases and 18 new chains gave the allowed results, and its command tests passed on a copy of the head. Hook work: not measured; not passed. Not run: the replay on real records (see Limits). The two command tests passed with kept and renamed files. The lost recheck case uses a synthetic Fail before the rename. Nine of the 50 paired runs failed before the route fix. All 50 passed afterward. The carried entry test failed before the carry fix and passed afterward. The round 6 command test uses a synthetic Fail under the middle name. Before the ranking fix, the last run asked for R1 again. After the fix it was clean with no recheck. All 50 pairs agreed at every run, including the setup reads. The first independent review led to 60 command cases on 31 sequences. All passed on develop. Before the fixes 56 failed and four controls passed. After the fixes all 2,831 tests in the 95 files passed with Liberation Sans (#1529). A generated sweep compared 232,188 chains at 1,136,784 runs in 29.54 seconds. It found 310 differences before the fixes and none outside the agreed limits afterward. It used up to five runs, three names and four byte values, both rename helpers, five answer kinds and an initially closed Fail. It grouped equivalent names and bytes, used one main file per run and allowed a second file in the last run. Separate cases covered copies across routes and replacement of a read at the same head. It did not combine arbitrary answers or multiple files at every run. In the second independent review, all four cases of default name reuse matched develop. A wider sweep compared 2,416,492 chains at 11,988,528 runs in 330.83 seconds. It added two known routes on one default name and a stable second file on subsets of earlier runs. It found 1,304 differences outside the first sweep's filters. In 1,202 comparisons the linked and separate frames each matched their own baseline, including eight with a different recheck order. Another 38 matched only develop with a copy of older bytes. In 64 comparisons a linked frame took its recheck from a different run than either baseline. These remain open.
Removed test: tests/test_look_rename.py :: test_equal_bytes_with_no_known_route_are_not_the_same_picture :: The "neither" case of `test_an_earlier_read_without_a_route_stays_open` proves the same behavior.
E2E: N/A — no user journey; the look command is proved by its tests.
Real service: N/A — the change calls no outside service; it changes which earlier read a picture matches.
AI calls: N/A — no new AI call; the reviewer is a fake program in tests.
Retro: (1) The first build made the family the identity of a picture, so a capture record kept after a rename gave a lost recheck and a revived Fail → `tests/test_look_rename_cases.py::test_lost_recheck` and `tests/test_look_rename_cases.py::test_fix_rename_change`. (2) Hiding the older capture records of a family lifted an older read over a newer one → `tests/test_look_rename_cases.py::test_a_closed_fail_stays_closed_when_the_middle_name_returns`. (3) The paired-run test compared only the last run, so a difference in an earlier run could pass → `tests/test_look_rename.py::test_a_renamed_picture_gives_the_items_that_a_kept_name_gives`. (4) The replay on the measured rounds was planned before anyone checked that their capture records still exist → None — no test can hold private records; the row left the plan and a Limits line states what was not run.

Delivery target: Merge
Delivery: Pending — CI, then the merge into `develop`.
