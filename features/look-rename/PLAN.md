# Look follows an unambiguous rename on the same known route

Status: Complete

## Outcome + scope

A new name that qualifies for an alias gets the closing read and earlier points of its sole earlier name. Otherwise develop's matching rules apply to the actual name. Each entry keeps the real file name and route in `picture`. Only an accepted rename adds `was`. The review sends the same images and keeps their keys.

Non-goals: the changed-lines read, the quote filter, the Fail carry, the UI-LIBRARY.md hold-back, the dispute carry and the region rule of #1485. The measured values in review keys follow #1443 and #1519 on develop.
Journeys: N/A — `look` is a command-line review step; no screen or message flow changes.

## Sources + coverage

Sources: issue #1495, the coordinator's rulings for rounds 2 to 6 of 19 Dec 2026 and the second reader's reports for rounds 1 to 6, read in full. The two independent reviews, both closing reviews and the coordinator's rulings on them were read in full. The second review and the wider sweep led to the final rule below. The closing reviews found that two reads on one commit can share a record and that a clean rerun could erase the first name.
Reviewer: The earlier rule joined names across reads and hid older captures. This could lose a recheck or revive a closed Fail. The second review's example matched develop (#1531). A wider sweep found a different case where the branch selected a different read from either baseline. Both outcomes reproduced through the command. In the cases below, r and s are the dashboard names before and after the rename. W, X, Y and Z stand for distinct image bytes. Each unrelated copy starts with W on /leads.
Deliverables: None

- Renamed capture of equal bytes on one known route: In scope — A new name for one unchanged earlier picture on one known route gets a closing read
- No weaker rule on a renamed picture: In scope — All 50 pairs check verdicts, counted and dropped items, rechecks and closing frames at each read under the unique name rule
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
Single source: `look_pictures` chooses aliases once per run from the real names and stored routes. A stored `was` counts as prior use of a name only when testing uniqueness.

## Decisions + authorization

Decision: Use the rule “unique, or develop”. Exactly one earlier pair of file name and route must hold the bytes. That earlier name must have no other bytes or route. The new name must be unused. Its current route must be the same known route. When all four conditions hold, use the kept name for matching. Otherwise use develop's result for the actual name.
Decision: Only reads after the branch point can supply the earlier pair. A name read at the branch point cannot be a new name. The earlier file must be absent from the current run.
Decision: A new name needs an exact capture. Every capture of those bytes must give the same known route. The current name and bytes must each occur only once among all current pictures.
Decision: A renamed picture can be both closing and untouched. The alias matches earlier findings. The current capture supplies the measurements. On an untouched picture, a judgement item stays in the record as untouched. Under #1443 an old measured item also stays uncounted when the required facts and both design files match the base. Changed facts count. Colour always counts.
Decision: A reread on the same commit keeps the earlier name in `was` for the same file and bytes. It can rule out a later alias but cannot join findings across names. A carried entry under another file loses it. Keep all capture records visible and use develop's match order for every read.
Decision: Compare counted and dropped items, rechecks and closing frames after one or two renames, after one or two changes to a renamed picture, and after a rename, change and second rename.
Decision: hook work is measured for this change. On 19 Dec 2026 the timing tool gave no usable verdict, so the measure was open for one day and was never recorded as passed. On 20 Dec it ran with `hook_work.py --base origin/develop` at 3465e6149 against develop f79c2ebe0. Stop, session, guard and guard-sibling each gave counts head <= base yes and CPU difference inside the control band yes. Pre-push: imports 2,008, file opens 2,754, process starts 80, Git starts 63, pattern compiles 4,506 and gate runs 3 are equal on base, head and control, and the CPU difference is inside the control band; the tool printed "no" only for its sampler rate rule (943, 1,098 and 1,121 reads of process files with a noise of 1,433), which is the tool fault of #1526: the memory sampler on develop reads every process on the machine, so its count follows the machine and not the change.
Limits: A judgement item that quotes a new design rule is dropped on a qualifying rename, just as on a kept name on develop (#1445).
Limits: After an equal rename, two real names have held those bytes. A second rename gets an open read even when the first rename replaced the original read at the same commit. In that case the surviving entry's `was` is the only evidence of the original name.
Limits: When an old name returns it keeps its own history. A finding under the newer name need not follow it back, as on develop.
Limits: When two names swap bytes and are renamed again, neither gets an alias. Each set of bytes has two earlier names.
Limits: Read r.png on /leads with W then X. Rename X to capture-390.png and keep the old capture record. Reuse capture-390.png on /deals with Y. Then read it on /leads with Z beside deals-390.png on /deals with Y. As on develop, the /deals read decides the /leads recheck. This can hide a /leads Fail or put a /deals Fail on the wrong frame (#1531).
Limits: The measured rounds of the issue were not replayed on the new code. A worker looked for their capture records: none of the 33 pictures of round 3 has a capture record under its file name and bytes, and the alias needs that record. The simulated round of 33 pictures stands in for it.
Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator ruling of 19 Dec 2026, 10:00Z, under docs/adr/0003; one outcome; no push, no PR.

## Acceptance + steps

- [x] A new name for one unchanged earlier picture on one known route gets a closing read → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`
- [x] Logic: a renamed untouched picture keeps the judgement item and an unchanged measured item in the record as uncounted → `tests/test_look_old_measured.py::test_an_untouched_rename_uses_the_current_measurements[unchanged]`
- [x] Logic: the same rename counts a changed measurement from the current capture while the judgement item stays uncounted → `tests/test_look_old_measured.py::test_an_untouched_rename_uses_the_current_measurements[changed]`
- [x] All 50 pairs check verdicts, counted and dropped items, rechecks and closing frames at each read under the unique name rule → `tests/test_look_rename.py::test_a_renamed_picture_gives_the_items_that_a_kept_name_gives`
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
- [x] A name with two versions closes its own read and gives a new name an open read → `tests/test_look_rename_cases.py::test_a_name_with_two_versions_closes_only_its_own_read`
- [x] All 33 pictures are sent in the simulated round. The 20 equal pictures drop the new item and the 13 changed pictures count it → `tests/test_look_rename_cases.py::test_a_round_of_thirty_three_renamed_pictures_counts_the_thirteen_changed_ones`
- [x] Regression: the first equal rename of an unchanged picture drops a new judgement item in a closing read → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`; fixes `.hooks/look_pictures.py`, `.hooks/look_ends.py`, `.hooks/look_records.py`, `.hooks/look.py`
- [x] Logic: a second rename of those bytes gets an open read because two names have held them → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`
- [x] Logic: when a clean s.png read replaces a clean r.png read on the same commit, a new judgement item on t.png counts on the next commit → `tests/test_look_rename.py::test_a_second_rename_counts_a_new_item_after_a_same_commit_rename[False]`
- [x] Logic: after another clean read of s.png on that commit, the new judgement item on t.png still counts → `tests/test_look_rename.py::test_a_second_rename_counts_a_new_item_after_a_same_commit_rename[True]`
- [x] Logic: repeated reads of one name and digest allow a rename only when the stored routes agree → `tests/test_look_rename.py::test_repeated_reads_allow_a_rename_only_on_one_stored_route`
- [x] Logic: after W then X on /leads and W on /deals, renaming W beside a copy of X keeps develop's recheck on the next /leads read in both verdict directions → `tests/test_look_rename.py::test_a_rename_after_route_and_byte_reuse_keeps_the_develop_recheck`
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
- [x] Logic: A previously renamed file with no capture of its own keeps the route of new bytes captured under the old name → `tests/test_look_rename.py::test_a_linked_copy_sees_a_capture_of_bytes_the_family_never_read[rename_keeping_record]`
- [x] Logic: a carried entry keeps its rename link only under the same file name → `tests/test_look_rename_cases.py::test_a_carried_rename_link_only_belongs_to_its_original_file`
- [x] Newer bytes and the return of an old name prevent a stale alias → `tests/test_look_rename_cases.py::test_changed_family_bytes_or_an_old_name_read_again_prevent_a_later_alias` and `tests/test_look_pictures.py::test_an_old_name_read_in_the_linking_run_breaks_the_link`
- [x] Develop records with equal bytes and separate names keep separate findings → `tests/test_look_pictures.py::test_develop_records_keep_equal_pictures_under_separate_names`

## Baseline + execution

Result: Passed
Evidence: The original baseline was develop 4c1d78ca1, whose [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488133434) and [Canary run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488133422) passed. The original rename regression reproduced on develop. The round 4 recheck cases failed on the branch head before the round 4 fixes. The two round 5 command cases failed on the head before the round 5 fixes, only in the renamed arms. The round 4 test run had 19 failures and 36 passes. Its eight command cases passed on develop at `17f491410`. The four round 5 command arms passed with the develop modules at `4c1d78ca1`. After the rebase onto part B of #1533, the closing review's same-commit case failed by assertion before the fix.
Execution: Regression test commits preceded the alias fix. Local proof uses focused tests and the rest shard. The coordinator owns the challenge rounds and the private replay.

## Risks + recovery

A wrong alias could drop a new judgement item or hide an earlier finding. The alias requires equal bytes, one known route and an unambiguous earlier name. Reverting the alias step restores the develop identity rules for new reviews.

Review declined: .hooks/challenge_bundle.py:160 a `must fix` in backticks after a place that no finding line reads is stored as clean :: this change does not touch the review code; the fault is in the review code on `develop` and is recorded as #1547.
Review declined: .hooks/challenge_bundle.py:178 a later round does not count a place written as a full path into the checkout :: this change does not touch the review code; the limit is in the review code on `develop` and is recorded as #1543.

## ux_reference

N/A — no screen changes; `look` is a review command.

## Verification

Result: Passed
Evidence: Linux, Python 3.14.4. The first equal rename after a one-line design change failed by assertion on develop and passed here. The second rename gets an open read. All 50 paired sequences check each read. In 18 sequences a source with two versions gives the new name an open read. In 20 sequences the second rename opens. Six sequences include both cases. The four command cases for the second review matched develop (#1531). The earlier sweep found 64 rechecks that differed from both baselines. The new command test failed in three of four cases before the change. All four matched develop afterward. The lost recheck and middle name tests use synthetic Fails. The wider sweep covers up to five runs, three names, four byte values, both rename helpers and two routes on a default name. It includes a stable second file on subsets of earlier reads. It omits arbitrary answer combinations and arbitrary changes to the second file. The sweep before the rebase onto develop included a first rename that replaced the original read on the same commit, with zero, one or two extra reads there. It checked 2,416,528 chains at 11,988,672 reads in 285.32 seconds. For 1,105,064 reads it compared the whole result with develop under the kept name. For 10,883,608 reads it compared with develop under the actual names. No differences remained. Before the rerun fix, an extra clean read of s.png lost the new item on t.png. The command now counts the item with or without the rerun and on separate commits. On develop, 71 command cases passed before the rebase. Before the rebase, all 2,845 tests in 95 focused files passed with Liberation Sans for #1529. Both untouched rename cases failed on develop at `39a03c100` because the original name was missing. With #1443 and the rename rule together, both passed. The judgement item stayed uncounted in both cases. Only the changed measurement counted. All 3,122 tests in the combined 103 focused files passed with the same font setting. The coordinator handles hook timing. The real records were not replayed (see Limits).
Removed test: tests/test_look_rename.py :: test_equal_bytes_with_no_known_route_are_not_the_same_picture :: The "neither" case of `test_an_earlier_read_without_a_route_stays_open` proves the same behavior.
E2E: N/A — no user journey; the look command is proved by its tests.
Real service: N/A — the change calls no outside service; it changes which earlier read a picture matches.
AI calls: N/A — no new AI call; the reviewer is a fake program in tests.
Retro: (1) The first build made the family the identity of a picture, so a capture record kept after a rename gave a lost recheck and a revived Fail → `tests/test_look_rename_cases.py::test_lost_recheck` and `tests/test_look_rename_cases.py::test_fix_rename_change`. (2) Hiding the older capture records of a family lifted an older read over a newer one → `tests/test_look_rename_cases.py::test_a_closed_fail_stays_closed_when_the_middle_name_returns`. (3) The paired-run test compared only the last run, so a difference in an earlier run could pass → `tests/test_look_rename.py::test_a_renamed_picture_gives_the_items_that_a_kept_name_gives`. (4) The replay on the measured rounds was planned before anyone checked that their capture records still exist → None — no test can hold private records; the row left the plan and a Limits line states what was not run.

Delivery target: Merge
Delivery: Pending — CI, then the merge into `develop`.
