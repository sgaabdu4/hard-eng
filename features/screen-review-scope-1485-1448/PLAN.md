# Screen review: only items in the changed part count, and a true centred claim is judgement (#1485, #1448)

Status: Complete

## Outcome + scope

`look` compares each head picture with the base capture of the same screen. It lists a `[judgement]` item as `not counted, same on the base` when the box of its element lies wholly in equal pixels. It counts an `[align]` item that claims `centred` on a centred text as `[judgement]`. Non-goals: the rules of measured items, of `ship` and of the capture widths. This change holds code only: the rule text, the `no premise` answer of a dispute with its model prompt, and the agent cases are in the branch `rules/1516-1517-1485-1448`.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its pull request.

## Sources + coverage

Sources: issue #1485 with its two comments, read in full; issue #1448, read in full; issue #1127 with its comments, read in full; the batch plan section for batch 75 and the builder brief, read in full; the coordinator's order that this pull request holds code only, read in full
Reviewer: before the split, a second reader read the issues, the plan and the whole change, and ran probes. Repaired in this code: a change of the page height made every item count; the advice that `look` prints did not name the new route. Its points on `no premise` are in the rule-text branch. Kept as a stated limit: a fault that a new element causes, when the item names only the old element. No new reader read the split form; it takes the same code lines, but for the printed advice, which lost its `no premise` words.
Deliverables: None

- #1485, compare the head picture with the base capture of the same screen: In scope — a `[judgement]` item whose element box lies wholly in equal pixels is listed as `not counted, same on the base`
- #1485, an item with no box or a box that meets a changed region counts as before: In scope — each case that the rule cannot place in equal pixels counts as before
- #1448, a line-count point under a measured tag: In scope — an `[align]` item that claims `centred` on a text measured centred counts as `[judgement]`
- #1448, a dispute cannot disprove an item with no premise (the answer changes a model prompt, so its prompt and its code are in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- The rule text of HE Ship for the two counting rules, and the agent cases of both issues (in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1485 suggestion, "The reviewer note names the changed regions.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1127 facts, a second route whose findings are all old, and old measure findings that stop the send: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- The page behind a modal dialog has no measured box, so its items count: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- A measured item on a changed picture whose element is in equal pixels: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/look_ends.py` (`Ends.reason`: which items do not count); `.hooks/look_facts.py` (what the measure confirms); `.hooks/browser.py` (`PAGE_SCRIPT`: what changes between the measure and the picture); `.hooks/look_region.py` is new and owns the pixel compare, because `.hooks/look.py` has 945 lines
Same cause: #1103 and #1443 let the old items of a picture with equal bytes pass; they helped and stopped at any changed pixel. This change judges by element box. The other places that ask for equal bytes are the old browser findings (`look_skipped.old_findings`) and the `N/A — unchanged:` line (`ui_unchanged`). They keep their rule: a browser finding has its own base compare in `ui_regress`.
Single source: "does this item count" → `look_ends.Ends.reason`. The base captures of a screen → `capture_fresh.newest_captures` through `look_ends.clean_captures` and `look_pictures.nearest_captures`, as before. "The same screen" → `ui_regress._same_screen`. The claim words of a note → `look_facts.claimed_state`. Paths searched for other copies: `.hooks`, `.agents`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1485 and #1448, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the region rule covers `[judgement]` items only, with the centred `[align]` item of #1448. A measured value can change with no changed pixel, so measured items keep their own rule.
Decision: the box of an item is every measured box that has the name of its element, and every measured box whose name the note holds as whole words. Each such name must have the same boxes in the head and in the base capture. So a moved, added or removed element counts.
Decision: an element written as `name #2` is compared under both names, `name #2` and `name`, as far as the captures hold them. So a real element whose name ends in a number sign is not read as another element.
Decision: a cover that both captures name is allowed. The name of the cover is part of the box, so a new or other cover counts. An element that an inner box cuts counts.
Decision: a box counts as changed when a differing pixel lies within 8 px of it. A new neighbour that touches the element is then in its region.
Decision: the rule is off when `DESIGN.md` or `UI-LIBRARY.md` differ from the base. A new design line can make an unchanged element wrong.
Decision: the measure runs before the capture script hides personal data and moves fixed elements. The capture now records `unmoved` when the page is not scrolled and the hiding moved or resized no element. With no such mark the item counts, also on a capture from before this change. A box inside the window of a longer page must also be equal at the place where a fixed element is drawn.
Decision: a picture that the compare cannot read (not an 8-bit PNG, interlaced, another width or another colour form) counts as before.
Decision: two pictures of different heights are compared from the top, on the rows that both have. An element must end 8 px or more above the end of the shorter one. A box inside the first window is also compared in the last window of both pictures, because a fixed element is drawn there. So a sentence added or removed far below leaves the items above it not counted.
Decision: the code of the two counting rules lands before their rule text, because one pull request holds code only. Risks say where the rule text is wrong until then.

## Acceptance + steps

Cases of the region rule, one test row for each:

| Case | Result |
| --- | --- |
| Same box in both, no differing pixel within 8 px | not counted, same on the base |
| A cover that both captures name | not counted, same on the base |
| A change 9 px or more from the box | not counted, same on the base |
| The element name has no measured box | counts |
| A differing pixel in the box or within 8 px | counts |
| The element moved, was added or was removed | counts |
| A new or other cover | counts |
| An inner box cuts the element | counts |
| A name that ends in a number sign, and that element changed | counts |
| No base capture, or its picture is gone or has other bytes | counts |
| Rows added or removed far below the element | not counted, same on the base |
| Rows added above the element, or right under it | counts |
| Rows added where a fixed element is drawn | counts |
| The base picture has another width, or the base window has another height | counts |
| A picture that the compare cannot read | counts |
| The head capture does not say `unmoved` | counts |
| A fixed element: the place where it is drawn differs | counts |
| The note names another measured element that changed | counts |
| A second element with the same name changed | counts |
| `DESIGN.md` differs from the base | counts |
| The item is of a measured kind | counts |

- [x] Regression: after a change to one part of a page, `look` counted an old item on another, unchanged part (#1485) → `tests/test_look_region.py::test_a_change_elsewhere_leaves_an_old_item_not_counted`; fixed files `.hooks/look_ends.py`, `.hooks/look_region.py` and `.hooks/browser.py`
- [x] Regression: an `[align]` item that claims `centred` on a centred text counted as measured in every read (#1448) → `tests/test_look_centred_claim.py::test_a_centred_claim_that_the_measure_confirms_counts_as_judgement`; fixed files `.hooks/look_ends.py` and `.hooks/look_facts.py`
- [x] Logic: a `[judgement]` item whose element box lies wholly in equal pixels is listed as `not counted, same on the base` → `tests/test_look_region.py::test_a_change_elsewhere_leaves_an_old_item_not_counted`
- [x] Logic: each case that the rule cannot place in equal pixels counts as before → `tests/test_look_region.py::test_an_item_that_the_rule_cannot_place_in_equal_pixels_counts`
- [x] Logic: the compare finds each differing row of a picture, for every PNG filter and colour form → `tests/test_look_region.py::test_the_compare_finds_each_differing_row_of_any_filter`
- [x] A real capture says `unmoved` for a still page, and not for a scrolled page or a page whose hidden data moves or resizes an element → `tests/test_look_region_browser.py::test_a_capture_says_whether_its_picture_holds_each_element_where_measured`
- [x] With two real captures, `look` leaves the old item on the unchanged part not counted and counts the item on the changed part → `tests/test_look_region_browser.py::test_look_skips_an_old_item_on_the_unchanged_part_of_a_real_page`
- [x] Logic: an `[align]` item that claims `centred` on a text measured centred counts as `[judgement]` → `tests/test_look_centred_claim.py::test_a_centred_claim_that_the_measure_confirms_counts_as_judgement`
- [x] A real capture records no box for the page behind a modal panel, so its items count; a row under a fixed bar that both captures have is not counted → `tests/test_look_region_browser.py::test_look_judges_an_element_of_a_real_page_by_its_recorded_box`

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c`, the head of `develop` when the build began, `tests/test_look_ends.py`, `tests/test_look_dispute.py`, `tests/test_look_facts.py` and `tests/test_look_old_measured.py` gave 246 passed.
Execution: One builder. Order: this plan; the red tests of #1448 and of #1485; the fix of #1448; the fix of #1485; the record of the results. After the build, the change was split: this branch holds the code, on `60ac003be`. A new session with no context reviews through `challenge`.

## Risks + recovery

- A change that makes the page taller or shorter moves what is below it, so an item below the change counts. An item in the first window also counts when the last window of the page changed.
- A change that moves an element counts it, also when it looks the same in its new place.
- A modal panel: the capture records no box for the page behind it. So the first case of #1485, old items behind a panel, stays for a panel that is marked as modal.
- The rule text is not in this change. Until the rule-text branch lands, `look.md` says that every other measured item counts in every read, and that in a design-delta read a new measured item counts with no quote. A centred claim that the measure confirms does neither. `look.md` and `checks.md` also do not name the reason `same on the base`; `look` prints the reason and the item. A dispute still cannot clear an item with no premise.
- An unchanged element can be wrong because of a change elsewhere. The 8 px margin and the names in the note limit this; a far new element that the note does not name is not found. Example: the change adds a second main button, and the item names only the first one.
- An element name can stand for a larger part than its measured text box, for example a card named by its title. A change inside the card, away from the title, is then not seen.
- A not counted item stays in the record and in the printed block with its reason, so a person can read it.
- Cost: only `look` and its dispute load the new code. The compare runs only for an item that would count, once for each picture and base capture.
- Time of one compare on a full-page picture of 1280 by 6000 pixels, on a cloud machine of 4 cores: 0.1 s to read both pictures and compare them when one heading changed; 1.4 s when 40 rows were removed near the top, so that each row below differs; 1.1 s when each row differs; 3.5 s to 5.1 s for a made-up picture whose rows all use the slowest PNG filters.
- Recovery: revert the fix commits. A saved record keeps its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On this branch over `60ac003be`, on a cloud machine of 4 cores. `red_proof.py` against `60ac003be` gave `order: None` and `bad: 0`: each Regression test fails on the tree before its fix. The 86 test files that name a changed module gave 2479 passed. `check --static`, `check --quick --base origin/develop`, `ruff` and `pyrefly` passed. `check --shard rest` failed only on `source-freshness` (this machine may not read other repositories) and `secrets-history` (four hits in a commit of another branch in the same Git folder). `hook_work.py --base 60ac003be`, one sample each: imports, file opens, process starts, Git starts and regex compiles are equal on each entry. A first run counted about 200 more calls on `stop` and `session`; a second run of those two entries gave 1 and 14, within the noise of the control. The branch then moved to `1e9c5b137` with no conflict; there `check --static`, `check --quick` and the changed test files pass.
Not checked: the whole test suite; no run of a real reviewer model through `look`; the independent review through `challenge` is still owed.
E2E: N/A — no user journey of a product; the browser tests run real captures.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — this change adds no model call and changes no model prompt.
Retro: Escaped bug — `look` counted old items on the unchanged part of a changed picture; prevention `tests/test_look_region.py::test_a_change_elsewhere_leaves_an_old_item_not_counted`. Escaped bug — a true centred claim counted as measured; prevention `tests/test_look_centred_claim.py::test_a_centred_claim_that_the_measure_confirms_counts_as_judgement`. A longer page made every item count — found by the second reader, held by the case table. A first form of the region rule did nothing under a fixed bar, and its browser test passed for the wrong reason — a real-capture row that asserts the reason now holds both.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
