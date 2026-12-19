# 0005 — Old screen faults pass until the page changes

Status: Accepted
Applies to: `.hooks/look_ends.py`, `.hooks/look_repair.py`, `.hooks/ui_regress.py`, `.agents/skills/he-ship/references/checks.md`

## Context

A Hard Eng update can add a screen rule. The rule then finds faults on pages that a pull request did not change. Findings of code gates go into the old-findings record, and each pull request clears 10% of it. That record holds lines that a gate scan finds again on each pull request. A design review item comes from a picture and a reviewer, and no gate scan can find it again.

The coordinator asked the owner on 17 December 2026: "Should an old screen fault on a page that a pull request did not change keep blocking, or pass until that page is next changed?"

The owner answered: "pass until that page is next changed".

## Decision

- An item of a measured kind on an untouched picture does not count while the picture keeps the base bytes and the base capture holds the same measured facts for its key. It is in no record and has no 10% cut. A changed picture keeps every item.
- This is an exception for screen faults on unchanged pages only. Findings of code gates keep the record and its cut.
- Reason: the old-findings record cannot hold a design review item. Old capture findings already pass this way.

## Consequences

An old screen fault ends when a pull request changes its page, not by the 10% cut. The item also counts again when DESIGN.md or UI-LIBRARY.md changes on the branch, because a measured claim can rest on them; this makes the rule stricter, not wider. An old capture finding is in no record either: it passes while the base capture of the same screen records it (`old_finder` in `.hooks/ui_regress.py`). A record for screen faults with its own shrink rule is not built.

## Evidence

Owner answer, 17 December 2026, also posted as the second comment on issue #1443. Pending: the #1443 tests in `features/old-screen-items/PLAN.md`.
