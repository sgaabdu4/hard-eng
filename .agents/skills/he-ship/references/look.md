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

- Applies when `DESIGN.md` or `UI-LIBRARY.md` changed since the newest judged entry of a picture on the branch, carried or read, and the picture's own inputs equal that entry: bytes, rings, every measured value (not only the printed ones), capture notes, judged rule lines, and the plan's Decision and scope lines for its screen.
- Judged means not skipped. An entry with the same file name and route comes first; with none, the newest entry with the same file name decides when a route is not known. The picture's file name occurs once among the pictures of this run and once among the judged entries of that record; else it gets the closing or full read that it gets outside this section.
- It is the same picture, and this run holds its bytes once. That entry holds these bytes, is marked read, is the only entry of these bytes in its record, and is of a head after the branch point; no newer entry, also a skipped one, holds these bytes. A carried entry holds the verdict and the points of the read that it carries, and the design of its own commit. The design that the entry's record names is the one committed at its head. A record that names none was made when no design document was committed there, so a first design document gives a design-delta read of all its lines.
- Added or changed lines → design-delta read. The reviewer gets those lines, not the whole `DESIGN.md`; a run that also gives another picture a full read keeps the whole text. Earlier points, measured items and items under a measured rule on a screen with no measure record count as in a closing read.
- The delta notice prints before browser findings can take a picture out of the read. So the notice alone is no proof that a picture was reviewed: act on the final result and its `not counted` lines.
- New item in a design-delta read → an item of a measured kind, or under a measured rule that the reviewer judges on a screen with no measure record, counts with no quote. A `[judgement]` item on a picture that the change did not touch, and an [old measured item](#old-measured-items), stays `not counted`.
- Any other new `[judgement]` item counts only when its part or the opening words of its line quote, in double quotes and 8 plain-text characters or more (asterisks, backticks and outer spaces do not count; each run of spaces between words counts as one), a continuous part of text, with no double quote, whose place in the current design documents overlaps an added or changed line.
- Put the quote in the opening words of the Fail line, before its first item; there it may hold a size, a ratio or a colour of the design line, and code does not refuse it. Code takes it out before its size, ratio, colour and claim-word checks under every rule; inside the item it is read as your own words, and a refusal of it names this place.
- A new `[judgement]` item with no such quote is listed `not counted` (`new in a design-delta read and quotes no added or changed design line`), but a `Design system` item that cites no design source is refused, as in every read with design text, unless code decides its kind (`size`, `tap` or `far`).
- A counted quoted item needs a fix or a valid dispute, like every counted Fail. A `not counted` item is no proof that the fault is absent: check a reported fault against the changed design lines before you set it aside.
- Lines removed only → no design-delta read. Run `look` as usual; it selects the record that holds the picture. No read is promised.
- In every other case the picture gets the read that it gets with no design-delta read. Only a design-delta read lets a quote make a new `[judgement]` item count in a later read; the other counting rules still apply, so a measured item that was [old](#old-measured-items) counts again while a design document differs from the branch point.
- `look --all` gives every picture sent a full read. A picture sent with a changed own input, or with no entry that meets the conditions above, gets a full read; the other pictures keep their design-delta reads. A full read gives the reviewer the whole `DESIGN.md`. A full read of a picture read before on the branch is a closing read: a new `[judgement]` item does not count there, also with a quote, except under Accessibility or Widths, which count in every read where the reviewer judges them (a screen with no measure record).
