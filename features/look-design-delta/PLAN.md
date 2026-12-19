# A design change gives an equal picture a design-delta read

Status: Draft

## Outcome + scope

When a design document changed since a counted read on this branch, a picture whose own inputs equal that read gets a design-delta read, not a full read. The reviewer gets the added and changed design lines, and a new item counts only when it quotes one of them. A change that only removes lines gives no read to a picture with a clean counted read. A picture with any changed own input gets the read that develop gives.

Non-goals: the Fail carry, the rename rule (its own branch), the region rule of #1485, the reverse case of #1445, and the key that ignores changed measured values (#1519).
Journeys: N/A — `look` is a command-line review step; no screen or message flow changes.

## Sources + coverage

Sources: issue #1495 with its comments, read in full; the coordinator brief of 19 Dec 2026 for this branch, read in full; the second reader reports of rounds 1 and 2 on the first design and the coordinator ruling on round 2, read in full.
Reviewer: Not run yet — the coordinator starts the second reader at this plan commit; its list goes here before Ready.
Deliverables: None

- Design-delta read after an added DESIGN.md line: In scope — After a clean round, one added DESIGN.md line gives each equal picture a design-delta read
- Quote check in code: In scope — an item that quotes the added line counts, and an item that quotes an old line is listed as not counted with its reason
- UI-LIBRARY.md change: In scope — One added UI-LIBRARY.md line gives the same design-delta read
- Reworded line: In scope — A reworded line counts a quote of its new wording and not a quote of its old wording
- Quote across an old and an added line: In scope — A quote that spans an old line and an added line counts
- Quote in the opening words of a Fail line: In scope — A quote in the opening words of a Fail line counts for the items of that line only
- Lines removed only: In scope — When lines are only removed, a picture with a clean counted read gets no read
- Near miss, changed bytes: In scope — A picture with changed bytes gets the develop read
- Near miss, changed ring: In scope — A picture with a changed ring gets the develop read
- Near miss, changed measured value with the same printed summary: In scope — A picture with a changed measured value and the same printed summary gets the develop read
- Near miss, changed plan Decision line: In scope — A picture whose screen has a changed plan Decision line gets the develop read
- Near miss, changed judged rule line: In scope — A picture with a changed judged rule line gets the develop read
- Near miss, never read on this branch: In scope — A picture with no read on this branch gets the develop read
- Near miss, earlier read off the branch: In scope — A picture whose earlier read is at a head that is not on this branch gets the develop read
- Earlier findings read: In scope — After a findings read, an open point that the delta read reports again counts
- Settled dispute: In scope — After a settled dispute, the same item in a delta read stays not counted
- Two design changes in sequence: In scope — A second design change gives a delta read of its own lines only
- Mixed run: In scope — In one reviewer call, a changed picture gets the full read and an equal picture the delta read
- Measured items: In scope — An item of a measured kind and an item under a reviewer-measured rule count in a delta read
- Generated sweep against develop: In scope — The generated sweep of chains against develop shows only differences of the closed list
- Rule text: In scope — The ship rule text names the design-delta read in a linked reference
- No gate, setting, flag or variable change; no option to skip a read; no new model call: In scope — The generated sweep of chains against develop shows only differences of the closed list
- No hook slower: Proposal — coordinator measures hook timing; the builder states the module sets and file opens; yes — client (coordinator), brief of 19 Dec 2026, "Leave the plan at Status: Ready with every row true and ticked except the rows that are mine"

## Repository context

Owners: `.hooks/look_records.py` `image_keys` owns the picture key; `.hooks/look_pictures.py` owns picture identity and how a stored entry matches a new picture, so it decides which earlier read a picture has and stamps the entry fields that this match reads. `.hooks/look_ends.py` `Ends.reason` owns which item counts; the delta rule joins it there, so `drop_parts`, `not_counted`, `block_lines` and the retry of an unfinished run (`look_repair.kept_frames`) apply unchanged. `look.py` `look_command` and `review` pass the result through.
Same cause: the design digest is one part of every key (`image_keys`), so any design edit changes every key. #1445 is the reverse case and stays out. The first design of this fix (a Fail carry and a second store of verdicts) did not converge in two reader rounds; this plan carries no Fail and adds no store.
Single source: the quote form is `look_answer.QUOTE`, `CITE_MIN` and `_folded`, reused, not copied. The design text is `look._raw_design_sections`, reused for both sides of the diff. The earlier read is found through `look_records.branch_records` and the branch point filter of `look_ends.read_pictures`, moved into one helper that both use.

## Decisions + authorization

Decision: The earlier read of a picture is the newest entry with its bytes in a clean or findings record on this branch after the branch point. Only that entry decides; an older one never does.
Decision: Own inputs are equal when `image_keys` computed with the design digest of that record gives the stored key, the design committed at that record's head hashes to its stored design digest, the stored entry is the same picture by `same_picture`, the run holds those bytes once, and the stored measured fingerprint equals the current one.
Decision: The measured fingerprint is a new field `measured` on each entry that a run reads: the SHA-256 of the full measured values of its capture record, empty when it has none. The key holds only the printed measured text, which shows no value for six of the nine measured kinds, so a key alone cannot show a changed value. An entry without the field (written by develop) never matches, so it gets the develop read.
Decision: The delta lines are the new side of a line diff of each design document: inserted and replaced lines, blank lines left out. A moved line counts as added.
Decision: A quote counts when it holds at least `CITE_MIN` characters and occurs in the current design text at a place that overlaps an added or changed line. A quote may sit in the item's own part or in the opening words of its own Fail line.
Decision: In a run where every sent picture gets a delta read, the prompt holds the delta lines and not the full DESIGN.md text. In a mixed run, the prompt holds the full DESIGN.md text as on develop and, for the delta pictures, their own lines; each picture's quote is checked against its own lines. One reviewer call in both cases.
Decision: When the design change only removes lines, the picture is matched with its stored key, so a clean counted read holds it back as when the design did not change. A findings read still gets the develop read. A held-back entry and the record get the current key and design digest, so a rerun at the head and the ship check accept them.
Decision: `look --all` gives every picture the develop read.
Decision: The closed list of allowed differences between this branch and develop, written before the first sweep run. (1) A picture that develop sends for a full read gets a design-delta read: its prompt has the delta lines and the delta note in place of the closing note, and a run of only such pictures leaves out the full DESIGN.md text. (2) In such a read, a new `[judgement]` item that develop lists as "new in a closing read" either counts, when it quotes an added or changed line, or is listed as not counted with the delta reason; the outcome, the Fail lines and the passes of that run differ only as these items decide. (3) When lines are only removed, a picture with a clean counted read is held back where develop sends it; its entry and record carry the current key and design digest, and the run prints the held-back count. (4) The look notices: the delta notice line, and the "reviewed again" count without the delta pictures. (5) Each entry that a run reads holds the `measured` field. Any other difference is a fault.
Limits: A design document that was not committed when the earlier read ran cannot be read back, so that picture gets the develop read.
Limits: A measured value that changes between two captures at the same commit with equal bytes is not seen, as on develop with no design change (#1519).
Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator brief of 19 Dec 2026 for #1495, under docs/adr/0003; one outcome; no push, no PR.

## Acceptance + steps

- [ ] Regression: After a clean round, one added DESIGN.md line gives each equal picture a design-delta read; an item that quotes the added line counts, and an item that quotes an old line is listed as not counted with its reason → `tests/test_look_design_delta.py::test_an_added_design_line_counts_only_an_item_that_quotes_it`, fixed in `.hooks/look.py`, `.hooks/look_ends.py` and `.hooks/look_pictures.py`
- [ ] Logic: One added UI-LIBRARY.md line gives the same design-delta read → `tests/test_look_design_delta.py::test_an_added_library_line_gives_a_delta_read`
- [ ] Logic: A reworded line counts a quote of its new wording and not a quote of its old wording → `tests/test_look_design_delta.py::test_a_reworded_line_counts_its_new_wording_only`
- [ ] Logic: A quote that spans an old line and an added line counts → `tests/test_look_design_delta.py::test_a_quote_across_an_old_and_an_added_line_counts`
- [ ] Logic: A quote in the opening words of a Fail line counts for the items of that line only → `tests/test_look_design_delta.py::test_an_opening_quote_counts_for_its_own_line_only`
- [ ] Logic: When lines are only removed, a picture with a clean counted read gets no read; the record carries the current key and design, a rerun at the head keeps it and the ship check accepts it → `tests/test_look_design_delta.py::test_removed_lines_only_give_no_read`
- [ ] Logic: A picture with changed bytes gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[bytes]`
- [ ] Logic: A picture with a changed ring gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[ring]`
- [ ] Logic: A picture with a changed measured value and the same printed summary gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[measured]`
- [ ] Logic: A picture whose screen has a changed plan Decision line gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[decision]`
- [ ] Logic: A picture with a changed judged rule line gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[rules]`
- [ ] Logic: A picture with no read on this branch gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[unread]`
- [ ] Logic: A picture whose earlier read is at a head that is not on this branch gets the develop read → `tests/test_look_design_delta.py::test_a_changed_input_gives_the_develop_read[off-branch]`
- [ ] Logic: After a findings read, an open point that the delta read reports again counts → `tests/test_look_design_delta.py::test_an_open_point_counts_again_in_a_delta_read`
- [ ] Logic: After a settled dispute, the same item in a delta read stays not counted → `tests/test_look_design_delta.py::test_a_settled_dispute_stays_settled_in_a_delta_read`
- [ ] Logic: A second design change gives a delta read of its own lines only → `tests/test_look_design_delta.py::test_a_second_design_change_reads_only_its_own_lines`
- [ ] Logic: In one reviewer call, a changed picture gets the full read and an equal picture the delta read; each quote is checked against its own picture's lines → `tests/test_look_design_delta.py::test_a_mixed_run_checks_each_quote_against_its_own_picture`
- [ ] Logic: An item of a measured kind and an item under a reviewer-measured rule count in a delta read → `tests/test_look_design_delta.py::test_measured_items_count_in_a_delta_read`
- [ ] Logic: The generated sweep of chains against develop shows only differences of the closed list → N/A — the sweep runs the develop code beside this branch's code, which a repository test cannot load; the script, the chain count and the counts per difference are in Verification
- [ ] Logic: The ship rule text names the design-delta read in a linked reference → `tests/test_skill_links.py::test_distributed_skill_links_resolve`
- [ ] The Writing Great Skills Reader and one Claude and one Codex judge case read the changed rule text → N/A — the coordinator runs them; they call models outside the repository tests
- [ ] The independent review finds no open defect → N/A — the coordinator runs `challenge` rounds
- [ ] Hook timing shows no hook slower than develop → N/A — the coordinator runs `hook_work.py`
- [ ] The Complete check passes on the final head → N/A — the coordinator runs it after the review rounds

## Baseline + execution

Result: Passed
Evidence: The branch starts at develop 4c1d78ca1, whose [Hard Eng run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513111) and [Canary run](https://github.com/sgaabdu4/hard-eng/actions/runs/50488513160) passed.
Execution: One builder. Each red test is its own commit before its fix. Focused tests per fix, then the static and quick checks, the sweep, and the rest shard once at the end. The coordinator runs the second reader, the challenge rounds, hook timing and Complete.

## Risks + recovery

A wrong match could drop a new item that a design change makes count, or hold back a picture whose input changed. The match needs every own input equal, a readable earlier design and the same picture; any doubt gives the develop read. Reverting the branch restores the develop read for every picture.

## ux_reference

N/A — no screen changes; `look` is a review command.

## Verification

Result: Pending
Evidence: Pending — focused tests, the sweep and the checks run during the build.
E2E: N/A — no user journey; the look command is proved by its tests with a stand-in reviewer program.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no new AI call; the reviewer call is the existing one, and tests use a stand-in reviewer program.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — CI, then the merge into `develop`.
