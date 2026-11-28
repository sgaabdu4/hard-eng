# The measure counts a pale tonal button one wrapper deeper as filled, and names a select by its label

Status: Complete

## Outcome + scope

A secondary button with a pale tint fill, such as a sage `#e6efe9`, beside a primary button with a full fill now gives `competing-buttons`, also when the secondary button sits in a wrapper that holds only it. A native `<select>` is named by its accessible name (`aria-labelledby`, `aria-label`, then its `<label>`), so a reviewer claim that names it by its label, such as "Property type", finds its fact. Non-goals: the fill step limit; the names of other controls; a select with no accessible name.

## Sources + coverage

Sources: N/A — the request is the only source: the coordinator's brief of 2026-11-28 with two faults found on real pages. On one page a pale sage button beside a full-fill button was missed at 390, 768 and 1280 px; on another the reach fact of a filter select was named by all its option texts.
Deliverables: None

## Repository context

Owners: `.hooks/ui_measure.py` owns the page script: `hue` (which fills count), the `groups` map (buttons by parent) that the layout and duplicate rules read, the new `seats` map that `competing-buttons` reads, and `factName` and `name` (the names of facts and findings).
Cause of the missed button, first part: a group was the buttons with the same parent element, so a button in a wrapper that held only it was alone in its own group. The competing test now groups by seat, which is the nearest ancestor reached from a button by climbing past every wrapper that has one child and the same visible text as the button (`seatOf`). A wrapper with other text, another control or a second child is a card or row of its own, so two buttons in different cards or rows stay in different groups. The shared-edge, accent and duplicate rules keep the direct parent: a first version that moved every rule to the seat lost the shared-edge finding for a button pushed to the end of its own row under a centred line (`tests/test_ui_variants.py`, case `centred-line-pushed-button`), because that rule reads the row that holds the button.
Cause, second part: the pale test (`hue(rgb, true)`) still dropped a fill with saturation under 0.25. The fill `#e6efe9` has saturation 0.22 (chroma 9 of 255 at lightness 0.92, 0.035 / 0.161). The pale path now has no saturation floor and decides by the luminance step from the container (`fill_step`, 1.15) alone. The container is now the button's own parent, not the group seat, so a pill wrapper that paints a background is the right comparison.
Behaviour that follows: a neutral grey fill that steps 1.15 or more from its container counts as filled. A grey that steps less, such as `#f3f4f6` on white, does not. A disabled button (`disabled` or `aria-disabled="true"`) never counts as filled, because it does not compete for the click; the old code counted it.
Cause of the select name: `factName` and `name` used `innerText`, and the `innerText` of a `<select>` is the text of all its options. A select now takes its accessible name through one helper, `selectName`, used by both. A `<label>` that wraps the select gives its own text without the options. A select with no accessible name gets an empty fact name, so it has no reach fact; its fault is the axe `select-name` finding.
Other facts that name a select, checked: the size, reach and radius facts and the `tap-size` and `clipped-control` findings all take `factName` or `name`, so all follow. The `field-control` rule reads a field's labels by itself and is unchanged. Records made before this change keep the old option-text names, and every reader takes the name from the record as written, so they stay readable.
Same cause: the page script read the nearest element where it needed the one that the element stands for: a group read the direct parent, so a wrapper split it; a select name read all the descendant text, so the options became the name. Each is fixed once in the page script, at the function that owns it, and no other copy of the parent grouping or of the `innerText` name exists in `.hooks` or `tests`.
Review round 1 fixed two findings, each with a red test first: a select label that holds an `aria-hidden` icon text (`home`) was named `home Property type`, and a button inside a `<fieldset disabled>` counted as filled (`.disabled` is false there; `:disabled` is true).
Review declined: .hooks/ui_measure.py:299 a wrapper with `opacity: .5` around a sage button gives a false competing finding because the ratio is taken before the wrapper's opacity :: the same documented limit as the earlier decision for the competing rule: the button's own opacity is blended, an ancestor's opacity is not, and a half-faded wrapper around one button beside a filled one is not a realistic secondary button.
Review declined: .hooks/ui_measure.py:219 a `#1e1e1e` button on a `#0a0a0a` panel clears the 1.15 step but the lightness floor of 0.12 drops it :: the floor is the existing rule that near-black fills are neutral, outside the two faults of this change; a dark tonal fill such as a dark green with lightness 0.15 passes the floor and is judged by the step.
Review round 2 fixed one finding with a red test first: a button inside an `aria-disabled="true"` wrapper counted as filled; the check now reads the nearest `aria-disabled` ancestor, which ARIA applies to every descendant.
Review declined: .hooks/ui_measure.py:225 a select named through `aria-labelledby` loses its name when the referenced element is hidden and its text sits in an `aria-hidden` child :: a hidden reference with all its text hidden is a far-fetched page, and the full accessible name algorithm is a rewrite; a select with no name gets no reach fact and its fault is the axe `select-name` finding.
Review declined: .hooks/ui_measure.py:225 a responsive label with one span hidden by CSS gives the name of both spans :: the helper reads label text and not the cascade; the full name algorithm is a rewrite, and the reviewer text asks for the name as the record shows it; the control keeps its own fact with the joined name.
Review declined: .hooks/ui_measure.py:304 an enabled button marked `aria-disabled="false"` inside a group marked `aria-disabled="true"` is dropped from the filled count :: a page that disables a group and re-enables one control inside it with the attribute is far-fetched, and the nearest-state rule is a rewrite of a one-line check.
Review declined: .hooks/ui_measure.py:304 a wrapper with `aria-disabled="True"` (capital T) is not read as disabled :: the attribute values are lowercase in every markup the page tools write and in the ARIA examples; a capitalised value is far-fetched and the result is only the earlier finding.
Single source: one `selectName`; one `seatOf`; the fill step stays the one limit.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator merges through ship; this builder does not ship or merge. The brief named the faults, the fixes and the tests.

## Acceptance + steps

- [x] A sage `#e6efe9` button beside a filled `#2d6a4f` button gives `competing-buttons` at 390, 768 and 1280 px when it sits one wrapper deeper, two wrappers deeper, in a white pill wrapper on a grey toolbar (the step is taken against the pill, 1.174, not the toolbar, 1.067), and when both buttons are wrapped → `tests/test_ui_missed_faults.py::test_a_pale_tonal_button_one_wrapper_deeper_competes_but_a_near_miss_does_not`
- [x] The same sage button directly beside a filled button competes → `tests/test_ui_missed_faults.py::test_a_pale_tonal_button_beside_a_filled_one_competes_but_a_plain_one_does_not`
- [x] An outline, a plain, a light grey `#f3f4f6`, a faded, a disabled (also through a disabled fieldset) and a faint alpha button one wrapper deeper stay clean, and so do two buttons in different cards or different rows → `tests/test_ui_missed_faults.py::test_a_pale_tonal_button_one_wrapper_deeper_competes_but_a_near_miss_does_not`
- [x] A select with a `<label for>` "Property type" and options "Any", "House", "Flat" has the size and reach fact name "Property type", and so do selects named by `aria-label`, `aria-labelledby` and a wrapping label with an `aria-hidden` icon → `tests/test_look_reach_browser.py::test_a_native_select_is_named_by_its_label_and_not_by_its_options`
- [x] A select marked as apart from the text before it keeps its mark under its label → `tests/test_look_reach_browser.py::test_a_control_is_never_paired_with_text_from_another_page_region`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` the four wrapped cases and the direct sage case failed (`[0, 0, 0] == [1, 1, 1]`), the select test failed (`['Any House Flat', 'Newest Oldest', 'One Two']` instead of the labels), and the region test failed once its select held an `aria-label` and options (`Any House Flat` was the mark). Every near miss passed. The existing tests passed before the edit.
Execution: One builder in an isolated worktree, test first, one commit for each fault.

## Risks + recovery

A page with a disabled filled button beside a filled one no longer gives `competing-buttons`. A grey button that steps 1.15 or more from its container beside a filled one now does. A page with one lone button in a chain of single-child wrappers is grouped at the first ancestor with more content, so two text-free card wrappers that hold only a button each count as one group. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first for every case (see Baseline). Focused after the last code change: `tests/test_ui_missed_faults.py` and `tests/test_look_reach_browser.py` (all cases, including the fieldset, `aria-disabled` and icon label cases); 200 passed across the missed faults, variants, quality, accent block, pages and reach browser files after the seat change; the static gates (format, lint, complexity, annotations, types, dead code, semgrep) clean. Reviews: four challenge rounds; round 1 and 2 fixed three findings (icon text in a label, fieldset disabled, `aria-disabled` ancestor), declined five; round 3 declined two; round 4 was clean on the head before this plan edit. The first full run found one regression of the seat change (the shared-edge case `centred-line-pushed-button`); the seat now serves only `competing-buttons`.
E2E: N/A — the tests drive the real measure script in a real browser session on pages with the failing layouts, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate, `tests/test_ui_missed_faults.py`: its tonal pairs held both buttons in one parent and used a blue fill with high saturation, so neither a wrapper nor a muted tint was tried; and `tests/test_look_reach_browser.py` named its select by option text. Fix: group buttons across single-button wrappers, decide a pale fill by its step alone, name a select by its accessible name, and add pages for each.

Delivery target: Merge
Delivery: Pending — required remote proof.
