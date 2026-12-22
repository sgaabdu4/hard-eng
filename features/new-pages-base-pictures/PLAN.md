# New pages and missing base captures: printed steps that run, and old faults of the shared frame (#1756, #1479, #1763)

Status: Ready

## Outcome + scope

Three results. The printed steps for a missing base capture of a page that was measured by hand can be copied and run (#1756). A new page keeps no old fault of an unchanged shared header, nav or footer, when the base capture of another route records the same fault (#1479). A drift refusal with a missing base capture says what would settle it (#1763). Non-goals: a pass for a fault outside header, nav or footer, a pass for a new page on a branch that edits a file that the base holds, and printed steps in the drift refusal.
Journeys: N/A — no person uses a screen here; the text goes to an agent and a developer who run a command.

## Sources + coverage

Sources: issue #1756, read in full; issue #1479, read in full; issue #1763, read in full; the batch plan, section 74, read in full; the owner's handover of 23 Dec 2026 as the builder brief states it, read in full
Reviewer: a second reader still reads it; the coordinator thread does that at the end
Deliverables: None

- #1756 fault 1, no line closes a session: In scope — each step is one command, and the last one closes the session
- #1756 fault 2, the route has no site address: In scope — the open command holds `<url>` with the route, in quotes
- #1756 fault 3, the steps have no target: In scope — each kind of hand step is a command with a place for its target, and the text says that the record keeps none
- #1756 fault 4, no sign-in note and the window size comes first: In scope — the sign-in file goes on the first command
- #1756, the third form (a states file), which the issue did not check: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator's batch text: "The third form (states file) is not checked."
- #1479, compare the faults of the shared frame with the base capture of another route at the same width, by rule, element and facts: In scope — a finding in a shared header, nav or footer is old when the base capture of another route at the same width records it
- #1479, the shared part must be unchanged on the branch, its source files and the design files: In scope — a branch that edits a file that the base holds, or a design file, keeps each finding
- #1479, the refusal never prints the base-capture hint for the same route: In scope — the refusal of a new page names another route to capture, never its own
- #1479, a new route on a branch that also edits an existing file, such as a router entry: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator's brief: "Dropping a part is better than a rule that can let a real fault pass."
- #1479, faults with no element in a header, nav or footer (the missing reduced-motion guard), and faults of the accessibility scan or of two or more elements: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator's brief: "Dropping a part is better than a rule that can let a real fault pass."
- #1763, the second form of the suggestion, a plain sentence with no step: In scope — `look` says that clean base captures of both pages would settle the difference and that it knows no exact step

## Repository context

Owners: `.hooks/ui_regress.py` (976 lines: `old_finder` judges the findings of a record, `_capture_step` writes the base steps); `.hooks/ui_base_steps.py` (new: the printed capture commands); `.hooks/ui_new_page.py` (new: old faults of the shared frame on a new page); `.hooks/ui_shape.py` (the page script names elements); `.hooks/ui_measure.py` (1,000 lines: the page script, no line added); `.hooks/look_skipped.py` (`drift_lines`, `old_findings`)
Same cause: the drift work of #1730 built a printed base step and took it out again after four review rounds, which is why #1763 asks for a sentence only. The printed steps of start scripts gave each form its own text and helped the plain form; the hand form stayed prose. Each other printed capture step comes from `_capture_step`, which `_base_steps` and `_update_anchor` use.
Single source: the printed capture commands → `ui_base_steps.capture_step`, moved from `ui_regress`. "Can a changed file change a capture" → `capture_fresh.screen_neutral`, used again. The design file names → `look.DESIGN_DOC_NAMES`. The base capture that counts → `capture_fresh.newest_captures`. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1756, #1479 and #1763, their review and their merge into `develop`, and says "Decide design questions yourself".
Decision: the window size stays the first command, and `--state <file>` goes on that first command. A size change after the open is noted as a resize, and then findings with a position cannot compare.
Decision: a capture record marks the element labels that only elements of a shared header, nav or footer carry. A part inside `main`, `article`, `aside`, `section` or a dialog is page content. A label that also names an element outside those parts is not marked.
Decision: the shared part counts as unchanged only when each file that can change a screen and differs from the base is a new file, and no design file differs. Hard Eng does not know which file draws the header, so it takes no file that the base holds.
Decision: only rules whose label names the one faulty element can be old this way: `tap-size`, `text-size`, `press-style`, `off-scale-radius`, `nested-radius`, `off-scale-space`, `motion-limits`, `wrapped-label` and `clipped-control`.

## Acceptance + steps

- [ ] Regression: the printed steps of a hand measure, run as printed with the address, one session name, the sign-in file and the click target filled in, take a base capture that counts → `tests/test_ui_base_steps.py::test_the_printed_hand_measure_steps_take_the_base_capture`; fixed files `.hooks/ui_base_steps.py` and `.hooks/ui_regress.py`
- [ ] Logic: each step is one command, and the last one closes the session; the open command holds `<url>` with the route, in quotes; the sign-in file goes on the first command (#1756) → `tests/test_ui_base_steps.py::test_the_hand_measure_steps_are_commands`
- [ ] Logic: each kind of hand step is a command with a place for its target, and the text says that the record keeps none (#1756) → `tests/test_ui_base_steps.py::test_each_kind_of_hand_step_is_a_command`
- [ ] Regression: a new page whose only findings are old faults of the shared footer passes: a finding in a shared header, nav or footer is old when the base capture of another route at the same width records it → `tests/test_ui_new_page.py::test_a_new_page_keeps_no_old_fault_of_the_shared_frame`; fixed files `.hooks/ui_new_page.py`, `.hooks/ui_regress.py`, `.hooks/ui_shape.py`, `.hooks/ui_measure.py` and `.hooks/look_skipped.py`
- [ ] Logic: a fault that the change made in the shared frame stays refused: a branch that edits a file that the base holds, or a design file, keeps each finding → `tests/test_ui_new_page.py::test_a_branch_that_edits_a_held_file_keeps_each_finding`
- [ ] Logic: a fault with other facts, at another width or in another part stays refused → `tests/test_ui_new_page.py::test_a_fault_with_other_facts_stays_refused`
- [ ] Logic: a fault outside header, nav and footer stays refused → `tests/test_ui_new_page.py::test_a_fault_outside_header_nav_and_footer_stays_refused`
- [ ] Logic: the refusal of a new page names another route to capture, never its own → `tests/test_ui_new_page.py::test_the_refusal_of_a_new_page_names_no_capture_of_its_own_route`
- [ ] Logic: a capture marks the labels of the shared header, nav and footer, not those of page content, in a real browser, and the new page passes `look`'s old check → `tests/test_ui_new_page.py::test_a_new_page_passes_with_the_captures_of_a_real_browser`
- [ ] Logic: `look` says that clean base captures of both pages would settle the difference and that it knows no exact step, only when a base capture is missing, and a stored Fail still compares equal (#1763) → `tests/test_look_old_drift.py::test_look_says_what_would_settle_a_drift_with_no_base_capture`

## Baseline + execution

Result: Pending
Evidence: Pending — the build has not run.
Execution: One builder. Order: this plan, the red tests of #1756 and #1479 (both change `.hooks/ui_regress.py`), the move of `_capture_step`, the two fixes, then the test and fix of #1763, then the record of the results. A new reader reviews at the end; the coordinator thread starts it.

## Risks + recovery

- A false pass for #1479: a finding is left out only when rule, label, part and each fact match a base capture, and the branch edits no held file. A label of two elements, one in page content, is not marked.
- The capture tool changes (`ui_shape.py`, `ui_measure.py`): an installed project takes its base captures at the update commit, as for each release that changes the tool. A base capture from the old tool holds no marks, so its new page stays refused and gets the steps.
- The base steps of a hand measure have new words. Tests that expect the old words change to the new ones.
- Recovery: revert the fix commits. A record with `shared_parts` is valid for the old code, which does not read it.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey; the tests run the printed commands and `browser capture` in a real browser.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
