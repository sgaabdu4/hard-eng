# Old screen items: a measured look item on an untouched picture does not count

Status: Draft

## Outcome + scope

On a picture with the bytes of a clean base capture of the same route and state at the same viewport size, a `look` item of a measured kind does not count when that capture holds the same measured facts for its key and DESIGN.md and UI-LIBRARY.md did not change on the branch. It is listed as not counted, with a line that says why and when it counts again. It is in no debt record and gets no 10% cut, by the owner's decision in `docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md`. A changed picture keeps every item, and `[colour]` keeps counting. Non-goals: no change to `look_skipped.old_findings` or `ui_regress.old_finder` (old capture findings keep their rule), no record for screen faults, no change to the debt record, no new setting, flag or environment variable.
Journeys: N/A — command-line tool change (`look`); no user-facing screen or message journey.

## Sources + coverage

Sources: GitHub issue #1443 with its two comments, read in full; the measured-value key problem in GitHub issue #1519, read in full; the owner decision of 2026-12-17 in `docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md`, read in full; the #1443 part of the update flow plan of 2026-12-17, read in full (the design is reviewed; its #1441 and #1442 parts are out of this plan); the coordinator brief of 2026-12-19, read in full.
Reviewer: Two independent readings covered the plan, tests and built change. The rule reader found a change to the judgement rule and gaps in the shipping guidance. The second rule reading raised the missing base facts and per-image cases. The coordinator accepted the clarifications and owns the next reading, judge cases and final review.
Deliverables: None

- #1443 measured item on an untouched picture: In scope — On an untouched picture, a measured item whose key has the same facts in the base capture leaves its Fail line as not counted
- #1443 changed picture keeps every item: In scope — A measured item on a changed picture still counts
- #1443 code items (`— code:`): In scope — A code-stamped item on an untouched picture with the same base facts does not count
- #1443 earlier measured Fails: In scope — An earlier measured Fail on an untouched picture with the same base facts is not added back
- #1443 base facts differ or are missing: In scope — A measured item whose base facts differ, or that has no facts for its key, still counts
- #1443 `colour` stays out by name: In scope — A `[colour]` item still counts
- #1443 an old measured item also needs DESIGN.md and UI-LIBRARY.md unchanged on the branch: In scope — A measured item counts when DESIGN.md or UI-LIBRARY.md changed on the branch
- #1443 note names both files: In scope — The note to the reviewer names both DESIGN.md and UI-LIBRARY.md
- #1443 printed reason says why and when it counts again: In scope — The not-counted line of an old measured item says why it does not count and when it counts again
- #1519 measured-value key: In scope — A change to measured inputs invalidates the image key even when the printed summary is unchanged.
- #1443 into the old-findings record: Proposal — an old measured item on an untouched picture whose base capture holds the same facts goes in no record and gets no 10% cut; it counts again when the picture, DESIGN.md or UI-LIBRARY.md changes; yes — user, docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md: "pass until that page is next changed". The coordinator applies this per image, so an unchanged width or state can keep passing when another changes.
- #1443 rule review, untouched images: In scope — A clean base capture with equal bytes keeps a `[judgement]` item uncounted. Only an old measured item needs the same route and state.
- #1443 rule review T1: In scope — Recapturing the base alone cannot change a findings verdict at the same head
- #1443 rule review T1b: In scope — Replacing the base capture under the same file name can clear the item at the next commit with unchanged review inputs
- #1443 rule review T2: In scope — Each width or state keeps its own result when another image changes
- #1443 rule review T3: In scope — The decision record excludes `[colour]` and requires the same route, state and viewport size
- #1443 rule review T4: In scope — The shipping rule defines measured kinds and names the branch point for capture distance
- #1443 judgement items when DESIGN.md changed: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); own issue #1445; an untouched `[judgement]` item does not count today even when DESIGN.md changed on the branch (`.hooks/look_ends.py`, `Ends.reason`)
- Owner exception of 2026-12-17, old screen faults on unchanged pages pass until the page changes, in no record and with no 10% cut: In scope — On an untouched picture, a measured item whose key has the same facts in the base capture leaves its Fail line as not counted
- Owner rule "Hard eng is hard": no debt exemption, no weakened check, no accepted rise in hook work, part "no debt exemption": In scope — The debt record code is unchanged, so findings of code gates keep the record and its cut
- Owner rule part "no accepted rise in hook work": In scope — importing `look_ends` does not load `look`

## Repository context

Owners: `.hooks/look_ends.py` (`Ends.reason`, `ends_of`, `untouched`, `without_uncounted`, `UNTOUCHED_NOTE`); `.hooks/look_repair.py` (`finish`, `kept_frames`, the two callers); `.hooks/look_facts.py` (`FACTS`, the facts per kind); `.hooks/look.py` (`design_hash`); `.agents/skills/he-ship/references/look.md` (the full rule), linked from `checks.md`.
Cause: `Ends.reason` returns "counts" for every item of a measured kind before it reads the untouched set (`.hooks/look_ends.py`, first branch of `reason`). So an old item on an untouched picture blocks a pull request that did not change it, and each new read adds such items. Old capture findings already pass when a clean base capture records them (`look_skipped.old_findings`).
Same cause: the stages run in this order in `finish` and in `kept_frames`: `with_code_decisions`, `without_uncounted`, `with_earlier_fails`. A code-stamped item passes `Ends.reason` and counts, and an earlier measured Fail is added back after the filter, so the filter alone does not clear them; both stages are in scope. `look_dispute` uses `drop_parts` only and is not touched. The record cannot hold such an item: the old-findings record holds gate lines that a rescan finds again, and no rescan can find a review item (the planning result in the first comment of #1443).
Single source: `look_pictures.Pictures` owns the current capture and review inputs. `look_ends` owns the clean same-bytes base candidates and the measured exemption. `look_skipped` and `ui_regress` keep their existing capture findings rules. The design hash has one owner, `look.design_hash`. Each kind's facts come from `look_facts.FACTS`.

## Decisions + authorization

Blockers: The coordinator owns the reader of the revised rules, both judge cases and final review. Hook work was measured at `ffec24b4d` with the repaired timing tool: all five entries gave counts head <= base: yes and CPU inside the control band: yes. No hook file changed after that revision.
Handoff: Clarification
Authority: Autonomous — the owner decided on 2026-12-17 that an old screen fault on a page that a pull request did not change passes until that page is next changed (`docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md`); the coordinator brief of 2026-12-19 orders this build.
Decision: the rule is one test in `Ends.reason`: the item's kind is a measured kind other than `colour`, its frame is untouched, the base capture holds a non-empty, equal list of facts for the item's key, and the design files are unchanged. A `weight` or `line` claim also reads the elements that its note names, so those kinds compare the item's element and each element that the note names (`look_facts.claim_keys`, which uses the parse that the claim check uses); a change of any other element does not make the item count.
Decision: the design files are compared by `look.design_hash` on disk and at the branch start, imported inside the function that needs it and asked once per run through `keep("run", ...)`, and only when an item has passed every other test of the rule. DESIGN.md and UI-LIBRARY.md are the two files that `design_hash` reads.
Decision: For measured items, the head side is the capture of these bytes that counts at the head under `capture_current`, nearest to the head when several qualify. A known filename narrows candidates to its route, state and viewport size. The reviewer, claim check and review key use that capture. The base side is the nearest clean capture at or before the branch point with the same bytes, route, state and viewport size. If equally near base captures tie, all must hold the same required facts as the current capture. When the base capture is the only capture that counts at the head, both sides may use it because its clean capture still describes the current picture.
Decision: The review key includes a fingerprint of the selected capture's measurements (#1519). The captures are read once and the fingerprint is computed once per image while the records scope is open. Pre-update keys did not encode the full measurements. The extra encoding and hash now happen once per measured input, since different values can produce the same printed summary. When several captures share the bytes, a freshness check for each candidate and a git distance read for each distinct qualifying older commit resolve the current one. Skip the distance read when a capture is at the head or there is only one qualifying commit.
Decision: an earlier measured Fail that the same rule clears is dropped before `with_earlier_fails` and listed as not counted, once, with the same reason; it is done at the two sites that call `with_earlier_fails`, by one function of `look_ends`.
Decision: the closing prompt asks for every measured item the picture shows. Its earlier-point restriction applies to judgement items.
Decision: the `[colour]` row is proved on `look_ends.ends_of` and `without_uncounted` with real records, not through a reviewer answer, because the answer check refuses a `[colour]` item that names no key, and a colour has none. `colour_facts` is empty today, so the test gives `colour` a fact for the test's length and sees that the item still counts: the exclusion is by name.
Decision: `checks.md` defines untouched images by clean base bytes. A judgement item keeps that rule across routes. The linked `look.md` gives the extra conditions for measured items. The shipping reference uses 35,878 of 36,000 bytes.
Decision: T1. With the head and its inputs unchanged, `look` keeps the findings verdict. It prints the counted item without saying that base facts are missing.
Decision: T1b. If only the base facts are missing, replace the clean base capture once under the same file name at the branch point. Run `look` after the next commit and fix the item if it still counts.
Decision: T2. The coordinator reads “page” per image. A change at one width or in one state does not change the result for an untouched image at another width or in another state.
Decision: T3. Decision record 0005 names the `[colour]` exception, the route, state and viewport size comparison, and the code and reference that own these checks.
Decision: T4. Every kind except `[judgement]` is measured. The nearest eligible base capture is the one nearest to the branch point.
Decision: T5. Use the old base capture's name or a new name if none exists. Keep the head image, compare both records' `sha256` values and rerun `look` after a commit that keeps the head capture current. The first base capture under a new name also cleared the item in the command test.
Decision: the tests of this change go in a new file, `tests/test_look_old_measured.py`, because `tests/test_look_ends.py` is at 792 lines and gains the near-miss rows too.

## Acceptance + steps

1. Commit the regression tests and logic guards before the implementation. Only regression tests must fail by assertion on the pre-fix tree.
2. Implement the measured exemption and earlier Fail filtering in `look_ends.py` and `look_repair.py`.
3. Keep the shipping guidance short and link to the full rule in `.agents/skills/he-ship/references/look.md`.
4. Check exact capture inputs, named comparisons, missing facts, reviewer wording and earlier Fails.
5. Check current and base capture selection, closing instructions and reuse of measurement keys. Keep separate guards for behavior the base already gets right and for new interfaces.

- [x] Regression: On an untouched picture, a measured item whose key has the same facts in the base capture leaves its Fail line as not counted (#1443 Suggestion; [decision record](../../docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md)) → `tests/test_look_old_measured.py::test_a_measured_item_on_an_untouched_picture_with_the_same_base_facts_does_not_count` sees the item under not counted and a clean outcome, after the fix in `.hooks/look_ends.py` and `.hooks/look_repair.py`.
- [x] Regression: The not-counted line of an old measured item says why it does not count and when it counts again → `tests/test_look_old_measured.py::test_the_old_measured_line_says_why_and_when_it_counts_again` reads the printed line exactly, for `.hooks/look_ends.py`.
- [x] Regression: A code-stamped item on an untouched picture with the same base facts does not count → `tests/test_look_old_measured.py::test_a_code_stamped_item_on_an_untouched_picture_with_the_same_base_facts_does_not_count`, for `.hooks/look_ends.py`.
- [x] Regression: An earlier measured Fail on an untouched picture with the same base facts is not added back → `tests/test_look_old_measured.py::test_an_earlier_measured_fail_on_an_untouched_picture_is_not_added_back`, for `.hooks/look_repair.py` and `.hooks/look_ends.py`.
- [x] Logic: A measured item on a changed picture still counts → `tests/test_look_old_measured.py::test_a_measured_item_on_a_changed_picture_still_counts`.
- [x] Logic: A measured item whose base facts differ, or that has no facts for its key, still counts, whichever of the two records sorts first by file name → `tests/test_look_old_measured.py::test_a_measured_item_whose_base_facts_differ_still_counts` (one case each for differing facts and for no base facts, each with the base record first and last).
- [x] Logic: A `[colour]` item still counts, also when `colour` has equal facts in the head and the base, so the exclusion is by name → `tests/test_look_old_measured.py::test_a_colour_item_on_an_untouched_picture_still_counts` (on `look_ends.ends_of` and `without_uncounted`, with `colour` given a fact for the length of the test).
- [x] Regression: Every step reads the facts of the current capture of the frame, never of the first record with its bytes: base centred, head off-centre, equal bytes, base file first and last → `tests/test_look_old_measured.py::test_the_current_capture_of_the_frame_decides_whichever_file_sorts_first`, after the fix in `.hooks/look_pictures.py`, `.hooks/look_records.py`, `.hooks/look.py`, `.hooks/look_critique.py` and `.hooks/look_dispute.py`.
- [x] Logic: An exact capture with missing measurements cannot borrow them → `tests/test_look_old_measured.py::test_a_current_capture_does_not_borrow_missing_inputs`.
- [x] Regression: With a base capture, an earlier branch capture and the current capture of equal bytes, the base capture that qualifies and the current capture of the frame decide, in both directions (the earlier capture equal to the base and the current different counts; the earlier capture different and the current equal to the base does not count) → `tests/test_look_old_measured.py::test_with_three_captures_of_equal_bytes_the_current_capture_decides`, for `.hooks/look_ends.py`.
- [x] Regression: A `weight` or `line` item counts again when an element that its claim names changed, and does not count when an unrelated element changed → `tests/test_look_old_measured.py::test_a_changed_element_counts_only_when_the_claim_names_it`, for `.hooks/look_facts.py` and `.hooks/look_ends.py`.
- [x] Logic: A missing named element keeps the item counted → `tests/test_look_old_measured.py::test_a_named_element_missing_from_the_head_still_counts`.
- [x] Logic: A clean read does not carry over changed measured values of equal bytes where the old code reads the picture again → `tests/test_look_old_measured.py::test_a_later_head_with_changed_facts_is_read_again`.
- [x] Regression: An exempt read is repeated when measured values change without changing the printed summary (#1519, first review ruling 3) → `tests/test_look_old_measured.py::test_a_clean_read_is_not_reused_when_only_hidden_facts_change` for `gap`, `radius` and `line`, after the fix in `.hooks/look_records.py`.
- [x] Logic: A base record with facts for other keys only, a head capture with no facts, a dirty base capture, a later unrelated commit, two widths in one answer, an earlier Fail that the fresh answer repeats, and an earlier Fail after a refused answer (`kept_frames`) each keep the rule exact → `tests/test_look_old_measured.py::test_a_base_record_with_facts_for_other_keys_only_still_counts`, `::test_a_head_capture_with_no_facts_still_counts`, `::test_a_dirty_base_capture_leaves_the_picture_touched`, `::test_a_later_unrelated_commit_keeps_the_item_old`, `::test_two_widths_follow_their_own_base_capture`, `::test_an_earlier_fail_that_the_fresh_answer_repeats_is_listed_once` and `::test_a_refused_answer_keeps_the_frame_of_an_old_earlier_fail`.
- [x] Logic: A measured item counts when DESIGN.md or UI-LIBRARY.md changed on the branch → `tests/test_look_old_measured.py::test_a_measured_item_counts_when_the_design_file_changed` (one case per file).
- [x] Regression: An earlier branch file uses the current capture of equal bytes → `tests/test_look_old_measured.py::test_an_earlier_branch_file_uses_the_current_capture_with_equal_bytes`, for `.hooks/look.py`, `.hooks/look_records.py`, `.hooks/look_pictures.py` and `.hooks/look_ends.py`.
- [x] Logic: A base file uses the current capture of equal bytes → `tests/test_look_old_measured.py::test_a_base_file_reads_the_current_capture_with_equal_bytes`.
- [x] Logic: The nearest capture wins when both carry to the head → `tests/test_look_old_measured.py::test_the_nearest_capture_wins_when_both_carry_to_the_head`.
- [x] Logic: When only the base capture carries, it may be both sides → `tests/test_look_old_measured.py::test_the_only_current_capture_can_also_be_the_base`.
- [x] Regression: The nearest qualifying base capture decides in either filename order → `tests/test_look_old_measured.py::test_the_nearest_base_capture_decides_whichever_file_sorts_first`, for `.hooks/look_pictures.py` and `.hooks/look_ends.py`.
- [x] Logic: Tied base captures must agree on the required facts → `tests/test_look_old_measured.py::test_tied_base_captures_with_conflicting_facts_cannot_clear_an_item`.
- [x] Logic: A different route or state cannot clear a measured item → `tests/test_look_old_measured.py::test_equal_bytes_from_another_route_or_state_cannot_clear_a_measured_item`.
- [x] Logic: A clean base capture with equal bytes keeps a `[judgement]` item uncounted. Only an old measured item needs the same route and state. → `tests/test_look_old_measured.py::test_equal_bytes_on_another_route_clear_only_the_judgement_item` checks both items on one image.
- [x] Logic: Capture commits equally far from a merge stay tied → `tests/test_look_pictures.py::test_captures_at_equal_distances_from_a_merge_stay_tied`.
- [x] Logic: Restoring either design file to the base text keeps the item old → `tests/test_look_old_measured.py::test_restoring_the_base_design_file_keeps_the_item_old`.
- [x] Regression: The closing note agrees with the untouched-picture rule → `tests/test_look_old_measured.py::test_a_closing_read_does_not_contradict_the_untouched_picture_rule`, for `.hooks/look_ends.py`.
- [x] Logic: Carrying several earlier reviews reads each capture once and encodes each picture's measurements once → `tests/test_look_record_reads.py::test_look_carry_reads_captures_once_and_encodes_each_measurement_once`.
- [x] Regression: The note to the reviewer names both DESIGN.md and UI-LIBRARY.md as files that must be unchanged → `tests/test_look_old_measured.py::test_the_untouched_note_names_both_design_files` reads the new UNTOUCHED_NOTE text exactly, for `.hooks/look_ends.py`.
- [x] Regression: The rule text matches the code → `tests/test_look_old_measured.py::test_the_rule_text_names_the_old_measured_item_rule` reads the link and full rule in `.agents/skills/he-ship/references/checks.md` and `.agents/skills/he-ship/references/look.md`.
- [x] Logic: Recapturing the base alone cannot change a findings verdict at the same head → `tests/test_look_old_measured.py::test_recapturing_missing_base_facts_before_or_after_the_first_look`.
- [x] Logic: Replacing the base capture under the same file name can clear the item at the next commit with unchanged review inputs → `tests/test_look_old_measured.py::test_recapturing_missing_base_facts_then_committing_an_unrelated_change` also checks that a second file name leaves the item counted.
- [x] Logic: Each width or state keeps its own result when another image changes → `tests/test_look_old_measured.py::test_two_widths_follow_their_own_base_capture` checks changes to facts, bytes and viewport size.
- [x] Logic: The decision record excludes `[colour]` and requires the same route, state and viewport size → `tests/test_look_old_measured.py::test_a_colour_item_on_an_untouched_picture_still_counts`, `tests/test_look_old_measured.py::test_equal_bytes_from_another_route_or_state_cannot_clear_a_measured_item` and the viewport case above.
- [x] Logic: The shipping rule defines measured kinds and names the branch point for capture distance → `tests/test_look_old_measured.py::test_the_rule_text_names_the_old_measured_item_rule` and `tests/test_look_old_measured.py::test_the_nearest_base_capture_decides_whichever_file_sorts_first`.
- [x] Logic: The shipping reference fits the byte cap and its link resolves → `tests/test_skill_links.py`. Biome also checked the shipping skill.
- [ ] Logic: Rule reader and judge proof → N/A — coordinator runs the Writing Great Skills Reader and one Claude and one Codex `tests/agent_checks.py --judge` case on the changed text before the first independent review, per AGENTS.override.md.
- [x] Logic: The debt record code is unchanged, so findings of code gates keep the record and its cut; old screen faults on unchanged pages are the owner's exception in `docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md` → N/A — a test cannot prove that a file did not change; proof: `git diff --stat origin/develop -- '.hooks/debt*.py'` is empty.
- [x] Logic: importing `look_ends` does not load `look` → `tests/test_look_branch_lazy.py::test_look_ends_does_not_load_look_on_import` (a guard, green before and after; `look_facts` and `ui_measure` already load there through `look_answer`, and `look` is the one module that the change could add). The timing run at `ffec24b4d` passed both the count and CPU checks for all five entries. No hook file changed since. The separate record-count fixture exercises the capture path.

## Baseline + execution

Result: Passed
Evidence: develop df3fa7462 passed CI runs 50477317821 and 50477317819.
Execution: Plan and decision first, then tests, then implementation. Review corrections start with a failing test on the branch. Run focused tests, replay each regression on the parent of the first named source change, check commit order, then run the `rest` shard and quick check. Review, `challenge`, push and the pull request are the coordinator's. The pull request text says "Refs #1443" and "Refs #1519" for the measured-value key change.

## Risks + recovery

- Facts equality may be too strict: a fact row that holds a value that moves with the run (a time or an order) would make an old item count. That direction is safe: the item counts as today. Cheapest check: two clean captures of the same base page, compare `FACTS[kind]` lists for every key (not run here).
- Limit: an old measured item on an untouched picture is not recorded, so it does not shrink by a tenth per PR; it counts again when the picture, its required facts, DESIGN.md or UI-LIBRARY.md changes. This is the owner's decision (`docs/adr/0005-old-screen-faults-pass-until-the-page-changes.md`). The rule names only the two design files. A removed plan Decision, which can expose a fault that it once approved, does not make an old measured item count: the page did not change, so the owner's decision covers it.
- Limit: After a Hard Eng update adds a measured kind, an old item of that kind counts until a base capture holds the new facts. Replacing the old capture at the branch point can help before the first read or, after a finding, from the next commit onward. It cannot change the verdict at the same head. The new capture must have the head's bytes and matching facts. A second file name leaves the old record tied, and all equally near captures must agree.
- Limit: Radius equivalence compares only the recorded `px` field.
- Limit: After the update, a saved review under the old key gets one fresh read if its picture has measurements or rings.
- The coordinator owns the later integrations with #1442 and #1495.
- The full old measured item rule lives in its own reference. `tests/test_skill_links.py` checks the link and byte limits.
- File sizes are enforced by the native checks.

## ux_reference

N/A — no screen changes; these are command-line tool changes, and the exact new printed lines are the reference: (1) `look`, not-counted line of an old measured item (`OLD_MEASURED`): "- not counted: <rule>: <item> (old: the picture is untouched, the base capture has the same measured facts for the key and any elements named by a [weight] or [line] claim, and DESIGN.md and UI-LIBRARY.md are unchanged. [colour] always counts. This item counts again when the picture, those facts, DESIGN.md or UI-LIBRARY.md changes)". (2) `look`, note to the reviewer (`UNTOUCHED_NOTE`): "This change did not touch these images, since a capture of the base branch has the same bytes: <names>. Code does not count a [judgement] item on them. An item of a measured kind other than [colour] does not count when a base capture of the same screen has the same measured value for its key (for a [weight] or [line] item, also for each element its note names) and DESIGN.md and UI-LIBRARY.md did not change; else it counts." (3) The [old measured items reference](../../.agents/skills/he-ship/references/look.md#old-measured-items) owns the full shipping rule.

## Verification

Result: Pending
Evidence: The original 73-file run after the order rebuild passed 1,680 tests with a local Liberation Sans configuration. Five guards passed before the first source change. Three tests require interfaces added by the implementation. The regression rows retain only tests with assertion failures on the pre-fix tree. The equal-bytes test on another route failed on the branch because the judgement item still counted. After the fix it passed with the original reason and the measured Fail intact. Both route and state checks and the revised prompt check passed. The shipping wording test failed on the old sentence. The revised wording and link checks passed 18 tests. Biome checked 452 skill files. Six command cases at one head showed that only a same-name, equal-byte replacement before the first read cleared the item. Two more cases changed only README.md in the next commit. The review inputs stayed equal. The replacement cleared the item and the second file name did not. Fourteen width, colour, route, state and nearest-base cases passed. The wording check first showed all three missing sentences. The revised wording and link checks passed 18 tests.
E2E: N/A — no user journey; `look` is proved by real-git fixture tests that run the command (`tests/test_look_old_measured.py`).
Real service: N/A — no outside service; the reviewer is a stand-in program in the tests, and the change adds no model call.
AI calls: N/A — no new model call; the change removes items from the count by a code comparison of measured facts, and the existing reviewer call changes only its note text.
Retro: The current capture can hold a value absent from the reviewer summary. The carry test keeps the picture and summary equal while changing that value. The capture selection tests check both file orders and an earlier branch capture.

Delivery target: Merge
Delivery: Pending — required remote proof.
