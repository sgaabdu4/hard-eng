# Craft checklist

Load for the `Craft` rule in [ux.md](ux.md). Each line = tell → fix (source). Sources: Slop Patterns codes (sloppatterns.com, MIT) and `emil` (emilkowalski/skills, MIT). A Craft Fail names `Craft line N`, the element and the fix. Judge what the picture shows; a measured value or a `DESIGN.md` line beats a tell.

## Tells

1. More than 3 corner radii in one row or card (card, tile, chip, pill, selected fill) → one radius per level (A75).
2. A nested corner larger than the outer radius minus the inset → inner radius = outer minus inset (A75).
3. A card inside a card → one level of containment; group with space, not boxes (A24).
4. Gaps in a row that vary for no reason, or equal gaps between unequal groups → tighter inside a group, wider between groups (A38, A85).
5. A leading tile or avatar beside several text lines with dead space under it, or off the first line → smaller tile, or align it to the first line or the text block (A39).
6. A large filled or pill control on a small meta line → quiet text or icon button with a 44 px hit area, or move it to the row end (B122).
7. Many pills or badges competing, dark badges beside light pills → badge only a state the user must notice (A93).
8. Big empty areas beside cramped or cut parts (a truncated side rail) → give the cramped part the room; shrink the empty area (A39, A113).
9. Many font sizes a step apart → five sizes far apart; weight or space for the rest (A122).
10. A loading skeleton shaped unlike the loaded content, or an empty state with no next step → mirror the final layout; say what to do next (A202, B39).
11. Repeated parts (rows, headers, table columns, buttons) drawn in several ways, a header off its column, numbers left-aligned → one shared part, one edge, numbers right-aligned (A284, A208).
12. A ghost card (hairline border plus big shadow) or a stripe on a rounded card → one edge: border or shadow (A65, A60).
13. Two stacked facts in one cell with the same size, weight and colour → one step of size, weight or colour between them (A59).
14. AI-look defaults the project did not choose: Inter-style sans, purple gradients, glowing buttons, a serif headline with one italic word, four stat cards in a row → take font, colour and shape from `DESIGN.md` (A1, A2, A9, A20, A31).

## Motion

Judge motion from the code or the plan, never from a still picture.

15. A UI transition over 300 ms (modals and drawers up to 500 ms), or `transition: all` → name each property, 150 to 250 ms (emil).
16. Animated width, height, top, left or margin → animate `transform` and `opacity` (emil).
17. `ease-in`, or the stock curve, on an entering or leaving element → strong `ease-out` (emil).
18. Motion on a keyboard action or one used 100+ times a day → none (emil).
19. Movement with no `prefers-reduced-motion` variant, or hover motion outside `@media (hover: hover)` → fewer, gentler movements, opacity kept (emil).
