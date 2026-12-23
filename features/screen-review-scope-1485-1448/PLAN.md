# Screen review: only items in the changed part count, and a true centred claim is judgement (#1485, #1448)

Status: Ready

## Outcome + scope

`look` compares each head picture with the base capture of the same screen. It lists a `[judgement]` item as `not counted, same on the base` when the box of its element lies wholly in equal pixels. It counts an `[align]` item that claims `centred` on a centred text as `[judgement]`. Non-goals: the rules of measured items, of `ship` and of the capture widths, and each rule text, model prompt and agent case, which are in the branch `rules/1516-1517-1485-1448`.
Journeys: N/A — no person uses a screen here; the text goes to an agent and its pull request.

## Sources + coverage

Sources: issue #1485 with its two comments, read in full; issue #1448, read in full; issue #1127 with its comments, whose open half #1485 now holds, read in full; the batch plan section for batch 75 and the builder brief, read in full; the coordinator's order that this pull request holds code only, read in full
Reviewer: a second reader still reads this plan; the coordinator thread does that at the end.
Deliverables: None

- #1485, compare the head picture with the base capture of the same screen: In scope — a `[judgement]` item whose element box lies wholly in equal pixels is listed as `not counted, same on the base`
- #1485, an item with no box or a box that meets a changed region counts as before: In scope — each case that the rule cannot place in equal pixels counts as before
- #1448, a line-count point under a measured tag: In scope — an `[align]` item that claims `centred` on a text measured centred counts as `[judgement]`
- #1448, a dispute cannot disprove an item with no premise (its answer changes a model prompt, so it is in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- The rule text of HE Ship and the agent cases for both issues (in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1485 suggestion, "The reviewer note names the changed regions.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1127 facts, a second route whose findings are all old, and old measure findings that stop the send: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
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
Decision: a box counts as changed when a differing pixel lies within 8 px of it. A new neighbour that touches the element is then in its region.
Decision: the rule is off when `DESIGN.md` or `UI-LIBRARY.md` differ from the base. A new design line can make an unchanged element wrong.
Decision: the measure runs before the capture script hides personal data and moves fixed elements. The capture now records `unmoved` when the page is not scrolled and the hiding moved no element. With no such mark the item counts, also on a capture from before this change. A box inside the window of a longer page must also be equal at the place where a fixed element is drawn.
Decision: a picture that the compare cannot read (not an 8-bit PNG, interlaced, another size or another colour form) counts as before.

## Acceptance + steps

Cases of the region rule, one test row for each:

| Case | Result |
| --- | --- |
| Same box in both, no differing pixel within 8 px | not counted, same on the base |
| A change 9 px or more from the box | not counted, same on the base |
| The element name has no measured box | counts |
| A differing pixel in the box or within 8 px | counts |
| The element moved, was added or was removed | counts |
| No base capture, or its picture is gone or has other bytes | counts |
| The base picture has another size | counts |
| The head capture does not say `unmoved` | counts |
| A fixed element: the place where it is drawn differs | counts |
| The note names another measured element that changed | counts |
| A second element with the same name changed | counts |
| `DESIGN.md` differs from the base | counts |
| The item is of a measured kind | counts |

- [ ] Regression: after a change to one part of a page, `look` counted an old item on another, unchanged part (#1485) → `tests/test_look_region.py::test_a_change_elsewhere_leaves_an_old_item_not_counted`; fixed files `.hooks/look_ends.py`, `.hooks/look_region.py` and `.hooks/browser.py`
- [ ] Regression: an `[align]` item that claims `centred` on a centred text counted as measured in every read (#1448) → `tests/test_look_centred_claim.py::test_a_centred_claim_that_the_measure_confirms_counts_as_judgement`; fixed files `.hooks/look_ends.py` and `.hooks/look_facts.py`
- [ ] Logic: a `[judgement]` item whose element box lies wholly in equal pixels is listed as `not counted, same on the base` → `tests/test_look_region.py::test_a_change_elsewhere_leaves_an_old_item_not_counted`
- [ ] Logic: each case that the rule cannot place in equal pixels counts as before → `tests/test_look_region.py::test_an_item_that_the_rule_cannot_place_in_equal_pixels_counts`
- [ ] Logic: the compare finds each differing row of a picture, for every PNG filter and colour form → `tests/test_look_region.py::test_the_compare_finds_each_differing_row_of_any_filter`
- [ ] A real capture says `unmoved` for a still page, and not for a scrolled page or a page whose hidden data moves an element → `tests/test_look_region_browser.py::test_a_capture_says_whether_its_picture_holds_each_element_where_measured`
- [ ] With two real captures, `look` leaves the old item on the unchanged part not counted and counts the item on the changed part → `tests/test_look_region_browser.py::test_look_skips_an_old_item_on_the_unchanged_part_of_a_real_page`
- [ ] Logic: an `[align]` item that claims `centred` on a text measured centred counts as `[judgement]` → `tests/test_look_centred_claim.py::test_a_centred_claim_that_the_measure_confirms_counts_as_judgement`

## Baseline + execution

Result: Pending
Evidence: Pending — the look tests on the unchanged tree run now.
Execution: One builder. Order: this plan; #1448 red test and fix; #1485 red test and fix; the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- An unchanged element can be wrong because of a change elsewhere. The 8 px margin and the names in the note limit this; a far new element that the note does not name is not found.
- An element name can stand for a larger part than its measured text box, for example a card named by its title. A change inside the card, away from the title, is then not seen.
- A not counted item stays in the record and in the printed block with its reason, so a person can read it.
- Cost: only `look` and its dispute load the new code. The compare runs only for an item that would count.
- Recovery: revert the fix commits. A saved record keeps its form.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey of a product; the browser tests run real captures.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — this change adds no model call and changes no model prompt.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
