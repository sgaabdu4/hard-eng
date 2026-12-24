# Captures carry further: repository files, comment edits of the capture tool, design text, and a stale server (#1516, #1517)

Status: Ready

## Outcome + scope

A capture stays valid over a change that gives it nothing new, and does not count when the server shows another build. Non-goals: a base capture that stays valid over backend, package or asset files; a map from a page to its files; places 1 and 2 of #1516.
Journeys: N/A — no person uses a screen here; an agent runs `browser capture` and reads the check text.

## Sources + coverage

Sources: issue 1516, read in full; issue 1517 with its comment, read in full; the coordinator's brief, read in full; the coordinator's list of open parts, read in full; the plan of the earlier change for these issues, read in full
Reviewer: a second reader still reads it; the coordinator thread does that at the end.
Deliverables: None

- #1516 place 3, a base capture after a rebase, the safe half: In scope — a commit that changes only repository files that no build or server reads keeps a capture
- #1516 place 3, backend, package, config and asset files: Later — user (the owner's coordinator), the list of open parts of 24 December 2026, row for place 3: only the safe half is built and the rest is a note
- #1516 place 4, a change to a capture tool file: In scope — a commit that changes only a comment or a docstring of a capture tool file keeps the capture
- #1516 place 5, an edit of DESIGN.md or UI-LIBRARY.md: In scope — an edit of DESIGN.md below its front matter, or of UI-LIBRARY.md, keeps a capture
- #1517 point 2, a server that still serves an older build: In scope — With `browser.build_meta` set, a page that shows another build gives no image and no record
- #1516, "Each narrower rule needs a near-miss test": In scope — a change of the code of a capture tool file, in the page script or in the Python around it, refuses the carried capture

## Repository context

Owners: `.hooks/capture_fresh.py` (which files can change a screen, whether a record counts at a commit); `.hooks/ui_measure.py` and `.hooks/browser_states.py` (the two places that write a record); `.hooks/browser.py` (`shoot_page`, which keeps an image); `.hooks/ui_scale.py` (the one reader of DESIGN.md in a capture)
Same cause: the earlier change for #1517 and #1516 added `app_loaded`, the search for a file that only its name makes screen-neutral, and it helped. This change gives the new neutral files to the same search. The other places of #1516 are places 1 and 2, done there.
Single source: "can this file change the screen" stays in `capture_fresh.screen_changes`; the record's own inputs are written by `capture_fresh.capture_inputs`, which both record writers call. Searched `.hooks` for `engine_pins`, `screen_neutral`, `design_scale` and `TAKING_FILES`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1517 and #1516, their review and their merge into `develop`, and says "Decide design questions yourself".
Decision: place 3 takes a closed list of files that no build and no server reads by custom: editor, formatter and repository settings, license files, and `.github/`, `.vscode/` and `.idea/`. A name search alone cannot prove that a file is not loaded: a framework loads pages, migrations, settings, assets and packages with no name. So the search is only a second guard on the list, and a file under `ui_paths` is never in it.
Decision: a record stores a hash of the code of all capture tool files that ran, not of the page script alone. The Python side picks, filters and names values, so an equal page script does not prove equal values. The hash covers the page scripts, which are texts in that code, and leaves out comments, docstrings and layout.
Decision: a record stores a hash of the front matter of DESIGN.md. It holds each value that the capture hands to the page script, and it is the part that a build makes theme files from. The text below it is prose. With no front matter, the hash covers the whole file.
Decision: no capture reads UI-LIBRARY.md, so only a record with these new fields carries over its edit.
Decision: DESIGN.md and UI-LIBRARY.md carry only when the app does not load them, by the same search as for other Markdown files.
Decision: the setting is `browser.build_meta` in `hard-eng.gates.json`, the name of a meta tag whose content is the commit id, whole or its first 7 characters or more. An older release ignores a key that it does not know under `browser`.
Decision: with the setting, a page served over HTTP that shows no such tag is refused, because a server from before the tag would pass. A `file:` page with no tag passes, so an HTML mock still works.
Decision: the build check is part of the capture, not of the later check, so a record needs no new field for it and a record from before the setting counts as before.

## Acceptance + steps

- [ ] Regression: a commit that changes only a comment or a docstring of a capture tool file keeps the capture → `tests/test_capture_carry.py::test_a_comment_edit_of_a_capture_tool_file_keeps_the_capture`; fixed file `.hooks/capture_fresh.py`
- [ ] Logic: a change of the code of a capture tool file, in the page script or in the Python around it, refuses the carried capture → `tests/test_capture_carry.py::test_a_code_edit_of_a_capture_tool_file_refuses_the_carried_capture`
- [ ] Logic: a capture tool file under `ui_paths`, and a record with no code hash, are judged as before → `tests/test_capture_carry.py::test_a_comment_edit_still_refuses_where_the_rule_cannot_hold`
- [ ] Logic: no capture tool file reads its own docstring → `tests/test_capture_carry.py::test_no_capture_tool_file_reads_a_docstring`
- [ ] Logic: an edit of DESIGN.md below its front matter, or of UI-LIBRARY.md, keeps a capture → `tests/test_capture_carry.py::test_a_design_text_edit_keeps_the_capture`
- [ ] Logic: a changed value of DESIGN.md, a design file that app code names, one under `ui_paths`, and a record with no design hash refuse the carried capture → `tests/test_capture_carry.py::test_a_design_edit_that_can_change_the_capture_refuses_it`
- [ ] Logic: a commit that changes only repository files that no build or server reads keeps a capture, also a base capture after the base moved → `tests/test_capture_carry.py::test_a_repository_file_change_keeps_the_capture`
- [ ] Logic: a backend, package or asset file, such a repository file that app code names, and one under `ui_paths` refuse the carried capture → `tests/test_capture_carry.py::test_a_file_that_the_app_can_load_refuses_the_carried_capture`
- [ ] With `browser.build_meta` set, a page that shows another build gives no image and no record → `tests/test_capture_build_stamp.py::test_a_page_of_another_build_gives_no_capture`
- [ ] With the setting, a page that shows the commit of the checkout, and without it any page, is captured as before → `tests/test_capture_build_stamp.py::test_a_page_of_this_build_is_captured`
- [ ] Logic: with the setting, a `file:` page with no tag passes and an HTTP page with no tag is refused → `tests/test_capture_build_stamp.py::test_only_a_file_page_may_show_no_build`
- [ ] The rule text states which changes need a new capture and the new setting, and an agent case asks an agent to apply them → N/A — only a real agent run proves it, and that run is owed

## Baseline + execution

Result: Pending
Evidence: [TODO: Starting command + actual result]
Execution: One builder. Order: this plan, then for place 4, place 5, place 3 and #1517 a red test and its fix, then the rule text, then the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A build can read DESIGN.md through a script that no code file names, and write a theme file that Git ignores. The token check keeps DESIGN.md and the token files equal, so a change of a value needs a change of a token file, which refuses the capture.
- The build tag proves the commit that the server started from, not that it reloaded each later edit.
- A code file that names DESIGN.md, also in a comment, keeps each edit of it stale.
- The change edits capture tool files. An update that brings it makes each older capture stale one time.
- Recovery: revert the commits. An older release ignores the new record fields and the new setting.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: [TODO: Actual commands/results + limits before Complete]
E2E: N/A — no user journey; the tests run the capture record, the checks and the browser command.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
