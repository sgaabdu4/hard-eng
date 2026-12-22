# Each look picture keeps the evidence of its own newest read

Status: Complete

## Outcome + scope

`look` holds a picture back only on its own newest read, also when the reads are in several records, and never on a dispute that no longer holds. Its summary line accounts for every picture. Non-goals: a change to `look_dispute.py`, `look_facts.py`, `look_ends.py` or the rule text of `look.md`, a new check, option or dependency.
Journeys: N/A — only the evidence choice of one command changes.

## Sources + coverage

Sources: Issue #1541, read in full; issue #1519, read in full; issue #1531, read in full; issue #1582 and its comment, read in full; issue #1437, read in full; builder brief of batch 45, read in full; coordinator rulings on the report of batch 45, 21 Dec 2026, read in full; review record of round 1 and the coordinator ruling on it, 22 Dec 2026, read in full; review records of rounds 2 and 3 and of the closed check, 22 Dec 2026, read in full.
Reviewer: A second reader read only the sources and the first version of this plan. It found 8 missing items, 5 rows with inexact words and 10 rules with no exact source. Repaired: a stale dispute that a repeated item rests on is now always kept, as the brief says, so rule 2 has one row less and its test changed; rows for the changed Decision line, the read at the third head, the run with all three groups, the proof of #1519 point 2, the owner of the new code, the `CI=true` run, hook cost and the old stops; the #1531 row names each changed test result; rule 3 names the source of each row; the limit on older records names both forms.
Deliverables: None

- #1582 point 1, digest parameter and tie search: In scope — Remove the digest parameter and the tie search from `best_match`
- #1582 point 1, proof; brief part 1, end: In scope — the generated chain comparison against `develop` shows no changed read
- #1582 point 2: In scope — Remove the six repeated route cases from the test and from the fixture
- #1582 point 3: In scope — Remove the four repeated assertions and keep the table
- #1519 point 1, first form; brief part 3: In scope — when a cited line moved or changed, the picture is read in full
- #1519 point 1, form with three heads; brief part 3: In scope — an entry that code cleared from an earlier dispute keeps that dispute and its cites
- Brief part 3, dispute that holds: In scope — A dispute whose cites hold covers the picture as on the base
- #1541; brief part 4: In scope — two pictures with clean reads in two records, passed together with no change, start no read
- #1541, "Each picture keeps the clean evidence of its own earlier record"; brief part 4: In scope — Each entry keeps the passes, disputes and Decision lines of its own record
- Brief part 4, newest read: In scope — For each picture only its newest read decides, as on the base: a newer Fail is never covered by an older clean read
- Coordinator ruling on #1541, 21 Dec 2026, "A different digest at the same head never covers": In scope — A clean read of the same head covers a picture only when its bytes are equal to the bytes that the record read
- #1541, "the fix needs a small move of code to its owner first"; brief limits, "Put the new choice of evidence in `look_passes.py` or move code there first": In scope — Put the new choice of evidence in `look_passes.py`
- Brief, ends for every fix, file size: In scope — No file passes 1,000 lines
- #1437; brief part 5: In scope — sent, covered by an earlier clean read, and not sent because of measured findings add up to the number of pictures
- #1437, "Keep one line and let it account for every picture"; brief, "An existing test expectation never changes to fit new code": In scope — Keep one line; its old words stay equal when code refused no picture
- #1437, "No new check and no new process"; brief, "No hook becomes slower": In scope — No new check and no new process
- Brief, "No check becomes weaker": In scope — Name the tests that prove the old stops still stop
- Brief limits, chains: In scope — Each difference must belong to a named part of this brief
- Brief limits, order: In scope — Do part 3 before part 4
- Brief limits, old records: In scope — The readers of a stored record must accept a record that an older release wrote
- Brief, flow 6 and commands: In scope — static, quick and the rest shard print 5, 7 and 22 `PASS` lines, and the commit order check prints `order: None`
- Brief, flow 6, "Also run each changed test file one time with `CI=true`": In scope — each changed test file passes one time with `CI=true`
- Coordinator ruling, 22 Dec 2026, rule E: In scope — every decision about a picture is taken for one entry of the run (its place in the run), never for a digest
- Coordinator ruling, 22 Dec 2026, rule E, twins: In scope — Two entries with equal bytes each keep their own disputes, passes and carried state
- Coordinator ruling, 22 Dec 2026, closed end (a): In scope — a run at a head never replaces an entry that a finished run at that head read under the same file name with a carried entry
- Coordinator ruling, 22 Dec 2026, closed end (b), final form: in every other case the entry keeps the base form, `carried_from` of that head: In scope — an entry held at its own head has no `carried_from` of that head only when a finished run at that head read that picture under the same file name
- Coordinator ruling, 22 Dec 2026, closed end (c): In scope — a record of the same head covers an entry only when the capture record of that entry is unchanged; each entry whose capture record changed is sent
- Coordinator ruling, 22 Dec 2026, carry lines: In scope — Printed carry lines: one line for each earlier commit
- Coordinator ruling, 22 Dec 2026, rule O: In scope — one function owns that answer and every reader calls it: the send choice, `carried_record`, and each other place
- Coordinator ruling, 22 Dec 2026, rule O, carry: In scope — A record carries as clean only when each of its disputes holds by that one function, with the decisions stored on the dispute
- Coordinator ruling, 22 Dec 2026, proof: In scope — one generated test of runs of 1 to 3 pictures, with every equal-byte pattern, compares each entry with a table written from rules E and O
- Coordinator ruling, 22 Dec 2026, file size: In scope — each file must be under 950 lines on a trial join with `origin/develop`
- Third coordinator ruling, 22 Dec 2026, invariant R: In scope — a rerun at a head that reads no new picture and has no renamed picture changes no later verdict
- Fifth coordinator ruling, 22 Dec 2026, invariant F, which replaces the ruling on a rename at the same head: In scope — in a record that a run writes, each entry has as `file` the name of the picture at the same place in that run
- Sixth coordinator ruling, 22 Dec 2026, invariant K: In scope — A run may leave the record unwritten only when the set of stored `file` names of the record is equal to the set of picture names of this run
- Sixth coordinator ruling, 22 Dec 2026, invariant K, other names: In scope — the run writes the record with the current names, and no model call is added compared with the base for that state
- Sixth coordinator ruling, 22 Dec 2026, invariant K, owner: In scope — One owner function answers "do the stored names equal this run's names"
- Sixth coordinator ruling, 22 Dec 2026, chains: In scope — no chain lets a changed, unread picture pass `ship ready` or `look --dispute`
- Coordinator ruling, 22 Dec 2026, accepted point 1: In scope — a record that K writes gets its names with 0 pictures sent, because K asks for no added call
- Coordinator ruling, 22 Dec 2026, accepted point 2: In scope — the findings record stays when equal pictures swap captures, as on the base
- Coordinator ruling, 22 Dec 2026, accepted point 3: In scope — the field `read_as` holds the name of the read, with `file` as the fallback
- Third coordinator ruling, 22 Dec 2026, value 6: In scope — one more picture read in that state
- Second coordinator ruling, 22 Dec 2026, point 1a: In scope — The held entry is matched by its own file name and its own key
- Second coordinator ruling, 22 Dec 2026, point 1b: In scope — The same holds when the earlier record was written by develop code
- Second coordinator ruling, 22 Dec 2026, point 2: In scope — the entry counts as read by its own head; a pass of this head that the first run gave stays; a dispute at this head may name the picture
- Second coordinator ruling, 22 Dec 2026, point 3: In scope — add one test that a real run never writes the edited form
- Second coordinator ruling, 22 Dec 2026, point 4: In scope — remove the second later head for the 3 pictures
- Second coordinator ruling, 22 Dec 2026, point 6: In scope — move two or more lines out of `tests/test_ui_native_set.py`, so a join has room (990 or fewer)
- Brief, not in this batch, "open the test, run it and record the proof" (#1519 point 2): In scope — open the test, run it and record the proof
- #1531 and brief part 2, all three ends ("a stored entry whose own file name was captured again keeps its stored route, also when another file holds its old bytes", "The four-run case of the issue gives the same result with and without the other file", "A renamed copy still takes the route of its bytes"), stopped because the rule changes six existing test results (Repository context, Stopped part): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026: "the stored route of a recaptured name (#1531) needs its own change; the rule as written changes six existing results (coordinator, 21 Dec)"
- #1519 point 2, "Put the measured facts that code uses to decide claims into the picture key": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "point 2 of #1519 (measured values in the picture key). `tests/test_look_old_measured.py::test_a_clean_read_is_not_reused_when_only_hidden_facts_change` covers it: open the test, run it and record the proof"
- Stated limit 1, a rename with no later `look` run at that head: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: the limit is stated in Risks + recovery, as on the base
- Stated limit 2, `look --dispute` alone after a rename: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 22 Dec 2026: the limit is stated in Risks + recovery, as on the base
- #1582 points 4 and 5 and the three shorter sentences: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "points 4 and 5 of #1582 and the shorter sentences: rule text of `look.md`, which needs reading cases that another open branch holds."

## Repository context

Owners: `.hooks/look_passes.py` (285 lines) takes all new code: which dispute an entry rests on, whether it holds, and the join of several records. `.hooks/look_records.py` (996 lines) gives up `covering_record`, `unambiguous_keys` and `combined`, and `.hooks/look.py` (996 lines) gives up `announce_carry`, `kept_verdict`, `held_from` and `sent_line`, all to `look_passes.py`. `.hooks/look_pictures.py` (618 lines) owns `best_match` and the entry of a design-delta read. `look_dispute.cites_hold` and `look_dispute.explaining` are called, not copied.
Stopped part: With the rule of #1531 as written, six existing results change. `tests/test_look_pictures.py::test_a_recaptured_name_whose_old_bytes_another_route_holds_falls_back` gives `(False, False)`, its expected value is `(True, True)`. Five results of `tests/test_look_rename.py` change too: two of `test_a_default_name_reused_across_routes_keeps_the_develop_recheck`, one of `test_a_rename_after_route_and_byte_reuse_keeps_the_develop_recheck` and two of `test_an_unrelated_name_keeps_its_recheck_when_the_linked_copy_is_moved`. A narrower rule (keep the stored route only while the name's own capture has that route) still changes four of them. The commit ed6a47dee set the first value on purpose.
Same cause: One cause for parts 3 and 4: the evidence of a picture is read from a whole record, not from its own entry. `git log` shows the earlier fixes ed6a47dee (one owner of the picture identity: helped) and a1a9e86b3 (#1495, one matching entry: helped for design-delta reads). Searched `.hooks` for `disputes`, `carried_from` and `held_back`: the other places are the carry beside a fresh read (`combined`), the design-delta read (`_newest_reads`) and ship ready (`carried_record`, which already asks `carries`); the first two are fixed here.
Single source: Whether a dispute holds → `look_passes.dispute_holds`, which calls `look_dispute.cites_hold`; searched `.hooks` for a second byte test of a cite, none found. The passes of an entry → `look_passes.entry_passes`. The three counts of the summary line → one print in `look.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the brief authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

Rule 1, does an entry that covers on the base still cover (part 3)? "Holds" is `look_passes.dispute_holds` (rule O below), which reads only the verdicts `decision` and `disproved`.

| Disputes that clear an item on this entry | Result |
| --- | --- |
| None | As on the base |
| Each holds at this head | As on the base |
| One or more do not hold | This picture is read in full: not held back, no design-delta read. The other pictures of the record as on the base |

Rule 2, which disputes does an entry of a new record keep (part 3)?

| Entry | Disputes kept |
| --- | --- |
| Carried from an earlier record | Each dispute of that record that clears an item on this picture |
| Read by this run; code did not count an item, as new in a closing or design-delta read, that an earlier dispute of the same picture, rule and element cleared | The newest such dispute with its cites, also when it does not hold any more: rule 1 then reads the picture again until a read does not repeat the item |
| All else | As on the base |

Rule 3, which records hold pictures back (part 4)? For each picture the newest record with its key decides, as on the base; a record that did not read the picture covers nothing and hides the older ones. It covers the picture when the entry was read, no Fail names it, it has a counted pass and rule 1 lets it cover.

| Pictures covered together | Result |
| --- | --- |
| By one record of an earlier head | As on the base |
| By a record of this head for another set of pictures | Held back too: in #1541 the third run has "no further change", so the second clean read is of this head. Only an entry with equal bytes and an unchanged capture record. When a finished run at this head read it under the same file name, it stays a read entry of this head with no `carried_from`; else it has `carried_from` of this head, as on the base (coordinator, 22 Dec 2026, closed end (b), final form) |
| By a record of this head for the same set (the same digests with the same counts, so the same record file), when a key changed | As on the base: it covers nothing, so every entry is sent, since the new record takes its place. A findings record of this head stays when equal pictures only took each other's captures, as on the base |
| By several records, not the whole set | Each is held back; the other pictures are read |
| By several records, the whole set, one or more of them clean | No read. Reviewer, session and rule lines come from the clean record that covers the most pictures, the newest on a tie |
| By several records, the whole set, none of them clean | As on the base: the one record that covers the most pictures holds back, the other pictures are read. No clean record can give the verdict (`test_a_findings_record_never_covers_the_whole_set`) |

Rule E, which stored entry speaks for an entry of the run? Only entries with its bytes are asked, one record at a time, newest first. The first record with a speaking entry under the key of this entry decides.

| Stored entries with its bytes in the record | Speak for it |
| --- | --- |
| One or more under its own file name | These |
| None under its own name, some under a name that no other equal-byte entry of the run has (a rename) | These |
| Only under names of other entries of the run | None in this record. When no record of the branch has a speaking entry, it is a new copy and these speak, as on the base |
| A speaking entry that a run of this head read under another key | The capture record changed: the entry is sent |

When several entries of one record speak, nothing tells them apart, so each of them must qualify. The first entry of the run takes the state of the first, the second of the second.

Rule O, does a dispute hold at a head? `look_passes.dispute_holds` answers it with `look_dispute.cites_hold` and the Decision lines stored on the dispute, or those of its record when it stores none. The send choice, the design-delta read and `carried_record` ask it.

Record form: a dispute that a record carries gains `places` (the places of its pictures in the record, from 1), `carried_from` (the head of its record) and `decisions` (the Decision lines of its record). An older release ignores these fields. A dispute without them is read by frame name, as now. An entry whose picture got a new name at the same head gains `read_as`, the name of its read: `file` finds the capture record, and `read_as` finds the earlier reads.

## Acceptance + steps

- [x] Logic: Remove the digest parameter and the tie search from `best_match` (#1582, point 1) → `tests/test_look_pictures.py::test_owners_give_each_picture_its_fixed_entry_in_every_order` and `tests/test_look_ties.py::test_a_picture_with_its_name_or_bytes_twice_gets_the_read_that_develop_gives`
- [x] Logic: Remove the six repeated route cases from the test and from the fixture (#1582, point 2). The `beside` cases with the same inputs and rows stay → `tests/test_look_ties.py::test_a_picture_with_its_name_or_bytes_twice_gets_the_read_that_develop_gives`
- [x] Logic: Remove the four repeated assertions and keep the table (#1582, point 3). The rows `one-tablet`, `record-twice`, `two-routes` and `one-name-twice-in-run` still prove them → `tests/test_look_pictures.py::test_owners_give_each_picture_its_fixed_entry_in_every_order`
- [x] Logic: After part 1 the generated chain comparison against `develop` shows no changed read (brief, part 1) → N/A — a comparison of two trees has no place in the suite; the batch folder keeps the script and both outputs.
- [x] Logic: Do part 3 before part 4 (brief, limits) → N/A — the commit order on the branch shows it.
- [x] Regression: a stale dispute covers its picture (#1519, point 1) → `tests/test_look_evidence.py::test_a_dispute_covers_its_picture_only_while_its_cited_lines_hold`; fixed files `.hooks/look_passes.py` and `.hooks/look_records.py`. The fix also adds one condition to look_pictures.py, a file that the removal of part 1 changed before this test
- [x] Regression: pictures with clean reads in several records are read again (#1541) → `tests/test_look_evidence.py::test_pictures_with_clean_reads_in_separate_records_start_no_read_together`; fixed file `.hooks/look.py`. The fix also changes the two files of the row above
- [x] Regression: a finding in one capture record refuses an equal picture whose own capture record has none (#1541; coordinator, 22 Dec 2026, rule E) → `tests/test_look_entries.py::test_the_findings_of_one_capture_do_not_refuse_its_equal_picture`; fixed file `.hooks/look_skipped.py`. The fix also changes files that the two rows above name
- [x] Logic: when a cited line moved or changed, the picture is read in full (brief, part 3). Forms: moved source line, changed source line, moved Decision line, changed Decision line, two pictures, a record with no `passes`, a design change → `tests/test_look_evidence.py::test_a_dispute_covers_its_picture_only_while_its_cited_lines_hold`, `tests/test_look_evidence.py::test_a_moved_or_changed_decision_line_covers_nothing`, `tests/test_look_evidence.py::test_a_stale_dispute_uncovers_only_the_picture_that_it_names`, `tests/test_look_evidence.py::test_a_stale_dispute_of_a_record_from_before_the_passes_field_covers_nothing` and `tests/test_look_evidence.py::test_a_stale_dispute_gives_a_full_read_after_a_design_change`
- [x] Logic: an entry that code cleared from an earlier dispute keeps that dispute and its cites (brief, part 3). In the form with three heads the picture is then read in full at the third head. Forms: verdict `decision` and `disproved`, a dispute that is stale at the repeat, a renamed picture, and a picture carried beside a fresh read → `tests/test_look_evidence.py::test_an_item_that_code_clears_after_a_dispute_keeps_the_dispute_and_its_cites`, `tests/test_look_evidence.py::test_a_picture_carried_beside_a_fresh_read_keeps_its_dispute`, `tests/test_look_evidence.py::test_a_repeated_item_after_a_stale_dispute_covers_no_later_head`, `tests/test_look_evidence.py::test_a_repeated_item_on_a_renamed_picture_keeps_the_dispute` and `tests/test_look_evidence.py::test_a_clean_read_with_no_repeated_item_rests_on_no_dispute`
- [x] Logic: A dispute whose cites hold covers the picture as on the base (brief, part 3) → `tests/test_look_evidence.py::test_a_dispute_covers_its_picture_only_while_its_cited_lines_hold` and `tests/test_look_ends.py::test_a_rerun_that_holds_back_a_disputed_image_keeps_the_dispute`
- [x] Logic: two pictures with clean reads in two records, passed together with no change, start no read (brief, part 4) → `tests/test_look_evidence.py::test_pictures_with_clean_reads_in_separate_records_start_no_read_together`, `tests/test_look_evidence.py::test_a_new_picture_beside_two_records_is_the_only_one_read` and `tests/test_look_evidence.py::test_a_clean_record_gives_the_verdict_beside_a_findings_record`
- [x] Logic: A clean read of the same head covers a picture only when its bytes are equal to the bytes that the record read (coordinator, 21 Dec 2026) → `tests/test_look_evidence.py::test_pictures_with_clean_reads_in_separate_records_start_no_read_together` and `tests/test_look_evidence.py::test_other_bytes_at_the_same_head_are_read`
- [x] Logic: Each entry keeps the passes, disputes and Decision lines of its own record (brief, part 4) → `tests/test_look_evidence.py::test_joined_records_keep_the_evidence_of_each_entry` and `tests/test_look_evidence.py::test_the_equal_tree_notice_names_each_record_that_holds_a_picture_back`
- [x] Logic: For each picture only its newest read decides, as on the base: a newer Fail is never covered by an older clean read (brief, part 4) → `tests/test_look_evidence.py::test_a_newer_fail_is_not_covered_by_an_older_clean_read_in_another_record`, `tests/test_look_evidence.py::test_findings_records_alone_never_cover_the_whole_set`, `tests/test_look_evidence.py::test_the_same_set_at_the_same_head_is_read_again_after_one_key_changed` and `tests/test_look_findings_cover.py::test_an_older_record_never_covers_an_image_that_a_newer_record_failed`
- [x] Logic: sent, covered by an earlier clean read, and not sent because of measured findings add up to the number of pictures (brief, part 5), in a run that has all three groups (#1437) and with two files of equal bytes → `tests/test_look_not_done.py::test_the_summary_line_accounts_for_every_picture`
- [x] Logic: Keep one line; its old words stay equal when code refused no picture (#1437) → `tests/test_look_not_done.py::test_a_look_run_prints_how_many_pictures_it_held_back_and_sent`
- [x] Logic: Chains of one to three pictures and two to four runs, with each result, same or changed bytes and one or two capture files, compare base and head. Each difference must belong to a named part of this brief (brief, limits) → N/A — a comparison of two trees has no place in the suite; the batch folder keeps the script and both outputs.
- [x] Logic: The readers of a stored record must accept a record that an older release wrote (brief, limits) → `tests/test_look_evidence.py::test_a_dispute_carried_by_an_older_release_is_read_by_its_frame` and `tests/test_look_full_read.py::test_an_old_format_record_counts_as_one_read`
- [x] Logic: No file passes 1,000 lines (brief, file size) → N/A — the static check has the limit.
- [x] Logic: Put the new choice of evidence in `look_passes.py` (brief, limits) → N/A — the diff shows the place.
- [x] Logic: No new check and no new process (#1437); added work runs only for a record that holds a dispute, an item that code cleared as new, or several records (brief, hook cost) → N/A — the pre-push check of a branch with a screen change reaches the changed code on two paths: `push_text.py` to `local_ui_proof.py` to `look_records.record_files`, which calls `carried_record` for a record of an earlier head, and `plan_order.py` to `look_records.failing_images`. There each stored dispute is asked one time by itself, with its own cites as before, and no new process starts for a record with no dispute; the coordinator runs the hook work measure.
- [x] Logic: Name the tests that prove the old stops still stop (brief, no weaker check) → `tests/test_look_findings_cover.py::test_a_findings_record_never_covers_the_whole_set`, `tests/test_look_findings_cover.py::test_an_older_record_never_covers_an_image_that_a_newer_record_did_not_read` and `tests/test_look_full_read.py::test_a_pass_at_the_branch_point_does_not_hold_an_image_back`
- [x] Logic: every decision about a picture is taken for one entry of the run (its place in the run), never for a digest (coordinator, 22 Dec 2026, rule E) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head` and `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_beside_a_new_picture`
- [x] Logic: Two entries with equal bytes each keep their own disputes, passes and carried state (coordinator, 22 Dec 2026, rule E) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head`, `tests/test_look_entries.py::test_a_redrawn_picture_does_not_take_the_dispute_of_its_equal_picture`, `tests/test_look_entries.py::test_each_equal_picture_keeps_its_own_items_that_did_not_count` and `tests/test_look_entries.py::test_the_findings_of_one_capture_do_not_refuse_its_equal_picture`
- [x] Logic: a run at a head never replaces an entry that a finished run at that head read under the same file name with a carried entry (coordinator, 22 Dec 2026) → `tests/test_look_entries.py::test_a_rerun_at_the_same_head_keeps_no_carried_entry_of_that_head`
- [x] Logic: an entry held at its own head has no `carried_from` of that head only when a finished run at that head read that picture under the same file name (coordinator, 22 Dec 2026, closed end (b), final form). After a rename and a run at that head the entry still has `carried_from` → `tests/test_look_kept_names.py::test_a_renamed_picture_beside_a_new_one_is_carried_from_its_own_head`, `tests/test_look_not_done.py::test_a_rerun_that_holds_a_picture_changes_no_later_verdict`, `tests/test_look_entries.py::test_a_rerun_at_the_same_head_keeps_no_carried_entry_of_that_head` and `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_beside_a_new_picture`
- [x] Logic: a record of the same head covers an entry only when the capture record of that entry is unchanged; each entry whose capture record changed is sent (coordinator, 22 Dec 2026) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_beside_a_new_picture`, `tests/test_look_entries.py::test_a_capture_that_changes_back_at_the_same_head_is_sent` and `tests/test_look_entries.py::test_two_equal_pictures_that_swap_their_captures_are_both_sent`
- [x] Logic: Printed carry lines: one line for each earlier commit (coordinator, 22 Dec 2026) → `tests/test_look_entries.py::test_two_records_of_one_commit_print_one_carry_line`
- [x] Logic: one function owns that answer and every reader calls it: the send choice, `carried_record`, and each other place (coordinator, 22 Dec 2026, rule O) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head`
- [x] Logic: A record carries as clean only when each of its disputes holds by that one function, with the decisions stored on the dispute (coordinator, 22 Dec 2026, rule O) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head`
- [x] Logic: one generated test of runs of 1 to 3 pictures, with every equal-byte pattern, compares each entry with a table written from rules E and O (coordinator, 22 Dec 2026) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head`
- [x] Logic: each file must be under 950 lines on a trial join with `origin/develop` (coordinator, 22 Dec 2026) → N/A — count the lines of the joined tree with `git merge-tree`.
- [x] Logic: The held entry is matched by its own file name and its own key (coordinator, 22 Dec 2026, point 1a): with the keys as they were or swapped, and with the key of the first or the second entry changed → `tests/test_look_entries.py::test_of_two_equal_pictures_only_the_one_whose_key_changed_is_sent`, `tests/test_look_entries.py::test_two_equal_pictures_that_swap_their_captures_are_both_sent` and `tests/test_look_old_measured.py::test_equal_bytes_with_distinct_keys_preserve_the_verdict_and_reread_changes`
- [x] Logic: The same holds when the earlier record was written by develop code (coordinator, 22 Dec 2026, point 1b) → `tests/test_look_entries.py::test_of_two_equal_pictures_only_the_one_whose_key_changed_is_sent`
- [x] Logic: the entry counts as read by its own head; a pass of this head that the first run gave stays; a dispute at this head may name the picture (coordinator, 22 Dec 2026, point 2) → `tests/test_look_entries.py::test_a_picture_held_at_its_own_head_keeps_the_pass_of_its_read`, `tests/test_look_entries.py::test_a_picture_held_at_its_own_head_is_an_entry_of_that_head`, `tests/test_look_entries.py::test_a_dispute_at_a_head_can_name_a_picture_held_from_its_first_run` and `tests/test_look_entries.py::test_a_picture_held_at_its_own_head_names_each_head_that_read_or_carried_it`
- [x] Logic: add one test that a real run never writes the edited form (coordinator, 22 Dec 2026, point 3) → `tests/test_look_findings_cover.py::test_a_run_with_findings_gives_a_pass_to_each_picture_that_no_fail_names` and `tests/test_look_findings_cover.py::test_a_run_never_writes_an_item_that_names_two_pictures`
- [x] Logic: remove the second later head for the 3 pictures (coordinator, 22 Dec 2026, point 4) → `tests/test_look_entries.py::test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head`
- [x] Logic: move two or more lines out of `tests/test_ui_native_set.py`, so a join has room (990 or fewer) (coordinator, 22 Dec 2026, point 6) → N/A — count the lines of the joined tree.
- [x] Logic: a rerun at a head that reads no new picture and has no renamed picture changes no later verdict (coordinator, 22 Dec 2026, invariant R) → `tests/test_look_not_done.py::test_a_rerun_that_holds_a_picture_changes_no_later_verdict`, `tests/test_look_entries.py::test_a_rerun_after_a_disproved_dispute_changes_no_later_verdict`, `tests/test_look_entries.py::test_a_later_fail_asks_the_same_recheck_with_and_without_a_rerun` and `tests/test_look_entries.py::test_a_picture_held_at_its_own_head_is_known_by_its_own_file_name`
- [x] Logic: in a record that a run writes, each entry has as `file` the name of the picture at the same place in that run (coordinator, 22 Dec 2026, invariant F). So a later head checks the capture record of each picture → `tests/test_look_record_files.py::test_each_record_names_the_pictures_of_its_own_run`, `tests/test_look_record_files.py::test_ship_ready_checks_the_capture_record_of_each_picture_of_the_run` and `tests/test_look_record_files.py::test_a_dispute_at_a_later_head_finds_the_record_only_while_each_picture_is_unchanged`
- [x] Logic: A run may leave the record unwritten only when the set of stored `file` names of the record is equal to the set of picture names of this run (coordinator, 22 Dec 2026, invariant K) → `tests/test_look_kept_names.py::test_a_run_that_keeps_the_verdict_after_a_rename_saves_only_the_new_names`, `tests/test_look_kept_names.py::test_a_run_with_the_stored_names_leaves_the_record_as_it_is` and `tests/test_look_record_files.py::test_each_record_names_the_pictures_of_its_own_run`
- [x] Logic: If the names differ, the run writes the record with the current names, and no model call is added compared with the base for that state (coordinator, 22 Dec 2026, invariant K). The verdict and each read stay, also for a findings record and for a run that ends not done → `tests/test_look_kept_names.py::test_a_run_that_keeps_the_verdict_after_a_rename_saves_only_the_new_names`, `tests/test_look_kept_names.py::test_names_that_move_along_equal_pictures_ask_no_second_verdict_of_a_findings_head`, `tests/test_look_kept_names.py::test_equal_pictures_that_swap_captures_ask_no_second_verdict_of_a_findings_head`, `tests/test_look_kept_names.py::test_a_rename_in_another_order_keeps_the_dispute_and_the_item_of_each_picture`, `tests/test_look_kept_names.py::test_a_dispute_at_the_head_of_a_rename_names_the_renamed_picture` and `tests/test_look_kept_names.py::test_a_new_item_on_a_renamed_picture_counts_at_a_later_head`
- [x] Logic: One owner function answers "do the stored names equal this run's names" (coordinator, 22 Dec 2026, invariant K): `look_passes.same_names` → `tests/test_look_kept_names.py::test_a_run_that_keeps_the_verdict_after_a_rename_saves_only_the_new_names`
- [x] Logic: no chain lets a changed, unread picture pass `ship ready` or `look --dispute` (coordinator, 22 Dec 2026), after a rename and a run at the same head, with one key or a key for each picture → `tests/test_look_kept_names.py::test_ship_ready_after_a_rename_and_a_rerun_checks_the_renamed_picture`, `tests/test_look_kept_names.py::test_a_dispute_after_a_rename_and_a_rerun_checks_the_renamed_picture` and `tests/test_look_kept_names.py::test_after_a_rename_and_a_run_no_changed_picture_passes_unread`
- [x] Logic: a record that K writes gets its names with 0 pictures sent, because K asks for no added call (coordinator, 22 Dec 2026). The base sent 3 and 2 pictures in the two forms of the review → `tests/test_look_kept_names.py::test_a_run_that_keeps_the_verdict_after_a_rename_saves_only_the_new_names`
- [x] Logic: the findings record stays when equal pictures swap captures, as on the base (coordinator, 22 Dec 2026) → `tests/test_look_kept_names.py::test_equal_pictures_that_swap_captures_ask_no_second_verdict_of_a_findings_head` and `tests/test_look_kept_names.py::test_names_that_move_along_equal_pictures_ask_no_second_verdict_of_a_findings_head`
- [x] Logic: the field `read_as` holds the name of the read, with `file` as the fallback (coordinator, 22 Dec 2026) → `tests/test_look_kept_names.py::test_a_new_item_on_a_renamed_picture_counts_at_a_later_head` and `tests/test_look_kept_names.py::test_a_renamed_picture_beside_a_new_one_is_carried_from_its_own_head`
- [x] Logic: one more picture read in that state (coordinator, 22 Dec 2026, value 6) → `tests/test_look_not_done.py::test_a_rerun_after_a_not_done_run_reads_a_picture_carried_from_an_older_head`
- [x] Logic: open the test, run it and record the proof (#1519, point 2; brief) → `tests/test_look_old_measured.py::test_a_clean_read_is_not_reused_when_only_hidden_facts_change`
- [x] Logic: static, quick and the rest shard print 5, 7 and 22 `PASS` lines, and the commit order check prints `order: None` (brief, flow) → N/A — run each command and read its exit code.
- [x] Logic: each changed test file passes one time with `CI=true` (brief, flow) → N/A — one pytest run of these files with its log in the batch folder.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick --plan-stage Draft` exited 0 on clean `aa1445486`; the check found no changed package and ran the secret scan only. On the same tree the tests of the picture identity gave 193 passed. The draft tests of parts 3 and 4 gave 24 failed and 3 passed. The base output of the generated chains was saved before the first code commit.
Execution: One builder, in this order: part 1, part 3, part 4, part 5, each with its red test first. The coordinator runs the hook work measure, `challenge` and delivery.

## Risks + recovery

A picture that is held back in error hides a fault from the reviewer. The chain comparison names each picture that the head reads less than the base, with the record that covers it. A stale dispute costs one more read of its picture. Revert the fix commit of a part to restore the base choice; records written before the revert stay readable.
Cost: a run that is not done can carry a picture from an older head. The rerun at that head reads this picture one more time; develop held it only when its old frame name was equal to a frame that the run kept.
Changed develop expectation: `tests/test_look_old_measured.py::test_equal_bytes_with_distinct_keys_preserve_the_verdict_and_reread_changes`, case `changed-key`: sent 2 of 2 is now sent 1 of 2, held back 1. Cause: rule E. This is the only develop expectation that changes.
Stated limits (Coordinator ruling, 22 Dec 2026): after a rename with no later `look` run at that head, the record keeps the earlier name; when an equal picture is in the record, a later head takes the capture record of that picture, so a change of the renamed picture can pass unread, as on the base. `look --dispute` alone after a rename keeps the names of its record, as on the base. After a rerun with a new picture that has a Fail, a later run of only held pictures finds no clean record, so it reads them again, as on the base (part 4). Two pictures with one file name, equal bytes and equal keys cannot be told apart, so both are read when one of them does not qualify. A picture whose bytes occur twice gets no design-delta read, as on the base (`tests/test_look_ties.py`). A record that an older release wrote holds no dispute for a picture carried beside a fresh read, nor for an item that code cleared as new, so such an entry covers as on the base. While the reviewer repeats an item whose dispute is stale, each new head reads that picture again. After a stale dispute the full read is a closing read, so a repeated `[judgement]` item is not counted there (`Ends.reason` in `look_ends.py`, which another batch owns).

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Runs on `6b97ade82`, the last code commit. Static, quick and the rest shard exited 0 with 5, 7 and 22 `PASS` lines (`r12-gate--static.log`, `r12-gate--quick.log`, `r12-gate--shardrest.log`). The 12 changed test files with `CI=true`: 72, 290, 145 and 94 passed (`r12-chg-1.log` to `r12-chg-4.log`). The 80 test files of the look readers: 2,195 passed (`r12-set.log`). The replay of the three `Regression:` tests on the tree before each fix: 3 candidates, 3 red, 0 bad, `order: None` (`red-r12.log`). The two test files of invariants F and K: 136 passed; on `485eaab9c`, before invariant K, 75 failed and 61 passed (`r12-kept-fin.log`, `r12-kept-head.log`). 240 generated chains with a rename and an equal picture, seed 52: 2,358 later changes of a picture. `ship ready` passed 0 of them unread, and the dispute lookup 0; develop `aa1445486` passed 24 and 38 (`r11-probe/`). In the older chain sets, seeds 47 and 49, each history with no rename before the rerun equals `485eaab9c`; there the first difference of each history from develop belongs to a named rule of this plan.
Hook work, measured on the final head: on `6b97ade82` against its merge-base `aa1445486`, after the closed check (`hook-timing-b45.log`). For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Imports, process starts and Git starts are equal on both sides: stop 341, 42 and 37; pre-push 2,008, 80 and 63; session 146, 5 and 4; guard 25, 0 and 0.
Review: Three rounds by a reviewer of another model family, then a closed check by the same family. Round 1 had 3 blocking points and 2 smaller ones, round 2 had 1 blocking point and round 3 had 1. The closed check of 22 Dec 2026 on `6b97ade82` is clean, with 0 blocking points (`review-6b97.txt`). The records of rounds 2 and 3 show by a run on develop that this branch made those two faults.
Not checked: the whole test suite on one machine, macOS and a run with a real reviewer model.
E2E: N/A — no user journey changes.
Real service: N/A — the change reads and writes local look records only and calls no outside service.
AI calls: N/A — no model call is added; the change removes needless design reads.
Retro: Escaped bugs of `look` on the base branch: each has a regression test at the unit that failed (`tests/test_look_evidence.py`, `tests/test_look_not_done.py`, `tests/test_look_entries.py`), red before its fix. Review corrections of this branch: evidence was chosen by the digest of a picture, so equal pictures shared it → the generated table of `tests/test_look_entries.py` decides each entry by its place. A record kept a file name that was not of its run → `tests/test_look_record_files.py`. A run that wrote nothing kept the name of a file that is gone, and a skip in the test hid it → the skip is removed, and `tests/test_look_kept_names.py` asks each rename at each end of a run. Failed checks: a new test loaded a type that the tree before the fix does not have, so its replay gave a load error → the test loads the type where it uses it. A temporary folder name that held the word "look" failed one path test → the run used another name. No new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
