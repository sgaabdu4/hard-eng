# Release 2 step 2: find screen flashes in the browser measure run and refuse CI failure uploads that can hold a secret

Status: Ready
Parent: features/speed-release-2/PLAN.md

## Outcome + scope

The browser measure run finds a blank main area after an action, a shared frame redrawn with a visible gap, a page-level loading state on a revisit or after an action that keeps the path, and a control with no press style; the UX rules name the moments between screens; and a CI job that uploads browser test output on failure while it reads a secret is refused, on GitHub and GitLab. Non-goals: real iPhone timing, lazy route chunk checks, column edges, Bash rules, any agent hook change.

## Sources + coverage

Sources: N/A — this step covers the parent plan's step 2 rows; the parent lists the sources.

## Repository context

Owners:
- `.hooks/ui_measure.py`: `HOLD_SCRIPT` (init script of every page, the only script that runs between screens), `MEASURE_SCRIPT` (reads the log against `ACTIONS_JSON`, like `fetch-waterfall`), `LIMITS`, `FINDING_RULES`, `measure_verdict`; `hold_script_file` names the file by a hash of its text.
- `.hooks/capture_fresh.py` `TAKING_FILES` holds `ui_measure.py`: this step makes every installed capture stale once, so every edit to `ui_measure.py` in release 2 is in this step.
- `.agents/skills/he-plan/references/ux.md` (Design system line and the loading rule), `.agents/skills/e2e/references/browser.md`.
- CI workflows: `.hooks/ci_cache.py` (`mise_token_hits`, `_job_mise_token_hits`), `.hooks/whole_project.py` (`validate_whole_project`, `workflow_mise_token_hits`), `.hooks/workflow_blocking.py` (`line_of`); GitLab: the owner that reads `.gitlab-ci.yml` (`gitlab_ci.py` and its validator `_job_variable_hits`).
- Evidence: issue 851 and the design notes for it; a probe of 4 live pages (results under Decisions); the real leak: a GitLab job in an installed project uploaded `test-results/` on failure while its script read a password variable.
Same cause: see the parent plan.
Single source: Flash limits in `ui_measure.LIMITS`; finding rule names in `FINDING_RULES`; the browser-output path list and the secret-variable test each have one owner in `ci_cache.py`, used for GitHub and GitLab.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine):
- `blank-main`: main is `main` or `[role=main]`, else `body` (skip script and style text). Blank = no main element, or no non-space text and no img, svg, video, canvas or form field. The frame check keeps running while main is blank; "two frames" means two real animation frames in a row, not two log rows. A replaced main node that is already full is not blank.
- `frame-remount`: a top-level header, nav or footer removed and a bar with the same tag and text added after an action, with at least one animation frame between them (a visible gap). A same-frame swap is not a finding. A nav inside a header counts once. Limit: an entrance animation that replays with no gap is not found.
- `page-loading`: on a revisit of a seen path, or after an action that keeps the path, the main area shows a drawn `[aria-busy=true]`, `[role=progressbar]` or `progress`, and its text falls below 50% of its text before.
- `press-style`: a visible enabled button, `[role=button]`, button input, or button-like link (a link with a background, a border or a box shadow of its own) matches no readable `:active` rule that sets transform, scale, translate, rotate, opacity, background, box-shadow, filter, color or border color, outside `@media` that names hover or `pointer: fine`. A focus ring is not a press style. Probe on 4 live pages: static and real readings agreed on 29 of 29 measured controls; 28 of 30 controls lack a press style, so most installed UI projects get this finding on their next screen change.
- Fail closed: a session whose hold script has no frame log gets the existing "close the session and open the page again" refusal.
- CI secrets rule: refuse a step or job that uploads browser test output (`test-results/`, `playwright-report/`, `blob-report/`, traces, screenshots, videos) when it runs on failure or always (GitHub `failure()`, `always()`, `!cancelled()`; GitLab `when: on_failure` or `always`) in a job that reads a secret (GitHub `secrets.X` other than `GITHUB_TOKEN`; GitLab a `$NAME` or `${NAME}` that is not a predefined `CI_` or `GITLAB_` variable and not set in the job's own `variables`). The fix: remove the upload. A scrub step is not a pass.
Authority: see the parent plan.

## Acceptance + steps

Issue 851:
- [ ] An action that empties main for two frames is a blank main → `tests/test_ui_audit_guards.py::test_an_action_that_empties_main_for_two_frames_is_a_blank_main`.
- [ ] An action that keeps the old screen until the next is ready passes → `tests/test_ui_audit_guards.py::test_an_action_that_keeps_the_old_screen_until_the_next_is_ready_passes`.
- [ ] A replaced main that is already full is not blank → `tests/test_ui_audit_guards.py::test_a_replaced_main_that_is_already_full_is_not_blank`.
- [ ] A header redrawn with the same text on navigation is a frame remount → `tests/test_ui_audit_guards.py::test_a_header_redrawn_with_the_same_text_on_navigation_is_a_frame_remount`.
- [ ] A header swapped in the same frame passes → `tests/test_ui_audit_guards.py::test_a_header_swapped_in_the_same_frame_passes`.
- [ ] A revisit that replaces content with a loading state is found → `tests/test_ui_audit_guards.py::test_a_revisit_that_replaces_content_with_a_loading_state_is_found`.
- [ ] An action that keeps the path and shows a page-level loading state is found → `tests/test_ui_audit_guards.py::test_an_action_that_keeps_the_path_and_shows_a_loading_state_is_found`.
- [ ] A revisit that shows cached rows and refreshes in place passes → `tests/test_ui_audit_guards.py::test_a_revisit_that_shows_cached_rows_and_refreshes_in_place_passes`.
- [ ] A control with no press style is found, and an active rule that sets scale, is nested or sits in a layer counts, while one behind hover media does not → `tests/test_ui_audit_guards.py::test_press_style_reads_active_rules_as_a_phone_does`.
- [ ] A blank main finding fails the measure record that look reads → `tests/test_ui_audit_guards.py::test_a_blank_main_finding_fails_the_measure_record`.
- [ ] A session opened with the old hold script is refused → `tests/test_ui_audit_guards.py::test_a_session_opened_with_the_old_hold_script_is_refused`.
- [ ] The UX rules name the moments between screens → N/A — rule text in `.agents/skills/he-plan/references/ux.md` (route transitions, no blank frame, press feedback, reduced motion, cached rows refreshed in place, stable keys for polled lists, a Flutter shell route that stays mounted, the real iPhone limit), checked by a Writing Great Skills Reader check; `tests/test_skill_links.py` keeps the file under the size limit.
- [ ] A browser measure run of a fixture page keeps its time → N/A — a timing, not a test: `browser measure` on one fixture page, develop against the branch, recorded in Verification.

CI secrets:
- [ ] A failure upload of browser test output in a job that reads a secret is refused → `tests/test_ci_cache.py::test_a_failure_upload_of_browser_test_output_in_a_job_that_reads_a_secret_is_refused` (GitHub forms and the GitLab shape of the real leak).
- [ ] Hard Eng's own templates and a success upload of a signed build still pass → `tests/test_ci_cache.py::test_hard_eng_templates_and_a_signed_build_upload_pass`.

## Baseline + execution

Result: Passed
Evidence: see the parent plan.
Execution: One builder (Sonnet, high) in its own worktree from the step 1 head, failing tests first. Then a fresh GPT 6.2 Sol review.

## Risks + recovery

- Every installed capture is stale once after the update; the project captures again (about 20 minutes each).
- `press-style` finds most installed UI projects on their next screen change; the fix is one `:active` rule per control style.
- An entrance animation that replays without a gap, a lazy route chunk, and real iPhone timing stay unfound (stated limits).
- The CI rule misses a secret that a test reads from a file or from the process environment without a `$NAME` in the job text.

## ux_reference

N/A — no visible change in Hard Eng; the measure run reads project pages.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey in Hard Eng; the checks run on real pages in Chrome in the tests.
Real service: N/A — no outside service is called by the changed code.
Retro: Pending
