# Old measured items

An old measured item does not count. `look` lists it under `not counted`. Leave it: it needs no fix, no dispute and no debt record.

An item is old when all of these hold:

- Its kind is measured (every kind but `[judgement]`), other than `[colour]`.
- Its image is untouched (checks.md defines this).
- The capture of its bytes that counts at the head (the head capture) and a clean capture of the same bytes at or before the branch point (the base capture) show the same route and state at the same viewport size. The base capture nearest to the branch point decides. When several are equally near, all must agree on the required facts.
- The head and base captures hold the same facts for the item's element and, for a `[weight]` or `[line]` item, for each element its note names. A fact missing on either side makes the item count.
  If a measured item counts on an untouched image or one with no base capture and neither design file changed, take one new clean capture of the same route, state and viewport size at the branch point. Use the old base capture's file name when one exists, never the head image's name, and check that it has the head image's bytes (`sha256` in the two `.hard-eng/browser` records; command in [checks.md](checks.md#ui-evidence-in-the-pr)). Then commit a change that keeps the head capture current, run `look` again and fix the item if it still counts.
- `DESIGN.md` and `UI-LIBRARY.md` have the same content as at the branch point.

This also holds for a measured item whose verdict code wrote (`— code:`), and for a measured Fail of an earlier read. Browser findings follow the rule in checks.md.

Every other measured item counts in every read. You may change the image or either design file. Then fix each item that now counts.
