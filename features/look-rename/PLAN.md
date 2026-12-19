# Look treats equal bytes on the same known route under a new file name as the same picture

Status: Draft

## Outcome + scope

A renamed capture gets the earlier picture's identity when the bytes, known route and names make the match unique. It gets the same closing read, earlier points and "new in a closing read" reason as a kept file name. The review still sends the same images and uses their actual file names and keys. The record's `picture` field keeps the earlier identity across later renames. Non-goals: the changed-lines read, the quote filter, the Fail carry, the UI-LIBRARY.md hold-back, the dispute carry and the region rule of #1485; the key that ignores changed measured values (#1519).
Journeys: N/A — `look` is a command-line review step; no screen or message flow changes.

## Sources + coverage

Sources: hard-eng issue #1495, read in full; the coordinator's rulings of 19 Dec 2026, 10:00Z (`rulings-second-reader-2.md`), read in full; the second reader's round 1 and round 2 reports on the old branch, read in full; `.hooks/look_pictures.py`, `.hooks/look_ends.py` and `.hooks/look_records.py` at 17f491410, read in full for the callers of picture identity
Reviewer: Not run yet — the coordinator starts the second reader; its list goes here before Ready.
Deliverables: None

- Renamed capture of equal bytes on one known route: In scope — A picture with equal bytes on the same known route under a new file name is a closing read
- No weaker rule on a renamed picture: In scope — A renamed picture gives the same counted and not counted items as a kept file name, for each kind of item
- Near miss, changed bytes: In scope — A new file name with changed bytes is an open read
- Near miss, two known routes: In scope — A capture record on a second route rules out the alias, even when the new name has an exact capture record
- Near miss, no known route: In scope — Equal bytes with no known route are not the same picture
- Near miss, duplicate bytes: In scope — Multiple earlier identities or current copies rule out the alias for closing reads and rechecks
- Near miss, a name taken again: In scope — A name that a capture of other bytes took again keeps the result that develop gives
- Near miss, off the branch: In scope — An earlier read at a head that is not on this branch does not close a renamed picture
- The changed-lines read and the quote filter (R2): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the reviews found 12 then 16 required fixes, including wrong passes, wrong blocks and extra reads; the measured case needs only the closing read
- The Fail carry (R3): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a picture with a counted Fail has a visual issue, so a new read of it is allowed
- The UI-LIBRARY.md hold-back (R8) and the dispute carry (R5): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); same reason as R2; the token cost of the second read stays open on #1495
- The region rule (R4, #1485): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); built after this release

## Repository context

Owners: `.hooks/look_pictures.py` owns the alias map and picture identity. `look_ends.ends_of` uses `same_picture` for closing reads. `look_records.earlier_findings` uses `best_match` and `matched_name` for rechecks and measured findings. Both use the same mapped name. `look_repair` uses the closing read and earlier findings when deciding which images to keep after a refused answer. `look_passes` and `look_skipped` still use capture digests and keys. Passes and carry can reflect the verdict from the mapped identity.
Same cause: a picture is `(file name, route)`, so equal bytes on the same route under a new capture file name get no closing read and no earlier points; the measured round 3 run had the closing rule on develop (`look_ends.Ends.reason`, "new in a closing read") and it did not run because the names changed.
Single source: `look_pictures` builds one alias map per run. Each picture identity is still a file name and route.

## Decisions + authorization

Decision: A name already read on this branch has priority. A rename needs an exact capture with a known route, agreement from every capture of those bytes, and one copy in the current run.
Decision: Only reads after the branch point can supply an alias. All such reads of the bytes must agree on one earlier identity and its stored route. The earlier name must be absent from the current run. If two pictures qualify for that name, neither gets it.
Decision: The equivalence test runs each case with kept and renamed files and compares the counted and dropped items, including a mixed answer.
Limits: A judgement item that quotes a new design rule is dropped on an equal renamed picture, just as on a kept name on develop (#1445).
Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator ruling of 19 Dec 2026, 10:00Z, under docs/adr/0003; one outcome; no push, no PR.

## Acceptance + steps

- [x] A picture with equal bytes on the same known route under a new file name is a closing read → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`
- [x] A renamed picture gives the same counted and not counted items as a kept file name, for each kind of item → `tests/test_look_rename.py::test_a_renamed_picture_gives_the_items_that_a_kept_name_gives`
- [x] A new file name with changed bytes is an open read → `tests/test_look_rename.py::test_a_new_name_with_changed_bytes_is_an_open_read`
- [x] Captures of equal bytes on two known routes keep an open read, even with an exact new capture → `tests/test_look_rename_cases.py::test_equal_bytes_that_the_captures_hold_on_two_routes_give_no_closing_read`
- [x] The earlier read must have stored a known route, whether the new picture has a route or neither does → `tests/test_look_rename_cases.py::test_an_earlier_read_without_a_route_stays_open`
- [x] Copies with equal bytes keep the repeated Fail and send the failing picture again on retry → `tests/test_look_rename_cases.py::test_a_copy_of_equal_bytes_does_not_hide_the_repeated_fail_of_the_other_copy` and `tests/test_look_rename_cases.py::test_a_retry_after_an_unfinished_review_sends_the_renamed_failing_picture_again`
- [x] A newer clean read of copies prevents an older Fail from returning on a rename → `tests/test_look_rename_cases.py::test_a_newer_clean_read_of_copies_ends_the_search_for_an_older_fail`
- [x] In a three-read case, a reused name keeps its newer Fail when another image takes those bytes → `tests/test_look_rename_cases.py::test_an_older_clean_read_does_not_hide_a_newer_fail_under_a_reused_name`
- [x] A current picture keeps its earlier finding when another copy has its old bytes → `tests/test_look_rename_cases.py::test_a_renamed_copy_does_not_take_the_earlier_point_of_a_changed_picture`
- [x] An off-branch read and a read at the branch point provide no alias. A kept name still gets its branch-point recheck → `tests/test_look_rename.py::test_an_earlier_read_off_the_branch_does_not_close_a_renamed_picture`, `tests/test_look_rename_cases.py::test_a_read_before_the_branch_point_gives_a_renamed_picture_no_recheck` and `tests/test_look_rename_cases.py::test_a_name_read_at_the_branch_point_keeps_its_earlier_fail`
- [x] A kept file name has an empty alias map → `tests/test_look_rename.py::test_a_kept_name_has_no_alias`
- [x] A clean renamed picture keeps priority when its earlier name has a capture of older bytes → `tests/test_look_rename_cases.py::test_a_clean_picture_keeps_priority_over_older_bytes_at_its_name`
- [x] All 33 pictures are sent in the simulated round. The 20 equal pictures drop the new item and the 13 changed pictures count it → `tests/test_look_rename_cases.py::test_a_round_of_thirty_three_renamed_pictures_counts_the_thirteen_changed_ones`
- [ ] Logic: the replay of the measured rounds 2 to 3 on the new code gives the closing and counted numbers → N/A — a private replay of real records outside the repository; the coordinator runs it
- [x] Regression: a renamed capture keeps its earlier identity through a second rename → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`

## Baseline + execution

Result: Rename regression reproduced on develop. The eight review regressions failed on the first implementation and passed on develop. The branch-point name regression also passed on develop.
Evidence: The red run had 10 failures and 11 passes. Running the nine regression cases on develop at `17f491410` gave 9 passes.
Execution: Regression test commits preceded the alias fix. Local proof uses focused tests and the rest shard. The coordinator runs hook timing, the challenge rounds and the private replay.

## Risks + recovery

A wrong alias could drop a new judgement item or hide an earlier finding. The alias requires equal bytes, one known route and an unambiguous earlier name. Reverting the alias step restores the develop identity rules for new reviews.

## ux_reference

N/A — no screen changes; `look` is a review command.

## Verification

Result: The focused tests passed. Independent review and the private replay remain open.
Evidence: 273 focused tests passed, including the review regressions and the 33-picture round.
Removed test: tests/test_look_rename.py :: test_equal_bytes_with_no_known_route_are_not_the_same_picture :: The "neither" case of `test_an_earlier_read_without_a_route_stays_open` proves the same behavior.
E2E: N/A — no user journey; the look command is proved by its tests.
Real service: N/A — the change calls no outside service; it changes which earlier read a picture matches.
AI calls: N/A — no new AI call; the reviewer is a fake program in tests.
Retro: Pending

Delivery target: Merge
Delivery: Pending — CI, then the merge into `develop`.
