# New pages and missing base captures: printed steps that run, and old faults of the shared frame (#1756, #1479, #1763)

Status: Complete

## Outcome + scope

Three results. The printed steps for a missing base capture of a page that was measured by hand can be copied and run (#1756). A new page keeps no old fault of an unchanged shared header, nav or footer, when the base capture of another route records the same fault (#1479). A drift refusal with a missing base capture says what would settle it (#1763). Non-goals: a pass for a fault outside header, nav or footer, a pass for a new page on a branch that edits a file that the base holds, and printed steps in the drift refusal.
Journeys: N/A — no person uses a screen here; the text goes to an agent and a developer who run a command.

## Sources + coverage

Sources: issue #1756, read in full; issue #1479, read in full; issue #1763, read in full; the batch plan, section 74, read in full; the owner's handover of 23 Dec 2026 as the builder brief states it, read in full
Reviewer: a second reader read the three issues, this plan and the change, and ran probes. It found three serious faults and seven smaller ones. Repaired, each with a test row that failed before: a reduced-motion finding could take the mark of another finding; the pass for a new page was lost after a merge of the base branch; the steps opened the wrong page when a click led to the measured page; quotes in a target broke the printed command; a target from a snapshot got no word; the step for another route forgot the open menu; an edit that the checkout took back, or a moved submodule, was not seen; a refusal left out the faults of the page itself. The first review found two more: a start page that was wrong after a click with no load, and a change of the capture tool that counted as an edit of the shared frame. A fresh reader ran 40 probes on that repair and found three: a redirect gave an endless loop, a second open that changes only the part after the `#` gave the old view, and the stored address kept a one-time sign-in code that the page had removed. All are repaired, each with a test row that failed before. Kept as a stated limit: an Existing route on a `Surface: New` line, and the parts of #1479 that the `Later` rows name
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

Owners: `.hooks/ui_regress.py` (976 lines: `old_finder` judges the findings of a record, `_capture_step` writes the base steps); `.hooks/ui_base_steps.py` (new: the printed capture commands); `.hooks/ui_new_page.py` (new: old faults of the shared frame on a new page); `.hooks/ui_shape.py` (the page script names elements; `ui_spacing.py`, `ui_motion.py` and `ui_flash.py` hold other rules of that script); `.hooks/ui_measure.py` (1,000 lines: the page script, no line added); `.hooks/look_skipped.py` (`drift_lines`, `old_findings`)
Same cause: the drift work of #1730 built a printed base step and took it out again after four review rounds, which is why #1763 asks for a sentence only. The printed steps of start scripts gave each form its own text and helped the plain form; the hand form stayed prose. Each other printed capture step comes from `_capture_step`, which `_base_steps` and `_update_anchor` use.
Single source: the printed capture commands → `ui_base_steps.capture_step`, moved from `ui_regress`. "Can a changed file change a capture" → `capture_fresh.screen_neutral`, used again. The design file names → `look.DESIGN_DOC_NAMES`. The base capture that counts → `capture_fresh.newest_captures`. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1756, #1479 and #1763, their review and their merge into `develop`, and says "Decide design questions yourself".
Decision: the window size stays the first command, and `--state <file>` goes on that first command. A size change after the open is noted as a resize, and then findings with a position cannot compare.
Decision: a capture record marks a finding label when each element that a listed rule reports under it is in the same kind of shared part, the outermost header, nav or footer of the element. A part inside `main`, `article`, `aside`, `section` or a dialog is page content. The page script notes the element before it reports one time for equal findings, so a page element with an equal fault takes the mark away. The reduced-motion run comes after these notes, so its findings are never old.
Decision: a route is new when each changed plan that names it on its `Surface:` line calls it New. The changed plans are those of the whole branch, also after a merge of the base branch. The refusal then prints steps for a route that the reader names, `<existing-route>`, with the width, window height, steps and start scripts of the head capture, never for its own route.
Decision: the steps of a hand measure open the page where the head session started, when no other step came before the measure. Else they open the page of the last load, because the record repeats only the steps after it. The browser itself names that page, so no list of step kinds has to guess it. The capture record stores it as `loaded_route`, with the same cover for private parts as the route, and without each query or `#` part that the page removed since. When a later open loaded no page, they open the measured page.
Decision: the shared part counts as unchanged only when each file that can change a screen and differs from the base is a new file, and no design file differs. Hard Eng does not know which file draws the header, so it takes no file that the base holds. It reads the commits and the checkout, submodules included.
Decision: only rules whose label names the one faulty element can be old this way: `tap-size`, `text-size`, `press-style`, `off-scale-radius`, `nested-radius`, `off-scale-space`, `motion-limits`, `wrapped-label` and `clipped-control`.
Decision: `look` adds the sentence of #1763 as one more drift line, so the printed line and the stored Fail hold the same text. The local proof keeps its own text.

## Acceptance + steps

- [x] Regression: the printed steps of a hand measure, run as printed with the address, one session name, the sign-in file and the click target filled in, take a base capture that counts → `tests/test_ui_base_steps.py::test_the_printed_hand_measure_steps_take_the_base_capture`; fixed files `.hooks/ui_base_steps.py` and `.hooks/ui_regress.py`
- [x] Logic: each step is one command, and the last one closes the session; the open command holds `<url>` with the route, in quotes; the sign-in file goes on the first command (#1756) → `tests/test_ui_base_steps.py::test_the_hand_measure_steps_are_commands`
- [x] Logic: the steps open the page of the last load: after a click with no load, a second open, a reload, a redirect and an open that changes only the part after the `#` (#1756) → `tests/test_ui_base_steps.py::test_the_printed_hand_measure_steps_take_the_base_capture` and `tests/test_ui_base_steps.py::test_the_steps_open_the_page_of_the_last_load`
- [x] Logic: the stored address keeps no private part and no part that the page removed → `tests/test_ui_base_steps.py::test_the_address_of_the_last_load_keeps_no_part_that_the_page_removed`
- [x] Logic: a change of the capture tool is no edit of the shared frame → `tests/test_ui_new_page.py::test_an_update_of_the_capture_tool_is_no_edit_of_the_shared_frame`
- [x] Logic: each kind of hand step is a command with a place for its target, and the text says that the record keeps none (#1756) → `tests/test_ui_base_steps.py::test_each_kind_of_hand_step_is_a_command`
- [x] Regression: a new page whose only findings are old faults of the shared footer passes: a finding in a shared header, nav or footer is old when the base capture of another route at the same width records it → `tests/test_ui_new_page.py::test_a_new_page_keeps_no_old_fault_of_the_shared_frame`; fixed files `.hooks/ui_new_page.py`, `.hooks/ui_regress.py`, `.hooks/ui_shape.py`, `.hooks/ui_spacing.py`, `.hooks/ui_motion.py`, `.hooks/ui_flash.py`, `.hooks/ui_measure.py` and `.hooks/look_skipped.py`
- [x] Logic: a fault that the change made in the shared frame stays refused: a branch that edits a file that the base holds, or a design file, keeps each finding → `tests/test_ui_new_page.py::test_a_branch_that_edits_a_held_file_keeps_each_finding`
- [x] Logic: the branch keeps each finding also when the edit is only in its commits, or moves a submodule → `tests/test_ui_new_page.py::test_a_committed_edit_that_the_checkout_took_back_keeps_each_finding` and `tests/test_ui_new_page.py::test_a_moved_submodule_keeps_each_finding`
- [x] Logic: a new page stays new after a merge of the base branch → `tests/test_ui_new_page.py::test_a_new_page_stays_new_after_the_branch_merged_its_base`
- [x] Logic: a finding of the reduced-motion run stays refused → `tests/test_ui_new_page.py::test_a_reduced_motion_fault_stays_refused`
- [x] Logic: a fault with other facts, at another width or in another part stays refused → `tests/test_ui_new_page.py::test_a_fault_with_other_facts_stays_refused`
- [x] Logic: a fault outside header, nav and footer stays refused → `tests/test_ui_new_page.py::test_a_fault_outside_header_nav_and_footer_stays_refused`
- [x] Logic: a second fault with the same facts as an old one stays refused → `tests/test_ui_new_page.py::test_a_second_fault_of_the_same_kind_stays_refused`
- [x] Logic: a page whose plan calls its route Existing keeps the base steps of its own route → `tests/test_ui_new_page.py::test_a_page_that_the_plan_does_not_call_new_keeps_its_own_base_step`
- [x] Logic: each page script finding of a listed rule notes its element → `tests/test_ui_new_page.py::test_every_page_script_finding_of_these_rules_keeps_its_element`
- [x] Logic: the refusal of a new page names another route to capture, never its own → `tests/test_ui_new_page.py::test_the_refusal_of_a_new_page_names_no_capture_of_its_own_route`
- [x] Logic: that step shows the same open menu as the head capture, and the refusal also names the faults of the page itself → `tests/test_ui_new_page.py::test_the_step_for_another_route_shows_the_same_open_menu` and `tests/test_ui_new_page.py::test_the_refusal_of_a_new_page_also_names_its_own_faults`
- [x] Logic: a capture marks the labels of the shared header, nav and footer, not those of page content, in a real browser, and the new page passes `look`'s old check → `tests/test_ui_new_page.py::test_a_new_page_passes_with_the_captures_of_a_real_browser`
- [x] Logic: `look` says that clean base captures of both pages would settle the difference and that it knows no exact step, only when a base capture is missing, and a stored Fail still compares equal (#1763) → `tests/test_look_old_drift.py::test_look_says_what_would_settle_a_drift_with_no_base_capture`

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c` each of the three faults showed on a new test before its fix. The printed steps of a hand measure did not run (3 cases failed). A new page kept the old footer fault (1 case failed). `look` printed the drift line and no word on a base capture (4 cases failed).
Execution: One builder. Order: this plan, the red tests of #1756 and #1479 (both change `.hooks/ui_regress.py`), the move of `_capture_step`, the two fixes, then the test and fix of #1763, then the record of the results. A second builder took over after a restart of the machine, with the fix of #1756 not committed, and checked it before the commit. A new reader then read the finished build, and its points were repaired. The independent review through `challenge` comes last.

## Risks + recovery

- A false pass for #1479: a finding is left out only when rule, label, part and each fact match a base capture, and the branch edits no held file. A second header of a new page that is outside `main`, `article`, `aside` and `section` counts as the shared one, so its fault passes when it has the name and facts of an old one.
- An Existing route that a `Surface: New` line also names is judged as new, so its refusal prints no base steps for its own route.
- A false refusal for #1479: a header or footer inside `main` or `section`, or a shared part that the branch draws with a new router entry, is not old.
- The capture tool changes (`ui_shape.py`, `ui_measure.py`): an installed project takes its base captures at the update commit, as for each release that changes the tool. A base capture from the old tool holds no marks, so its new page stays refused and gets the steps.
- Limit: the record holds no `back`, `forward` or `eval` between two steps, so steps that need one do not repeat the state. A private part of the address is left out of the printed `open` command.
- The base steps of a hand measure have new words. Tests that expect the old words change to the new ones.
- Recovery: revert the fix commits. A record with `shared_parts` is valid for the old code, which does not read it.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over `1e9c5b137`. The local copy of the CI red-test proof gives both Regression tests red before their fix, with no order fault (`bad: 0`). The test rows for the second reader's points gave 11 failed on the build before the repair; they pass now. The printed steps ran in a real browser against a small local page, for a hand step, an own window height, a start script, a target with quotes and a page that a link opened; each took a base capture that counts. The 96 test files that name a changed module gave 2984 passed and 5 failed. One was a test double with the old form of the page answer, repaired since. One sign-in test runs out of time now and then on this machine, on `develop` too (1 of 12 runs there, 2 of 13 here). Three of `tests/test_tool_environment.py` fail on `develop` on this machine too. `check --static` and `check --quick --base 1e9c5b137`: no gate failed. `check --shard rest`: the gates passed but for two that this change does not reach: `source-freshness` (this machine may not read other repositories) and `secrets-history` (a commit of another branch in the same Git folder).
Cost: `hook_work.py --base 1e9c5b137`: for stop, pre-push, session, guard and guard-sibling no count is above the base, and the CPU time is inside the control band.
Not checked: the independent review through `challenge` is still owed; no reader has read the last repair of the printed steps; the full test suite runs in CI; the printed steps of a new page are the plain capture form, and no test runs them as printed; no real site and no second machine.
E2E: N/A — no user journey; the tests run the printed commands and `browser capture` in a real browser.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: A refusal of a finding started one more Git process — `tests/test_look_branch_lazy.py::test_three_widths_share_the_ancestry_check` found it, and it stays. The refusal of a new page did not name a finding that is not of the shared frame — `tests/test_ui_new_page.py::test_a_new_page_passes_with_the_captures_of_a_real_browser` found it, and it stays. A type fault in a new test and an import layout fault showed after their commit — `None — ruff and pyrefly ran before any push and the commits were folded`. The second reader found faults that no test held: a lost pass after a merge, a wrong start page, broken quotes and a mark of another finding — the new rows of `tests/test_ui_new_page.py` and `tests/test_ui_base_steps.py`. A sign-in test failed under load — `None — outside cause, it passes alone`.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
