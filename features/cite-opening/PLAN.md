# Count a source in the opening sentence for each item of its Design system line

Status: Complete

## Outcome + scope

A Design system Fail line that quotes its DESIGN.md source in the opening sentence, before its items, now counts that source for every item of the line. Before, the opening sentence belonged only to the first `;` part, so the second item of a multi-image line was refused as uncited, and `look` ended "not done" with no verdict and no item to dispute. A quote inside one item still covers only that item, and a line with no source anywhere is still refused. Non-goals: a change to which Fails `look` gives, a change to the dispute route, and a change to the cite length or match.

## Sources + coverage

Sources: the installed project's look record of the stuck run and its fault report, read in full. A real `look --all` run ended "not done" twice at the same head. The reviewer's Design system line opened with a sentence that quoted two DESIGN.md lines exactly, then listed one item for each of two images, and the refusal named the second item.
Reviewer: N/A — one fault with a stated cause and a stated fix.
Deliverables: None

- A source in the opening sentence covers each item of its line: In scope — A source in the opening sentence covers each item of its line
- A line whose opening sentence quotes no source is still refused: In scope — A line whose opening sentence quotes no source is still refused
- A quote in one item does not cover another item: In scope — A quote in one item does not cover another item
- An opening sentence cut off from the first item by `;` is no source for the items: In scope — An opening sentence cut off from the first item by `;` is no source for the items
- A `;` inside a quote does not split an item: In scope — A `;` inside a quote does not split an item
- A lone inch mark does not join two items: In scope — A lone inch mark does not join two items
- An inch mark before a quoted `;` does not cut an item: In scope — An inch mark before a quoted `;` does not cut an item
- A `;` just before `Fix:` still ends the last item: In scope — A `;` just before `Fix:` still ends the last item

## Repository context

Owners: `.hooks/look_answer.py` owns the cite rule (`cite_problem`), the line split (`fail_parts`) and the opening sentence (`part_item`, the words before the first item).
Same cause: searched the other readers of the opening sentence. `look_dispute.held` already leaves the opening sentence out of an item, and `image_problem` already lets the opening sentence name no image, so only `cite_problem` tied the opening sentence to the first item alone. The opening sentence counts only when it shares its `;` part with the first item: a sentence cut off by `;` stays a part of its own, which `decide_line` and the dispute keep as a Fail with no item, so it is no source.
Single source: the opening sentence is `part_item(<first part>)[0]`, and every reader splits a line through `fail_parts`, which now cuts only at a `;` that the next `image-N.png:` item or the `Fix:` follows (`ITEM_SPLIT`). No quote pairing is needed, so a quoted DESIGN.md line with its own `;` and a stray inch mark both stay in one item for the cite rule, code decisions and the dispute alike.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator merges through ship.

## Acceptance + steps

- [x] A source in the opening sentence covers each item of its line → `tests/test_look_cite.py::test_a_source_in_the_opening_sentence_covers_each_item_of_its_line`
- [x] A line whose opening sentence quotes no source is still refused → `tests/test_look_cite.py::test_a_source_in_the_opening_sentence_covers_each_item_of_its_line`
- [x] A quote in one item does not cover another item → `tests/test_look_cite.py::test_a_quote_the_design_text_lacks_is_no_source`
- [x] An opening sentence cut off from the first item by `;` is no source for the items → `tests/test_look_cite.py::test_a_source_in_the_opening_sentence_covers_each_item_of_its_line`
- [x] A `;` inside a quote does not split an item → `tests/test_look_cite.py::test_a_semicolon_inside_a_quote_does_not_split_an_item`
- [x] A lone inch mark does not join two items → `tests/test_look_cite.py::test_a_lone_inch_mark_does_not_join_two_items`
- [x] An inch mark before a quoted `;` does not cut an item → `tests/test_look_cite.py::test_an_inch_mark_before_a_quoted_semicolon_keeps_each_item_whole`
- [x] A `;` just before `Fix:` still ends the last item → `tests/test_look_cite.py::test_a_semicolon_just_before_the_fix_still_ends_the_last_item`

## Baseline + execution

Result: Passed
Evidence: Before the fix, the new test failed on `origin/develop` code with the same kind of refusal the real run printed: the second image's item was refused as citing no source. The real line from the stuck run, replayed through `cite_problem` with that project's DESIGN.md at the run's head, gives no refusal after the fix. The quoted-semicolon test failed on the earlier code: the line split into four parts, two of them cut quotes. The independent review reproduced two inch-mark cases on quote-pairing splits: two items joined, then an inch mark paired with a cite's opening quote so the cite's `;` cut the item. Both tests failed on those splits and pass on the item-boundary split. The next review found that a `;` just before `Fix:` stayed in the last note (`same;`), so `same` was not expanded and a real align Fail passed; that test failed, and the split now also ends at a `;` before `Fix:`.
Execution: The coordinator, test first; code and test in one commit, the plan in a second.

## Risks + recovery

An opening sentence that quotes a source for one element and then lists items about other elements now passes the cite rule for all of them; each item is still a reviewer Fail that blocks and can be disputed, so nothing is hidden. Undo is a revert of the change; no stored record changes form.
Not checked: a new real `look` run on the stuck head.
Prior disclosure: earlier tips of this branch held a test line copied from an installed project's real review answer, and they were pushed to the public origin before review flagged them. The branch was squashed and force-pushed without it, so the merged commits do not carry it, but GitHub keeps the old commits reachable by SHA and any earlier fetch keeps a copy. Removing them from GitHub needs a GitHub support request from the repository owner.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first for the new case (see Baseline). After the change, the cite, answer, dispute and align test files passed; the Complete gate result is in the PR.
E2E: N/A — the proof is the real answer parser with a fake reviewer answer and the real stuck line.
Real service: N/A — no outside service is called.
Retro: Escaped bug, found on the base branch: a cited multi-image Design system line ended "not done". Named gate: the look cite tests. Red case: `tests/test_look_cite.py::test_a_source_in_the_opening_sentence_covers_each_item_of_its_line`.

Delivery target: Merge
Delivery: Pending — required remote proof.
