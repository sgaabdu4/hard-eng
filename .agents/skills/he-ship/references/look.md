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

# Look after a design change

- Applies when `DESIGN.md` or `UI-LIBRARY.md` changed since the newest read of a picture on the branch, and the picture's own inputs equal that read: bytes, rings, every measured value (not only the printed ones), capture notes, judged rule lines, and the plan's Decision and scope lines for its screen. It is the same picture, the run holds its bytes once, and the design of that read was committed at its head.
- Added or changed lines → design-delta read. The reviewer gets those lines, not the whole `DESIGN.md`; a run that also gives another picture a full read keeps the whole text. Earlier points, measured items and items under a measured rule on a screen with no measure record count as in a closing read.
- New `[judgement]` item in a design-delta read → it counts only when its part or the opening words of its line quote, in double quotes and 8 characters or more, text whose place in the current design documents overlaps an added or changed line. Any other new item is listed `not counted` (`new in a design-delta read and quotes no added or changed design line`).
- Lines removed only → a clean counted read holds the picture back with no new read; a read with a counted Fail gets a closing read.
- `look --all`, a changed own input, no read on the branch, or a read whose record lacks the measured fingerprint → the full read.
