# Craft checklist

Load for the `Craft` rule in [ux.md](ux.md) and for `look --critique`. Each line = tell → fix (source) [owner]. Sources: Slop Patterns codes (sloppatterns.com, MIT) and `emil` (emilkowalski/skills, MIT). Owner `[code: slice N]` = a deterministic check decides it, so a reviewer skips it. Owner `[final]` = taste that code cannot measure, judged once in the final pass. A Craft Fail names `Craft line N`, the element and the fix.

## Tells

1. More than 3 corner radii in one row or card (card, tile, chip, pill, selected fill) → one radius per level (A75). [code: slice 3]
2. A nested corner larger than the outer radius minus the inset → inner radius = outer minus inset (A75). [code: slice 3]
3. A card inside a card → one level of containment; group with space, not boxes (A24). [final]
4. Gaps in a row that vary for no reason are code; equal gaps between unequal groups are taste → tighter inside a group, wider between groups (A38, A85). [code: slice 4] [final]
5. A leading tile or avatar off the first line and the text centre is code; dead space under it beside several text lines is taste → smaller tile, or align it to the first line or the text block (A39). [code: slice 5] [final]
6. A large filled or pill control on a small meta line → quiet text or icon button with a 44 px hit area, or move it to the row end (B122). [final]
7. Many pills or badges competing, dark badges beside light pills, a panel switch, a filter and an action drawn alike, a status tag in the primary button's fill (code cannot read the role) → badge only a state the user must notice; tabs, one compact filter and a plain button look different (A93). [final]
8. A cut side-rail label is code; big empty areas beside cramped parts are taste → give the cramped part the room; shrink the empty area (A39, A113). [code: slice 5] [final]
9. Many font sizes a step apart → five sizes far apart; weight or space for the rest (A122). [code: slice 5]
10. A loading skeleton shaped unlike the loaded content, or an empty state with no next step → mirror the final layout; say what to do next (A202, B39). [final]
11. Repeated parts (rows, headers, table columns, buttons) drawn in several ways, a header off its column, numbers left-aligned → one shared part, one edge, numbers right-aligned (A284, A208). [code: slice 4] [code: slice 5] [code: slice 6]
12. A stripe on a rounded card is code; a ghost card (hairline border plus big shadow) is taste → one edge: border or shadow (A65, A60). [code: slice 5] [final]
13. Two stacked facts in one cell with the same size, weight and colour → one step of size, weight or colour between them (A59). [code: slice 5]
14. AI-look defaults the project did not choose: Inter-style sans, purple gradients, glowing buttons, a serif headline with one italic word, four stat cards in a row → take font, colour and shape from `DESIGN.md` (A1, A2, A9, A20, A31). [final]

## Motion

Judge motion from the code or the plan, never from a still picture.

15. A UI transition over 300 ms (modals and drawers up to 500 ms), or `transition: all` → name each property, 150 to 250 ms (emil). [code: slice 7]
16. Animated width, height, top, left or margin → animate `transform` and `opacity` (emil). [code: slice 7]
17. `ease-in`, or the stock curve, on an entering or leaving element → strong `ease-out` (emil). [code: slice 7]
18. Motion on a keyboard action or one used 100+ times a day → none (emil). [final]
19. Movement with no `prefers-reduced-motion` rule is code; hover motion outside `@media (hover: hover)` is taste → fewer, gentler movements, opacity kept (emil). [code: slice 7] [final]
