# 0005 — Old screen faults pass until the page changes

Status: Accepted
Applies to: `.hooks/look_ends.py`, `.hooks/look_pictures.py`, `.hooks/look_repair.py`, `.hooks/ui_regress.py`, `.agents/skills/he-ship/references/checks.md`, `.agents/skills/he-ship/references/look.md`

## Context

A Hard Eng update can add a screen rule. The rule then finds faults on pages that a pull request did not change. Findings of code gates go into the old-findings record, and each pull request clears 10% of it. That record holds lines that a gate scan finds again on each pull request. A design review item comes from a picture and a reviewer, and no gate scan can find it again.

The coordinator asked the owner on 17 December 2026: "Should an old screen fault on a page that a pull request did not change keep blocking, or pass until that page is next changed?"

The owner answered: "pass until that page is next changed".

## Decision

- A measured item other than `[colour]` on an untouched image does not count when the head and base captures have the same bytes, show the same route and state at the same viewport size, and hold the same required facts. It needs no debt record or 10% cut. A changed image keeps every item.
- The coordinator applies the rule per image. This goes beyond the owner's word “page”. When a pull request changes one width or state of a page, an old item at another width or state keeps passing while its own image stays untouched.
- This exception covers screen faults on unchanged images only. Findings of code gates keep the record and its cut.
- Reason: the old-findings record cannot hold a design review item. Old capture findings already pass this way.

## Consequences

A measured item counts again when a pull request changes its image or the required facts. The item also counts again when DESIGN.md or UI-LIBRARY.md changes on the branch, because a measured claim can rest on them. An old capture finding also stays out of the debt record. It passes while the base capture of the same screen records it (`old_finder` in `.hooks/ui_regress.py`). A record for screen faults with its own shrink rule is not built.

## Evidence

Owner answer, 17 December 2026, also posted as the second comment on issue #1443. The per-image cases are covered by `test_two_widths_follow_their_own_base_capture` in `tests/test_look_old_measured.py`. See the #1443 tests in the [plan](https://github.com/sgaabdu4/hard-eng/blob/df13b1704dc18dd32f6b7e505e1de18ddcec012f/features/old-screen-items/PLAN.md).
