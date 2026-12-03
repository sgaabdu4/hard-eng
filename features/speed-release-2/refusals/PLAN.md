# Release 2 step 2: find screen flashes in the browser measure run and refuse CI failure uploads that can hold a secret

Status: Complete
Parent: features/speed-release-2/PLAN.md

## Outcome + scope

The browser measure run finds a blank main area after an action, a shared frame redrawn with a visible gap, a page-level loading state on a revisit or after an action that keeps the path, and a control with no press style; the UX rules name the moments between screens; and a CI job that uploads browser test output on failure while it reads a secret is refused, on GitHub and GitLab. Non-goals: real iPhone timing, lazy route chunk checks, column edges, Bash rules, any agent hook change.

## Sources + coverage

Sources: N/A — this step covers the parent plan's step 2 rows; the parent lists the sources.

## Repository context

Owners:
- `.hooks/ui_measure.py`: `HOLD_SCRIPT` (init script of every page, the only script that runs between screens), `MEASURE_SCRIPT` (reads the log against `ACTIONS_JSON`, like `fetch-waterfall`), `LIMITS`, `FINDING_RULES`, `measure_verdict`; `hold_script_file` names the file by a hash of its text.
- `.hooks/ui_flash.py` (new, because `ui_measure.py` reached the 1000-line limit): the frame log, the flash findings and the press-style reader, joined into `HOLD_SCRIPT` and `MEASURE_SCRIPT` by `ui_measure.py`.
- `.hooks/capture_fresh.py` `TAKING_FILES` holds `ui_measure.py` and now `ui_flash.py` (4 files): this step makes every installed capture stale once, so every edit to both files in release 2 is in this step.
- `.agents/skills/he-plan/references/ux.md` (Design system line and the loading rule), `.agents/skills/e2e/references/browser.md`.
- CI secrets rule: `.hooks/ci_secret_upload.py` (new, because `ci_cache.py` and `gitlab_ci.py` reached the line limit; `secret_upload_hits` for GitHub and GitLab), called by `.hooks/whole_project.py` `workflow_secret_upload_hits` inside `validate_whole_project`, so it reads every `.gitlab-ci.yml`, managed or not; the GitLab pipeline comes from `gitlab_ci.gitlab_pipeline`, the one GitLab YAML parse (`extends` deep-merged, `!reference` resolved); the GitLab predefined variable names are data in `ci_secret_upload.py`.
- Evidence: issue 851 and the design notes for it; a probe of 4 live pages (results under Decisions); the real leak: a GitLab job in an installed project uploaded `test-results/` on failure while its script read a password variable.
Same cause: `gitlab_ci._merge_job_layer` deep-merged only `variables` across `extends` (on `develop`, an escaped bug; the tests gate should have caught it): one recursive merge now serves every GitLab check that reads merged jobs; `!reference` and `default:` reads were searched and take whole values, as GitLab does. The review carry and capture causes: see the parent plan.
Single source: Flash limits in `ui_measure.LIMITS`; finding rule names in `FINDING_RULES`; the browser-output path list and the secret-variable test each have one owner in `ci_secret_upload.py`, used for GitHub and GitLab.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine):
- Flash checks judge changes inside one document; a link that loads a new document is not judged. The frame log wakes on added and removed nodes, text, and the `hidden`, `aria-busy`, `class`, `style` and `open` attributes; it judges visible text and visible media only. Findings name tags and masked paths, never bar or control text that holds an address.
- `blank-main`: main is `main` or `[role=main]`, else `body` (skip script and style text). Blank = no main element, or no visible non-space text and no visible img, svg, video, canvas or form field. The frame check keeps running while main is blank; "two frames" means two real animation frames in a row, not two log rows. A replaced main node that is already full is not blank.
- `frame-remount`: a top-level header, nav or footer removed and a bar with the same tag and text added after an action, with at least one animation frame between them (a visible gap) and within 1 s (`LIMITS`); a bar back after 1 s is not judged. A same-frame swap is not a finding. A nav inside a header counts once. Limit: an entrance animation that replays with no gap is not found.
- `page-loading`: on a revisit of a seen path, or after an action that keeps the path, the main area shows a drawn `[aria-busy=true]`, `[role=progressbar]` or `progress`, and its visible text falls below 50% of the path's last settled text (not its longest ever, so a filtered list refreshed in place passes). A busy marker present before the action does not hide a later page-level loading state, and an entry never spans two paths. The three flash findings belong to the States rule in `look`.
- `press-style`: a visible enabled button, `[role=button]`, button input, or button-like link (a link with a background, a border or a box shadow of its own) matches no readable `:active` rule that sets transform, scale, translate, rotate, opacity, background, box-shadow, filter, color or border color, outside `@media` that names hover or `pointer: fine`, and only where its media (of the rule, the stylesheet or the `@import`) applies at the measured width; `@media (hover: none)` and `pointer: coarse` count, because a phone applies them. A rule on a part of the control (`button:active > span`) counts, also inside one level of `:is()` or `:where()`. A focus ring is not a press style. Probe on 4 live pages: static and real readings agreed on 29 of 29 measured controls; 28 of 30 controls lack a press style, so most installed UI projects get this finding on their next screen change.
- Fail closed: a session whose hold script has no frame log gets the existing "close the session and open the page again" refusal.
- CI secrets rule: refuse a step or job that uploads browser test output (`test-results/`, `playwright-report/`, `blob-report/`, traces, screenshots, videos) when it runs on failure or always (GitHub: the upload step's own `if`, read with GitHub's status rules in any letter case, so `failure()`, `always()` and `!cancelled()` count while `success()`, `always() && success()` and `!failure()` do not; GitLab `when: on_failure` or `always`, from the job's own `artifacts` or else `default: artifacts`) in a job that reads a secret (GitHub: `secrets.X` or `secrets[...]` inside `${{ }}`, other than `GITHUB_TOKEN`; GitLab: a `$NAME`, `${NAME}` or `${#NAME}` that is not on GitLab's predefined list (179 names fetched from the GitLab docs on 2026-12-03; its 7 tokens, passwords and the token-bearing repository URL still count), not a shell name (`CI`, `HOME`, `PATH`, `PWD`, `USER`, `SHELL`, `TMPDIR`, `TERM`, `LANG`), not set in the global or job `variables`, and not assigned earlier in the same shell; `before_script` with `script` is one shell and `after_script` another; a job's own `before_script` or `after_script` replaces the default one, and `inherit: default` is honored). Path forms read: literal `path:` and `paths:` lines, a whole-workspace upload (`.`, `./`, `${{ github.workspace }}`), and GitHub `!` lines as excludes. The fix: remove the upload. A scrub step is not a pass.
Authority: see the parent plan.

## Acceptance + steps

Issue 851:
- [x] An action that empties main for two frames is a blank main → `tests/test_ui_flash_guards.py::test_an_action_that_empties_main_for_two_frames_is_a_blank_main`.
- [x] An action that keeps the old screen until the next is ready passes → `tests/test_ui_flash_guards.py::test_an_action_that_keeps_the_old_screen_until_the_next_is_ready_passes`.
- [x] A replaced main that is already full is not blank → `tests/test_ui_flash_guards.py::test_a_replaced_main_that_is_already_full_is_not_blank`.
- [x] A header redrawn with the same text on navigation is a frame remount → `tests/test_ui_flash_guards.py::test_a_header_redrawn_with_the_same_text_on_navigation_is_a_frame_remount`.
- [x] A header swapped in the same frame passes → `tests/test_ui_flash_guards.py::test_a_header_swapped_in_the_same_frame_passes`.
- [x] A revisit that replaces content with a loading state is found → `tests/test_ui_flash_guards.py::test_a_revisit_that_replaces_content_with_a_loading_state_is_found`.
- [x] An action that keeps the path and shows a page-level loading state is found → `tests/test_ui_flash_guards.py::test_an_action_that_keeps_the_path_and_shows_a_loading_state_is_found`.
- [x] A revisit that shows cached rows and refreshes in place passes → `tests/test_ui_flash_guards.py::test_a_revisit_that_shows_cached_rows_and_refreshes_in_place_passes`.
- [x] A control with no press style is found, and an active rule that sets scale, is nested or sits in a layer counts, while one behind hover media does not → `tests/test_ui_flash_guards.py::test_press_style_reads_active_rules_as_a_phone_does`.
- [x] A blank main finding fails the measure record that look reads → `tests/test_ui_flash_guards.py::test_a_blank_main_finding_fails_the_measure_record`.
- [x] A session opened with the old hold script is refused → `tests/test_ui_flash_guards.py::test_a_session_opened_with_the_old_hold_script_is_refused`.
- [x] The UX rules name the moments between screens → N/A — rule text in `.agents/skills/he-plan/references/ux.md` (route transitions, no blank frame, press feedback, reduced motion, cached rows refreshed in place, stable keys for polled lists, a Flutter shell route that stays mounted, the real iPhone limit), checked by a Writing Great Skills Reader check; `tests/test_skill_links.py` keeps the file under the size limit.
- [x] A browser measure run of a fixture page keeps its time → N/A — a timing, not a test: `browser measure` on one fixture page, develop against the branch, recorded in Verification.

CI secrets:
- [x] A failure upload of browser test output in a job that reads a secret is refused → `tests/test_ci_secret_upload.py::test_a_failure_upload_of_browser_test_output_in_a_job_that_reads_a_secret_is_refused` (GitHub forms); the GitLab shape of the real leak: `tests/test_ci_secret_upload.py::test_a_gitlab_job_that_uploads_browser_output_on_failure_while_it_reads_a_variable_is_refused`.
- [x] Hard Eng's own templates and a success upload of a signed build still pass → `tests/test_ci_secret_upload.py::test_hard_eng_templates_and_a_signed_build_upload_pass`.

Review round 1 (each test failed on the code before its fix):
- [x] A job merges every mapping of its extends parent → `tests/test_gitlab_ci.py::test_a_job_merges_every_mapping_of_its_extends_parent_and_a_list_replaces`.
- [x] An upload step is judged by its own condition with GitHub's status rules → `tests/test_ci_secret_upload.py::test_a_status_function_counts_in_any_letter_case`, `tests/test_ci_secret_upload.py::test_an_upload_that_runs_only_after_success_passes`, `tests/test_ci_secret_upload.py::test_a_job_condition_does_not_change_when_its_upload_step_runs`.
- [x] Secrets count only as reads inside expressions, also with a computed index → `tests/test_ci_secret_upload.py::test_a_secret_read_in_an_expression_counts_also_with_a_computed_index`, `tests/test_ci_secret_upload.py::test_secret_names_in_plain_text_are_not_a_read`.
- [x] Upload paths are read line by line → `tests/test_ci_secret_upload.py::test_a_whole_workspace_upload_counts_as_browser_output`, `tests/test_ci_secret_upload.py::test_a_path_that_only_excludes_browser_output_does_not_count`.
- [x] Only names on GitLab's predefined list are exempt → `tests/test_ci_secret_upload.py::test_a_gitlab_secret_or_a_project_name_with_a_gitlab_prefix_is_a_read`, `tests/test_ci_secret_upload.py::test_a_name_on_the_gitlab_predefined_list_is_not_a_read`.
- [x] A GitLab job is judged by the scripts and artifacts it really runs → `tests/test_ci_secret_upload.py::test_a_job_inherits_the_default_scripts_and_artifacts`, `tests/test_ci_secret_upload.py::test_a_job_that_replaces_or_refuses_a_default_is_not_judged_by_it`, `tests/test_ci_secret_upload.py::test_a_read_after_a_reset_or_in_the_other_script_still_counts`.
- [x] Hidden content counts neither as text nor toward the loading share → `tests/test_ui_flash_guards.py::test_hidden_content_counts_neither_as_text_nor_toward_the_loading_share`.
- [x] A change of hidden or aria-busy alone wakes the frame log → `tests/test_ui_flash_guards.py::test_a_change_of_hidden_or_aria_busy_alone_wakes_the_frame_log`.
- [x] A list filtered to one row and then refreshed in place passes → `tests/test_ui_flash_guards.py::test_a_list_filtered_to_one_row_and_then_refreshed_in_place_passes`.
- [x] A busy marker from before the click does not hide a later loading state → `tests/test_ui_flash_guards.py::test_a_busy_marker_from_before_the_click_does_not_hide_a_later_loading_state`.
- [x] No finding or record field holds an address from a bar, a path or a control → `tests/test_ui_flash_guards.py::test_no_finding_or_record_field_holds_an_address_from_a_bar_a_path_or_a_control`.
- [x] A screen flash finding fails the line of the rule that owns it → `tests/test_look_proof_kinds.py::test_a_screen_flash_finding_fails_the_line_of_the_rule_that_owns_it`.
- [x] A secret read in any letter case reaches the whole-project check → `tests/test_ci_secret_upload.py::test_a_matrix_selected_secret_read_in_any_letter_case_is_blocked_by_the_full_check` (review round 2).
- [x] A status function compared to a boolean is read as GitHub reads it → `tests/test_ci_secret_upload.py::test_a_status_function_compared_to_a_boolean_that_is_false_after_failure_passes`, `tests/test_ci_secret_upload.py::test_a_status_function_compared_to_a_boolean_that_is_true_after_failure_counts` (review round 2).
- [x] The stated limits are pinned → `tests/test_ci_secret_upload.py::test_a_one_command_assignment_is_read_as_setting_the_name_and_the_text_says_so`, `tests/test_ui_flash_guards.py::test_text_hidden_only_by_opacity_still_counts_as_text_and_is_no_blank_main`, `tests/test_ui_flash_guards.py::test_a_loading_state_that_is_already_below_the_share_before_the_action_is_not_found`, `tests/test_ui_flash_guards.py::test_a_header_back_after_the_window_and_a_link_to_a_new_document_are_not_judged`, `tests/test_ci_secret_upload.py::test_a_path_taken_from_a_computed_value_is_not_read`, `tests/test_ci_secret_upload.py::test_a_gitlab_artifacts_exclude_is_not_read`.

## Baseline + execution

Result: Passed
Evidence: see the parent plan.
Execution: One builder (Sonnet, high) in its own worktree from the step 1 head, failing tests first. Then a fresh GPT 6.2 Sol review.

## Risks + recovery

- Every installed capture is stale once after the update; the project captures again (about 20 minutes each).
- `press-style` finds most installed UI projects on their next screen change; the fix is one `:active` rule per control style.
- An entrance animation that replays without a gap, a lazy route chunk, and real iPhone timing stay unfound (stated limits).
- The CI rule misses a secret that a test reads from a file or from the process environment without a `$NAME` in the job text, a job from an `include:` file, upload paths taken from `env` or inputs, and GitLab `artifacts: exclude`. It over-reads `$X` inside single quotes and quoted heredocs, which only refuses more.
- A header that comes back after more than 1 s, a flash on a link that loads a new document, text hidden only by `opacity`, and a loading state already below the share before the action are not found (stated in ux.md and browser.md).
- The CI rule reads a one-command assignment (`NAME=value cmd`) as if it set the name for the rest of the shell, so a later read of that name is missed (stated in the refusal text). After review round 2, the shell text forms are fixed: further shell forms are limits, not new reads.

## ux_reference

N/A — no visible change in Hard Eng; the measure run reads project pages.

## Verification

Result: Passed
Evidence: Focused tests: every test file that reads a changed file passes (browser, look, UI, GitLab, CI, ux and skill-link files: 832, 131 and 508 passed in three runs at the fix-round head); the 11 first flash tests passed 5 runs in a row. Each new behaviour test failed on the code before its change; the two page-loading tests and the replaced-main guard were also proven by breaking each condition (the revisit branch, the same-path branch, a removed main counted as blank). Real project: on a sealed copy of the installed GitLab project with its real leaking job restored and the fix-round hooks, the whole-project rules (the function `check` calls) refused exactly that job, which keeps `test-results/` on failure and reads one project variable; with the project's own fix, no refusal; the full `check` command stopped first at that project's own plan check. Across all 22 installed projects on this Mac (76 CI files), the rule finds 0 jobs. Real tools: actionlint accepts 26 of 26 new GitHub inputs; the GitLab variable reader agrees with `bash -u` on 43 of 51 scripts, and the 8 others are reads bash does not flag (`${X:-d}`, `${X%...}`), over-reads of quoted text, and positional parameters; no offline GitLab tool reads `extends`, `default` and `inherit`, so those follow the GitLab docs; a real held press agrees with the press reader on 10 of 14 fixture controls, and the 4 others differ by design (hover-only rules, a script-made press, a cross-origin stylesheet). Timing: `browser measure` on one fixture page with one click, two fresh checkouts made the same way, compiled, 11 alternating runs: median 0.576 against 0.582 s and 0.567 against 0.567 s before the fix round, 0.567 against 0.579 s after it (runs on both sides range up to about 1.2 s). The frame sampler on a page with a script animation that moves 20 elements each frame: about 0.005 ms per sampled frame (0.7 ms over 300 frames). The page script on a public page with 238 CSS rules and 35 controls: 12.2 against 12.5 ms. Hook timing, 61 alternating runs after the fix round: quiet Stop 68.7 against 68.0 ms, session start 76.7 against 76.4 ms, the same modules loaded. CI time: the first 11 Chrome tests take 36.5 s in sequence and the 7 fix-round Chrome tests 3 to 6 s each, spread over 12 shards with parallel workers. Rule text: a Writing Great Skills Reader check in 2 rounds (9 sentences, then 2, all fixed); the States rules stay on one line of the UX list, which `plans.usability_lines` reads in full (16 of 16 rules). Static gates and `check --base origin/develop --plan-stage Ready --static` pass. The full Complete check runs alone on the final head before the push.
E2E: N/A — no user-facing journey in Hard Eng; the checks run on real pages in Chrome in the tests.
Real service: N/A — no outside service is called by the changed code.
Retro: The builder's timing showed 35 ms slower, from two checkouts made in different ways → fresh checkouts made the same way, recorded in Evidence. Three tests passed on the old code and had no proof that they catch a fault → each condition was broken on purpose, recorded in Evidence. The ux.md States line held about 12 rules in one sentence, and ux.md and browser.md disagreed on where the press check runs → the Reader check; the States rules are now short sentences, and browser.md lists the three click faults. The builder's plan Evidence line named local scratch paths → the paths were removed from the plan commit. Review round 1 (22 points): the nested States list stopped the UX rule reader, because after my rewrite only the link test ran → every later rule-text edit runs the test files of every reader of that file, and the States line keeps one bullet; the other points each have a failing-first test under Review round 1, and three misses are stated limits with tests that pin them. Review round 2 (6 points): the three wrong results (a refusal that `failure() == false` does not earn, an uppercase `SECRETS` read missed by the prefilter, a press rule inside `:is()`) each have a failing-first test; the three misses in shell text and page timing are stated limits, so the rule's forms stop growing. The step 1 merge was refused for a missing Delivery target line that the plan check passed → None — Hard Eng change in this release, recorded in the parent plan's Retro.

Delivery target: Merge
Delivery: Pending — required remote proof.
