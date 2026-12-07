# Fewer tokens per design review and per judge run

Status: Complete

## Outcome + scope

`look` sends the reviewer fewer tokens for each UI change, and no rule gets weaker. (1) An image whose `browser measure` record at the head holds findings is not sent to the reviewer. `look` writes the code Fails for it, says so, and gives it no read, so a clean read is still needed after the fix. (2) The prompt no longer holds `UI-LIBRARY.md`, which the full check owns (it keeps screens on library parts and the index current). The reviewer still gets `DESIGN.md` whole: no code check covers the token values for a mockup or a project without `ui_paths`, so the front matter stays. No copy of either file goes in the reviewer's folder: a real run read both copies at once (10,900 bytes), which gave the saving back. The cite check, the size limit and the design hash still read both files. (3) The questions that code already decides stay out of the prompt. The proof-kind table keeps Accessibility, Widths and the test rules away from the reviewer on a measured image; no further question has a recorded fact that code could decide. (4) `tests/agent_checks.py --judge` keeps each calibration control result that graded as expected, by the hash of its full prompt, the client, the model that the run reports and the effort, so a rerun with the same rubric text asks the judge only the cases whose inputs changed. (5) `browser measure` records the critique tells that computed styles show: the Inter font, a purple gradient, a coloured button glow, a serif headline with one italic word and four equal cards in one row. `look --critique` names each one that the project's `DESIGN.md` still bans with the starter Do's and Don'ts lines and stops before the model. A tell that `DESIGN.md` allows goes to the reviewer as before. The prompt keeps the whole Craft checklist on every target: the joined base's critique prompt carries that checklist whole, so the trim of the five tells on a clean record was dropped in the join. Non-goals: new measure findings (another branch adds them), the measured-values section, dispute changes, non-text contrast, clipping and width parity (no recorded fact holds them).

## Sources + coverage

Sources: N/A — the request is the maintainer's builder brief for research items 4 and 10 (data: the measured look and judge costs); no other source.

## Repository context

Owners: `.hooks/look.py` (`look_command`, `review`, `prompt_for`, `design_text`, `judged_design`), `.hooks/look_records.py` (`combined`, `owner_lines`, `code_fails`, `earlier_findings`, `failing_images`), `.hooks/ui_proof.py` (`measure_found`), `.hooks/look_critique.py`, `.hooks/ui_measure.py` (`measure_script`), `tests/agent_checks.py` (`judge_rubric`, `judge_grade`). New: `.hooks/look_skipped.py` (skipped images), `.hooks/ui_tells.py` (tell facts and checks), `tests/judge_cache.py`.
Same cause: N/A — token cuts, not a bug fix; the one fault found on the way (a skipped entry stopped the pass of the clean sent images) is fixed at its owner, `failing_images`.
Single source: the measure record at the head (`ui_proof.measure_found`) decides which images skip; `ui_tells.TELLS` names the tells for the page script and the critique; `judge_cache.Calibrated` owns the control key.

## Decisions + authorization

Blockers: None.
- Authorization: the maintainer's builder brief; build, no push.
- Decision: the fail-fast test is the existing owner, `measure_found` findings at the head; no second rule.
- Decision: only the library index leaves the prompt, because the full check owns it (`ui_whole.ui_findings_whole`); the `DESIGN.md` front matter stays, because `ui_tokens.token_findings` reads source code only and skips a mockup and a project without `ui_paths`.
- Decision: no paths or copies of the design files for the reviewer, against the brief's wording, because the measured run read the copies whole.
- Decision: a critique tell from code stops the critique before the model only while `DESIGN.md` bans it, as (1) does for look. Of 29 distinct design files on this Mac (63 files, duplicate checkouts counted once by content hash), 5 keep the starter ban lines and 4 allow a purple gradient, so a brand that allows a tell keeps its critique.

## Acceptance + steps

- [x] An image with measure findings is not sent to the reviewer, gets the code Fails and no read; the other images are still reviewed → `tests/test_look_fail_fast.py::test_only_the_images_without_findings_reach_the_reviewer` and `test_a_set_where_every_image_has_findings_never_starts_the_reviewer`; the record that code writes alone gives the plain not-clean refusal in both proof readers → `test_a_code_only_record_is_a_plain_refusal_in_both_proof_readers`.
- [x] A skipped image never gets a counted pass and is not held back at a later head; an earlier reviewer Fail on that picture is still rechecked after the fix → `tests/test_look_fail_fast.py::test_a_skipped_image_is_sent_once_its_findings_are_fixed`, `test_an_earlier_reviewer_fail_is_rechecked_after_a_skipped_run` and `test_the_first_read_after_a_skipped_run_is_the_open_read`.
- [x] With a skipped image first, the sent images keep their frames: the failing one gets no pass, the clean one gets its pass, and a dispute stages the right file → `tests/test_look_fail_fast.py::test_a_skipped_image_first_leaves_the_frames_of_the_sent_images_in_place`.
- [x] A judgement item on a clean-measured image still reaches the reviewer, and a code Fail on another image of the set still replaces the reviewer line of its rule → `tests/test_look_proof_kinds.py::test_a_measure_finding_fails_its_judged_rule_in_code` and `test_a_reviewer_fail_that_a_code_fail_replaces_is_still_rechecked_next_run`.
- [x] The prompt holds `DESIGN.md` whole, front matter too, and no `UI-LIBRARY.md` text, the folder holds only the images, and the cite check accepts a quote of the front matter → `tests/test_look_design_parts.py::test_the_prompt_holds_the_design_prose_and_the_folder_holds_only_the_images` and `test_a_design_system_fail_that_quotes_the_front_matter_counts`.
- [x] Accessibility, Widths and the test rules stay out of the prompt on a measured image → `tests/test_look_proof_kinds.py::test_the_prompt_holds_only_the_rules_with_a_judgement_kind` (already on the base; no new code).
- [x] A cached calibration control is not asked again; a changed rubric or another judge reruns it; a misgrade and the report grade are never cached → `tests/test_judge_cache.py::test_a_rerun_with_the_same_rubric_asks_only_the_report`, `test_a_changed_rubric_or_another_judge_asks_the_controls_again`, `test_a_misgraded_control_is_never_kept` and `test_without_a_cache_every_control_is_asked`; a model upgrade behind the same requested name asks the controls again → `test_the_cache_keys_on_the_model_the_run_reports`.
- [x] A banned recorded tell stops the critique before the model; an allowed tell goes to the reviewer with every tell; the measure records each tell and none on near misses → `tests/test_look_critique_tells.py::test_a_recorded_tell_stops_the_critique_before_the_model`, `test_a_tell_that_design_md_allows_goes_to_the_reviewer_with_every_tell` and `tests/test_ui_tells_browser.py::test_the_measure_records_each_tell_and_none_on_near_misses`; a mention of a tell that is not a negative line bans nothing → `tests/test_look_critique_tells.py::test_only_a_negative_starter_line_bans_a_tell`.
- [x] Tokens before and after on the same images: one `look`, one `look --dispute`, one `look --critique` → N/A — real reviewer runs, no test can hold them; numbers are in Verification.

## Baseline + execution

Result: Passed
Evidence: 2026-12-06, on the branch base 93725ec78 in its own checkout: `uv run pytest -q tests/test_look*.py tests/test_agent_checks.py tests/test_pre_push_look.py`, 615 passed in 814 s.
Execution: One builder, this session, in one checkout.

## Risks + recovery

The measure script does a little more work per capture (about 0.1 to 5 ms on a 1,244-element page). Revert a commit to undo its change.

Rule text checks before review: recorded once for all rule text of this branch in `features/agent-turns/PLAN.md` (Risks + recovery).

## ux_reference

N/A — no visible UI; hook and rule text only.

## Verification

Result: Passed
Evidence: 2026-12-06 on this branch. Focused tests: every `tests/test_look*.py` file, `test_agent_checks`, `test_judge_cache`, `test_pre_push_look`, `test_ui_tells_browser`, `test_look_reach_browser`, `test_ui_chosen_row`, and each test that names an edited rule file (`test_agent_doc_cases`, `test_browser`, `test_capture_freshness`, `test_planning_handoffs`, `test_trello_pictures`, `test_ui_flash_guards`, `test_ui_pages`, `test_ui_text_rows`, `test_skill_links`): 939 passed in 1,310 s. Most new tests failed first on the code before their change; the browser tells test failed on the base with `KeyError: 'tells'`. These passed on their first run and are guards, not failing-first proof: `test_a_skipped_image_is_sent_once_its_findings_are_fixed`, `test_the_first_read_after_a_skipped_run_is_the_open_read`, `test_a_code_only_record_is_a_plain_refusal_in_both_proof_readers`, `test_a_design_system_fail_that_quotes_the_front_matter_counts`, `test_a_target_with_no_tells_record_keeps_the_tells_in_the_prompt`, `test_a_tell_that_design_md_allows_goes_to_the_reviewer_with_every_tell`, and the five positive rows of `test_only_a_negative_starter_line_bans_a_tell`. Static gates (format, lint, complexity, annotations, types, dead code, duplicates, declarations, actionlint, zizmor, shellcheck, shipped checks, vulnerabilities): all pass. `hot-paths` on the touched hook files: 0 findings. The performance Semgrep rules on the touched hook files: 0 findings. Importing `look` and `look_records` at 4bfdda67f (compiled, interleaved, 30 runs, four rounds on a busy Mac): base 104.1, 94.2, 99.2 and 112.8 ms, new 104.0, 96.4, 96.3 and 109.5 ms, so no change beyond noise. The page measure script on a 1,244-element page (50 runs each, three rounds): base 80.8, 82.8 and 83.9 ms, new 86.0, 83.4 and 84.0 ms; on 21- and 34-element pages both sides are about 6 ms.
Tokens: Codex reviewer, a scratch project with a synthetic 7 KB `DESIGN.md` and 3.7 KB `UI-LIBRARY.md`, the same image bytes on both sides. The after runs used the hooks at f2ded02eb; later commits changed the design cut, the ban match and frame mapping, not the skip or the stop. `look` on a page whose captures have a measure finding: 138,967 tokens before, 0 after (no reviewer run). `look` on a clean page: the prompt goes from 30,188 to 26,546 bytes; a first measured pair (with the front matter also cut, 25,780 bytes) took the first-turn input from 23,846 to 22,587 tokens, so the final cut is about 1,040 tokens for each turn (estimated from that pair). Whole-run totals ran from 52 K to 172 K tokens on both sides, set by the number of reviewer turns (2 to 6), so they prove nothing either way. Over the 29 distinct design files on this Mac, 10 have a `UI-LIBRARY.md`; the median cut there is about 3,400 bytes for each turn, and 0 elsewhere. `look --dispute`: 50,801 before, 50,935 after (no change made). `look --critique` on targets with tells that `DESIGN.md` bans: 134,749 before, 0 after; the before project's `DESIGN.md` had no ban lines, and on such a file the cost stays the same; with an allowed tell the prompt is byte for byte the same (1,007 bytes); with clean records on every target it is 895 bytes. Judge: the 11 calibration controls cost 176,092 Codex tokens for one run, all graded as expected; a rerun with the same rubric asks none of them.
Reader: a fresh reader checked the changed rule lines; its three fixes are applied and its second read found nothing to fix.
Not checked: a Claude or agy reviewer; a real `--judge` rerun with the cache; the Claude and Codex judge cases on the changed rule text; a real critique on the clean path; the full suite (CI runs it).
E2E: N/A — no user journey; the real reviewer runs above are the end-to-end proof.
Real service: N/A — no outside service.
Retro: (1) No escaped bug on the base branch. (2) A prompt cut needs one real reviewer run before it counts: copies of the design files in the folder were read whole and gave the saving back. (3) Whole-run token totals follow the turn count, so compare prompt bytes and first-turn input on the same images. (4) A rule that reads a project file must match its exact form: a ban matched by mention would have stopped the critique of the 4 of 29 distinct local design files that allow a purple gradient. Count such files by content hash: duplicate checkouts inflated the first count. (5) A field that marks an entry as not read must be left out of every reader that maps frames, not only the first one found (`earlier_findings`, then `failing_images`).
