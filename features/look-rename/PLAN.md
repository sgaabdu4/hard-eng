# Look treats equal bytes on the same known route under a new file name as the same picture

Status: Draft

## Outcome + scope

A picture whose bytes equal the bytes of a picture that a run on this branch read, on the same one known route, is the same picture whatever its file name. The closing read, the earlier points and the "new in a closing read" reason then apply to it as they apply to a kept file name. Nothing else changes: what is sent, the keys, the prompt for a design change, the disputes and the records stay as they are. Non-goals: the changed-lines read, the quote filter, the Fail carry, the UI-LIBRARY.md hold-back, the dispute carry and the region rule of #1485; the key that ignores changed measured values (#1519).
Journeys: N/A — `look` is a command-line review step; no screen or message flow changes.

## Sources + coverage

Sources: hard-eng issue #1495, read in full; the coordinator's rulings of 19 Dec 2026, 10:00Z (`rulings-second-reader-2.md`), read in full; the second reader's round 1 and round 2 reports on the old branch, read in full; `.hooks/look_pictures.py`, `.hooks/look_ends.py` and `.hooks/look_records.py` at 17f491410, read in full for the callers of picture identity
Reviewer: Not run yet — the coordinator starts the second reader; its list goes here before Ready.
Deliverables: None

- Renamed capture of equal bytes on one known route: In scope — A picture with equal bytes on the same known route under a new file name is a closing read
- No weaker rule on a renamed picture: In scope — A renamed picture gives the same counted and not counted items as a kept file name, for each kind of item
- Near miss, changed bytes: In scope — A new file name with changed bytes is an open read
- Near miss, two known routes: In scope — Equal bytes on two known routes are not the same picture
- Near miss, no known route: In scope — Equal bytes with no known route are not the same picture
- Near miss, two earlier pictures with these bytes: In scope — Two earlier pictures with these bytes move no Fail text to a renamed picture
- Near miss, a name taken again: In scope — A name that a capture of other bytes took again keeps the result that develop gives
- Near miss, off the branch: In scope — An earlier read at a head that is not on this branch does not close a renamed picture
- The changed-lines read and the quote filter (R2): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the second reader found 12 then 16 wrong passes in the repair of this design, so the design does not converge; the measured case needs only the closing read
- The Fail carry (R3): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a picture with a counted Fail has a visual issue, so a new read of it is allowed
- The UI-LIBRARY.md hold-back (R8) and the dispute carry (R5): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); same reason as R2; the token cost of the second read stays open on #1495
- The region rule (R4, #1485): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); built after this release

## Repository context

Owners: `.hooks/look_pictures.py` (`Pictures`, `same_picture`, `best_match`, `matched_name`) is the one owner of picture identity. Its callers: `look_ends.ends_of` (the closing read, through `same_picture`), `look_records.earlier_findings` (the earlier points, through `best_match` and `matched_name`). `look_passes`, `look_skipped` and `look_repair` do not call it, so the hold-back, the old-findings split and the repair keep the old identity.
Same cause: a picture is `(file name, route)`, so equal bytes on the same route under a new capture file name get no closing read and no earlier points; the measured round 3 run had the closing rule on develop (`look_ends.Ends.reason`, "new in a closing read") and it did not run because the names changed.
Single source: the identity stays in `look_pictures`; the digest joins the picture there.

## Decisions + authorization

Decision: A picture is the same when its bytes equal and its known route equals, whatever the file name; the old rule (same file name, same known route, or a fallback when a route is unknown) stays.
Decision: Where a record holds two pictures with equal bytes, or a run holds two, the earlier points do not move by bytes, so no Fail text goes to another frame; the closing flag moves no text and does match by bytes.
Decision: The equivalence test is the proof of "no weaker rule": a table of item kinds gives the same counted and not counted sets on renamed files as develop gives on kept names.
Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator ruling of 19 Dec 2026, 10:00Z, under docs/adr/0003; one outcome; no push, no PR.

## Acceptance + steps

- [ ] A picture with equal bytes on the same known route under a new file name is a closing read → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`
- [ ] A renamed picture gives the same counted and not counted items as a kept file name, for each kind of item → `tests/test_look_rename.py::test_a_renamed_picture_gives_the_items_that_a_kept_name_gives`
- [ ] A new file name with changed bytes is an open read → `tests/test_look_rename.py::test_a_new_name_with_changed_bytes_is_an_open_read`
- [ ] Equal bytes on two known routes are not the same picture → `tests/test_look_rename.py::test_equal_bytes_on_two_known_routes_are_not_the_same_picture`
- [ ] Equal bytes with no known route are not the same picture → `tests/test_look_rename.py::test_equal_bytes_with_no_known_route_are_not_the_same_picture`
- [ ] Two earlier pictures with these bytes move no Fail text to a renamed picture → `tests/test_look_rename.py::test_two_earlier_pictures_with_equal_bytes_move_no_fail_text`
- [ ] A name that a capture of other bytes took again keeps the result that develop gives → `tests/test_look_rename.py::test_a_name_that_other_bytes_took_again_keeps_the_develop_result`
- [ ] An earlier read at a head that is not on this branch does not close a renamed picture → `tests/test_look_rename.py::test_an_earlier_read_off_the_branch_does_not_close_a_renamed_picture`
- [ ] Logic: the replay of the measured rounds 2 to 3 on the new code gives the closing and counted numbers → N/A — a private replay of real records outside the repository; the coordinator runs it
- [ ] Regression: a renamed capture of equal bytes no longer gets a full second review that counts new judgement items → `tests/test_look_rename.py::test_a_renamed_picture_on_the_same_route_is_a_closing_read`; fixes `.hooks/look_pictures.py`, `.hooks/look_ends.py`, `.hooks/look_records.py`

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder in this worktree. A red test on develop first, then the fix in `look_pictures`, one commit each; then the equivalence table and the near misses; the focused tests; `check --base origin/develop --shard rest` through the heavy lock. The coordinator runs hook timing, the challenge rounds and the replay.

## Risks + recovery

A wrong "same picture" would drop a new judgement item on a screen that changed. Recovery: the match needs equal bytes and one equal known route, so a changed picture never matches by bytes; the key and the open read of a changed picture are untouched; a revert restores today's identity.

## ux_reference

N/A — no screen changes; `look` is a review command.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the look command is proved by its tests.
Real service: N/A — the change calls no outside service; it changes which earlier read a picture matches.
AI calls: N/A — no new AI call; the reviewer is a fake program in tests.
Retro: Pending

Delivery target: Merge
Delivery: Pending — CI, then the merge into `develop`.
