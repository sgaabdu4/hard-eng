# The reach fact skips a page bar's actions, pairs only within one page region, and a far claim with no fact cannot stand

Status: Complete

## Outcome + scope

A control inside a page bar or a control group gets no reach fact, so a top bar with its actions at the right end no longer fails Alignment as far from the brand text. A far claim on a control with no reach fact is refused as one that code cannot prove. A control is paired only with text in its own page region, so a filter select in the main area is no longer paired with a sidebar link at the same height. Non-goals: changing the far limits; the gap, align, size and radius facts.

## Sources + coverage

Sources: N/A — the request is the only source: the coordinator's message of 2026-11-28 with the measure of a real admin page at 1280 px, where three global actions in a `<header>` were recorded as far from the brand text (gaps 725, 785 and 861 px in a 1232 px row).
Deliverables: None

## Repository context

Owners: `.hooks/ui_measure.py` (the reach script, `pageBar` and `grouped`) owns which controls get a reach fact. `.hooks/look_facts.py` (`item_keys`, `_covered`) owns which far keys exist. `.hooks/look_answer.py` (`key_problem`) owns the refusal of an item.
Second cause, found on a real listings page: the pair used the common ancestor of the text and the control, which can be the whole page grid, so a select at the far right of a filter card was paired with a link in the left sidebar nav at the same height (gaps 631 to 872 px in a 1246 px row). The text and the control now need the same nearest region: `main`, `nav`, `aside`, `header`, `footer`, `dialog`, `form`, a `section` with an `aria-label` or `aria-labelledby`, or a `main`, `navigation`, `complementary`, `banner`, `contentinfo`, `dialog` or `region` role. A control in a form is no longer paired with a label outside the form, which is accepted. A control whose only text before it on its line lies in another region keeps a mark, so a far claim on it is refused too, and the reviewer text for the far kind says to write no far item for such a control.
Same cause: PR 754 added the reach fact. It paired each control with the nearest text before it on the same line, in their common ancestor, with no check for the kind of ancestor. A page bar or a control group puts actions at its far end on purpose, so the pair says nothing about the control. A page bar is a `header`, `nav` or `footer` element, or a `banner`, `navigation` or `contentinfo` role, that is `position: sticky` or `fixed`, or that is at least 90% as wide as the page and starts within 64 px of the page top (header, nav) or ends within 64 px of the end of the body box, above or below it (footer). A control group is a `toolbar`, `menubar` or `tablist` role. The reach script is the only place that pairs a control with the nearest text before it.
Other facts that pair elements, checked for a landmark mis-pair: gaps pair two neighbouring children of one parent and only when the measured space equals the declared margin or gap, so a space-between top bar gives no gap fact and a header with a real `gap: 8px` gives a true fact about two neighbours; align reads one text against its own parent; size, tap and radii read one element; duplicate and competing buttons group the buttons of one parent and are not a distance claim. None of them pairs across a landmark by "nearest text before", so none changes.
Header inside a card or article: not skipped, because it is neither sticky nor at the page top. A first version skipped every `header`, and a check on real pages found that it dropped four true facts of period buttons that sit in a card `<header>` beside a "Showing" text. The coordinator narrowed the rule to page bars. A card header that is sticky or sits at the page top and spans the page is skipped, which loses a real far case only in that layout.
Single source: the page bar rule is one pair of limits in `LIMITS` and one script function, and its words are one constant, `NO_REACH_CONTROLS`, that the key list, the covered line and the refusal use. The refusal text is one constant, `NO_REACH`, in `look_answer.py`. No other copy was found by searching `.hooks` and `tests` for `header`, `nav` and `toolbar` lists.
Claim with no fact, the choice: refuse. Keeping the claim as judgement would let the same false Fail stand: the reviewer writes `[judgement]` far from its text, code has no fact to disprove it, and the look record fails Alignment again. A refusal cannot recreate that Fail. A record made before reach facts existed has no `reach` list, so there the claim stays with the reviewer, as before.
Marks: the reach script records a mark `{at, grouped}` with no gap for each skipped control. The marks keep names apart, so `Edit` in a header and `Edit` in a row stay `Edit #1` and `Edit #2` and a claim never borrows the other control's fact, and they let code refuse a `[judgement]` far claim only for an element that is a skipped control, so a note about another control that mentions the far end of a row still stands.
Each skipped control keeps its own mark even when the marks are equal, so the count of controls with a name stays true.
Review declined: a `[judgement]` item whose element is not exactly a skipped control's name (`Logout button`) is not refused :: only an exact key names an element for every other kind too, and the far phrase forms are a documented heuristic that the reviewer prompt tells the reviewer to avoid by using the kind far.
Review declined: a `[judgement]` note about a skipped control that holds a far phrase and another finding is refused as a whole :: it is refused the same way for a control that has a fact, and the reviewer writes the finding again without the far words.
Review declined: a saved `[far]` finding made from a record of the old script can name another same-name control after the change, because the marks of skipped controls take numbers that the old facts took or did not take :: any change to the set of facts moves such numbers once, only identical names are affected, and a recapture gives the keys that every later check uses.
Review declined: a recapture of a changed page, where a footer moves within 64 px of the end of the body box and renumbers same-name controls below it, can clear a saved finding that names one of them :: a key names the nth control of a name in the record, so any change to the page that adds or removes a control with a fact renumbers the controls after it, as it did before this fix, and a finding whose page changed is rechecked against the new page.
Review declined: the reviewer text does not list the skipped controls of each image, so a far note on one of them in a `[judgement]` item makes the run end `not done` and lose the other findings of that answer :: the run records no Fail, so the false Fail cannot return; the far kind text and the covered line already tell the reviewer to write no far item for such a control, and a list of names adds tokens to every run for a case the reviewer is told to avoid.
Review declined: a record chosen by digest can be an older capture with the same image bytes :: `recorded_measured` has always taken the first record of a digest for every fact, not only reach, and a recapture under the same name replaces the file, so it is outside this fix.
Review declined: `too far from the brand` is a wording that the far forms do not match :: the forms are a documented heuristic, a code-confirmed Fail needs the kind far, and adding words for each phrasing is a heuristic rewrite.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator merges through ship; this builder does not ship or merge. The brief named the fault, the fix and the tests.

## Acceptance + steps

- [x] The real measure script at 1280 px records no reach fact (only a mark) for a sticky full-width `<header>` inside `<main>` with a brand and three right-end actions, for sticky `nav` bars, a footer at the end of the body, and role `toolbar` and `tablist` groups, and keeps all four facts of period buttons in a card `<header>` → `tests/test_look_reach_browser.py::test_a_control_in_a_sticky_or_wide_page_bar_or_a_control_group_has_no_reach_fact`
- [x] A plain `<header>` at the page top that spans the page is a page bar, while a card header 1200 px wide below the top, a full-width `nav` below the top and a footer with content after it, even when the body box is shorter than the page, keep their facts → `tests/test_look_reach_browser.py::test_a_header_at_the_page_top_is_a_page_bar_and_a_card_header_or_footer_is_not`
- [x] A select in a `<main>` filter card is not paired with a link in a sidebar `<nav>` at the same height, while two links in that nav and a 340 px strip in `<main>` keep their pairs → `tests/test_look_reach_browser.py::test_a_control_is_never_paired_with_text_from_another_page_region`
- [x] A button pushed across a 1200 px row still has a fact and is far, and a button at the right end of a 340 px strip still has a fact and passes → `tests/test_look_reach_browser.py::test_a_control_in_a_sticky_or_wide_page_bar_or_a_control_group_has_no_reach_fact` and `tests/test_look_reach_browser.py::test_the_measure_records_the_gap_and_row_of_a_control_and_its_text`
- [x] The same `[far]` items on controls with no reach fact (`Ask`, `Notifications`, `Logout`) are refused, as `[far]` and as `[judgement]`, and a decided old line does not become a code Fail; a record with no reach control gives a covered line that says so → `tests/test_look_reach.py::test_a_far_claim_on_a_control_with_no_reach_fact_cannot_stand`
- [x] A skipped control that shares its name with a control that has a fact never lends or borrows a fact, and a note about another control's place in a row is no far claim on a skipped control → `tests/test_look_reach.py::test_a_far_claim_never_borrows_the_fact_of_a_control_with_the_same_name` and `tests/test_look_reach.py::test_a_note_about_where_a_control_sits_in_a_row_is_no_far_claim_on_another_control`
- [x] A record made before reach facts keeps the claim with the reviewer → `tests/test_look_reach.py::test_an_unnamed_control_or_an_old_record_leaves_the_claim_to_the_reviewer`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` the new browser test fails (`['Archive', 'Ask', 'Call landlord', 'Call tenant', 'Contact us', 'Edit card', ...]` has a fact for every control in a bar or group) and the new look test fails (the `[far]` item for `Ask` is refused with the old "names no key" text, and a record with no reach control still lists the far kind). The existing reach tests pass before the edit. On the first head of this branch, which skipped every `header`, the card-header half of the new browser test failed with the four period buttons missing.
Execution: One builder in an isolated worktree: the page bar and control group rule in the reach script, the far kind kept only for a record that holds reach facts, one refusal text, two new tests.

## Risks + recovery

A reviewer who now writes a far claim for a top bar action gets the refusal and must drop the item. A real far control inside a sticky or page-wide bar is no longer measured. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: The focused tests (170 in the look reach, keys, cite, facts, carry and proof kinds files, the text rows file and the request keys file), the static gates and the Complete check passed on the head.
E2E: N/A — the browser test drives the real measure script in a real browser session on a page that has the failing layout, and no other user journey changes.
Real service: N/A — no service is called.
Retro: Escaped bug: the gate that should have caught it is the tests gate, `tests/test_look_reach_browser.py`: its page held rows and a table but no top bar with global actions, so the pairing with the brand text was never a row. Fix: skip page bars and control groups and pair only within one page region in the reach script, refuse a far claim with no fact, and add pages with a sticky bar, a card header of period buttons and each control group.

Delivery target: Merge
Delivery: Pending — required remote proof.
