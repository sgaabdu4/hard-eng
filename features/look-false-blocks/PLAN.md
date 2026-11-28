# Look and ship: six false findings and false blocks

Status: Complete

## Outcome + scope

Six faults gave a false finding in `look` or a false block in `ship`. Each is fixed at its owner, in its own commit, with a failing test first. (1) A capture moves the pointer off the page before it measures, so a hover fill from an earlier click stays out of the image; after a `hover` or `mouse move` step the pointer stays, so the tooltip or menu that step opened stays in the image, and a later click, tap, drag or new page moves it away. (2) The capture record holds the image height and the screen height, and the `look` prompt gives both for each image, so a tall image is not read as a cut one. (4) The capture record holds the verbs of the steps taken on the page since it loaded (never the typed text, which can be personal data), and the prompt names them for an image taken after steps. (3) A `[judgement]` item that says a control is too small to tap is refused, also in the wordings `under the tap minimum`, `tap target is below the minimum` and `touch size is less than the floor`, and must be written as a `[tap]` item, so code checks it against the measured size; a true small control still fails, and a note about a gap, spacing or an overlap stays a judgement. (5) Challenge and look records live in the repository's shared Git folder (`git rev-parse --git-common-dir`), so removing the task worktree keeps them. (7) A file that a Hard Eng update installs (`maybe_installed`) is never a screen file for UI evidence, so `ship --stage delivered` asks no Before and After for an update PR. A PR that also changes a project screen file still needs it. The seventh item of the request, a prose fix to an old Complete plan, did not reproduce and changed no code. Non-goals: new check rows, changed measured limits.

## Sources + coverage

Sources: N/A — a read of the code on `main` named seven faults; each was proved red here first, and one did not reproduce.

## Repository context

Owners: `.hooks/browser.py` (`shoot_page`), `.hooks/ui_measure.py` (`write_record`), `.hooks/look.py` (`capture_note`, `NOTES_SECTION`), `.hooks/look_records.py` (`image_keys`), `.hooks/look_facts.py` (`TRIGGER`), `.hooks/look_answer.py` (`CLAIM_NOTES`), `.hooks/challenge.py` (`store`), `.hooks/ui_proof.py` (`matches`, `file_names`).
Same cause: items 2 and 4 share one record and one prompt section. Items 3's trigger joins the three that exist (radius, align, gap). Item 5: every reader of the stores goes through `challenge.store`; `plan_controls` already reads the folder of each worktree, so an older mockup record is still read there. A task in a linked worktree loses carried look records once and runs `look` again; carry, earlier findings and earlier reviews match by image key or by ancestor of the head, so the shared folder leaks no finding to another branch. The ship record (`hard-eng/ship`) stays per worktree, because the merge hook reads it in the checkout that ran `ship ready`; `delivered` does not read it. Item 7: `matches` is the one owner of "a UI file", so the PR text check, `ship` and the local check all agree; the check for an installed path is by path only (`maybe_installed`), not by the proof of a verified update (`update_written`), because the proof needs a network call. The fault shows only when `ui_paths` matches an installed path.
Single source: `maybe_installed` stays the one list of installed paths; `file_names` filters by `matches`, so the import of `update` happens only for a file that already matches `ui_paths`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The coordinator merges through ship. Hard Eng design calls are the maintainer's agent's (AGENTS.md); this PR changes no check row and no measured limit.

## Acceptance + steps

- [x] After a click, `browser measure` keeps no hover fill in the image → `tests/test_browser_hover.py::test_measure_keeps_no_hover_fill_after_a_click`.
- [x] After a `hover` or `mouse move` step the pointer stays, so a tooltip stays in the image, and a later click or a new page moves it away → `tests/test_browser_hover.py::test_measure_keeps_the_tooltip_that_a_hover_step_opened`, `tests/test_browser_hover.py::test_measure_drops_the_tooltip_once_a_later_step_moves_the_pointer` and `tests/test_browser_hover.py::test_the_pointer_note_follows_the_last_step_that_moves_it`.
- [x] The capture record holds the image height and the screen height, and the prompt gives both for each image → `tests/test_capture_notes.py::test_a_capture_record_holds_the_image_and_screen_height` and `tests/test_capture_notes.py::test_the_prompt_gives_the_reviewer_each_image_and_screen_height`.
- [x] The record holds the verbs of the steps since the page loaded, a fresh capture holds none, and the prompt names them for an image taken after steps → `tests/test_capture_notes.py::test_a_capture_record_holds_the_steps_taken_on_the_page` and `tests/test_capture_notes.py::test_the_prompt_names_the_steps_that_led_to_a_changed_image`.
- [x] A `[judgement]` tap-size claim on a keyed control is refused, a `[tap]` claim that the size disproves passes, and a true small control still fails → `tests/test_look_claims.py::test_a_tap_size_claim_is_checked_against_the_size_of_its_control`.
- [x] A tap-size claim in other words (`under the tap minimum`, `tap target is below the minimum`, `touch size is less than the floor`) is refused, a note with a size number is refused by the number rule, and a note about an overlap, a gap or spacing stays a judgement → `tests/test_look_claims.py::test_a_tap_size_claim_in_other_words_is_refused_and_a_spacing_note_is_not`.
- [x] A record made in a task worktree is read from the main checkout after the worktree is removed → `tests/test_record_store_shared.py::test_a_record_made_in_a_task_worktree_outlives_it`.
- [x] A Fail record of another branch gives no recheck item, and a later commit of the same branch does → `tests/test_record_store_shared.py::test_a_fail_record_of_another_branch_is_no_recheck_item`.
- [x] `delivered` asks no screen evidence for an installed file, and still asks it for an installed file with a project screen file → `tests/test_delivered_update_pr.py::test_delivered_asks_no_screen_evidence_for_installed_files_only` and `tests/test_delivered_update_pr.py::test_delivered_still_asks_screen_evidence_for_an_installed_and_a_project_screen_file`.
- [x] A prose fix to an old Complete plan needs no captures → N/A — not reproduced at `validate_plans`, `validate_suppressions`, `validate_local_ui_proof` and `ship_problem`, because the local check returns early when no `ui_paths` file changed; no code changed.

## Baseline + execution

Result: Passed
Evidence: 2026-11-28, develop 5f480ad4 passed CI (`hard-eng`, `hard-eng-checks`, `hard-eng-tests 1` to `6`, `canary`, `pr text`). Before each fix its new test failed: hover pixel was the hover colour; `viewport_height` and `steps` were missing from the record; the tap claim returned `findings`; the record was missing from the shared folder; `delivered` raised the UI evidence refusal for an installed file.
Execution: One builder, this session.

## Risks + recovery

Item 1 moves the pointer to (-1, -1), outside every element, so a capture shows the page at rest, unless the last pointer step of the session was a `hover` or a `mouse move`; that is noted in a small file beside the action log and cleared by a click, tap, drag, mouse button, new page or `close`. A page opened by a step that bypasses `browser` shows no note, so its pointer moves away. Item 4 notes verbs only, not text, because typed text can be personal data. The capture notes join the image key, so a record made before this change no longer carries to a new head once; `look` runs again. A tap trigger that is too wide refuses a note that only mentions tapping; the refusal names the exact form to write, and a note that names a gap, spacing or an overlap is never read as a size claim. Item 7 treats every path under the installed prefixes as no screen file, for all PRs; a project that keeps its own screen files there would skip UI evidence for them, and the update owns those paths. Undo: revert the PR's commits.

## ux_reference

N/A — check messages and command output only; no visible UI.

## Verification

Result: Passed
Evidence: 628 focused tests passed (the 7 new test files and the look, browser, ship, plan and challenge tests next to them). Static gates pass: format, lint, complexity, annotations, types, dead-code, Semgrep. `hot-paths` reports 0 findings. Item 6 was probed at four entries and not reproduced.
Review: fresh reviews of 2d6fdeea and 20adcd64 found seven items, and the coordinator's review of the PR found two cases that were declined. Fixed: the tap trigger matched any note that names a tap target, so a note about an overlap was refused; it now matches only a size claim (`tests/test_look_claims.py::test_a_tap_size_claim_is_checked_against_the_size_of_its_control`). Fixed after the coordinator's review: the pointer stays after a `hover` or `mouse move` step, and a tap claim in other words is refused. Fixed after the next review: the pointer note reads past plain flags such as `--json`; a note that a tap target extends below a dialog edge is no size claim, because the words after `below` must name a limit; a gap or overlap word exempts the `below`, `under` and `hard to tap` forms, not a plain `too small to tap`, and a modifier such as `WCAG` may stand before `minimum`, and an explicit `too small` later in the same note still counts (`tests/test_look_claims.py::test_a_tap_size_claim_in_other_words_is_refused_and_a_spacing_note_is_not`, `tests/test_browser_hover.py::test_a_plain_flag_beside_the_step_is_read_past`). The rest are declined below.
Review declined: Sharing the record store lets a clean review of a sibling branch carry over an unresolved finding of the current branch :: carry needs byte-equal images and equal measured values, design and scope, so that verdict judged the same inputs; one worktree could always carry across branches, and a carry after a rebase needs it.
Review declined: Two byte-equal full-page images taken at different screen heights get the same capture note :: far-fetched, and the measured values use the same lookup by image bytes.
Review declined: A menu that a click opens and a pointer exit closes is captured closed :: item 1 asks for the pointer to leave a clicked row, so its hover fill stays out of the image; a page that shows a menu on pointer exit rules is shown with a `hover` step, which keeps the pointer, and a click-open menu that closes on pointer exit is rare and not a state a reader holds the pointer in.
Review declined: A click that fails on a stale selector clears the pointer note before the browser runs it :: the note, like the action log beside it, is written before the step runs because the step replaces this process; a failed step is a faulty proof run that the agent repeats, and the next hover step sets the note again.
Review declined: A layout note such as `the tap target extends below the dialog height limit` reads as a size claim :: the form allows up to two modifier words before a limit word so that `below the WCAG minimum` is refused; a layout phrase that ends in `limit` or `minimum` is rare, the refusal names the `[tap]` form, and a contrived phrase is outside the documented wordings.
Review declined: A note that names an overlap as the cause and also says `too small to tap` is refused as a size claim :: an explicit size phrase is a size claim by the documented form; the opposite finding on the previous head (an explicit size phrase dropped because the note also names a gap) was fixed, and both cannot hold; the refusal names the `[tap]` form, and a note with two causes is written as two items.
Review declined: A failed input step appears as `after click` in the capture note :: the note gives only a verb as context, and the action log is the existing owner of that record.
E2E: N/A — no user journey changes; the browser tests drive a real browser through `browser measure`.
Real service: N/A — the change calls no outside service.
Retro: (1) a read of the code with no second check named a fault that did not exist, so each item was proved red first and one was dropped → `tests/test_record_store_shared.py::test_a_fail_record_of_another_branch_is_no_recheck_item` holds the shared-store case that the first read missed.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
