# Release 2: carry reviews across Hard Eng updates, test in a far-off time zone, and find screen flashes

Status: Complete

## Outcome + scope

Installed projects lose fewer review rounds to Hard Eng updates, find clock and time zone faults in their own test runs, and get screen flash findings (issue 851) from the existing browser measure run. Two steps, two PRs to `develop`, one release to `main`. Non-goals: a generated bump job, a GitLab package cache, column edge checks, and any agent hook that gets slower.

## Sources + coverage

Sources: maintainer request in this session (2026-12-03, "go" on the release 2 list in the report after release 1) read in full; the session's findings list built from three client threads, read in full; public issue 851 read in full.
Reviewer: A second reader read only the two request files, the findings list, issue 851 (body and comment) and this plan with step 1. It found: 5 missing items (two faults of 2026-12-03 with no row; the issue 851 UX rule; five more issue 851 parts; the clock rule, scan and locale; the real iPhone limit), now each a row; 4 additions (the Dependabot next step, the client notice, two carry details, the project zone winning): the zone now always applies, the notice cites the release cadence rule, the carry details stay as parts of the carry, the next step stays as the reason for moving the bump job; 4 clashes with the findings (the GitLab saving was reported, the bump job was planned as generated, the static fallback scan, held items without a target): each row now states the evidence and a target; 3 speed gaps: the session start test and a measure-run time line are added, and the zone count bounds the client rounds.
Deliverables: None

- Review record carried across a Hard Eng-only rebase: In scope — A clean review carries across a rebase onto a base that gained only Hard Eng files
- Review asked again at the branch point after a clean round: In scope — A base at the branch point shows the finished review and opens no request
- Test time zone: In scope — A tests gate runs in a far-off zone
- Issue 851, empty main area after an action: In scope — An action that empties main for two frames is a blank main
- Issue 851, shared frame redrawn on navigation: In scope — A header redrawn with the same text on navigation is a frame remount
- Issue 851, loading state on a revisit: In scope — A revisit that replaces content with a loading state is found
- Issue 851, UX rule for the moments between screens (route transitions, no blank frame, press feedback, reduced motion, cached rows refreshed in place, stable keys for polled lists, a Flutter shell route that stays mounted): In scope — The UX rules name the moments between screens
- Issue 851, a mutation shows no page-level loading state: In scope — An action that keeps the path and shows a page-level loading state is found
- Issue 851, `look` reviews the moments between screens: In scope — A blank main finding fails the measure record that look reads
- Issue 851, no press style: In scope — A control with no press style is found, and an active rule that sets scale, is nested or sits in a layer counts, while one behind hover media does not
- Issue 851, lazy route chunk fallback: Proposal — not covered by a check: the request hold delays fetch and XHR, not script chunks, and a static `fallback={null}` scan fires on boundaries inside a page too; the UX rule names it; the PR says "Refs #851", not "Fixes"; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Issue 851, polled lists keep stable keys and Flutter keeps its shell mounted: Proposal — rule text only, no check: the browser run sees a list redraw but cannot tell a needed redraw from a key fault, and the measure run covers web pages only; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Real iPhone Safari timing: Proposal — stated limit: no desktop or emulated browser run proves real iPhone Safari timing; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Clock and time zone rule for tests: In scope — The testing rules name clock, zone and locale faults
- A pattern scan for the real clock in tests: Proposal — not built: a scan for `now()` in tests fires on correct uses too; the far-off zone run finds zone faults only while the UTC+14 date differs from the UTC date (10:00 to 24:00 UTC), and the testing rule tells each test to set its own clock and zone; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Locale faults ("Sept" against "Sep"): Proposal — rule text only: Node and Bun format the same locale differently, and no zone or locale setting catches it; the testing rule says to pin the format through one helper; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Canary install log (one macOS hang on 2026-12-03): Proposal — does not join: release 2 changes no canary code; the step before the next rerun is a per-tool install log; yes — user, request line "join only where a release 2 change touches the same code"
- Ship record kept per checkout: Proposal — does not join: release 2 changes no ship or merge guard code; yes — user, request line "join only where a release 2 change touches the same code"
- Daily bump job: Proposal — moved to a later release, not dropped (the earlier note planned it as generated by default; new evidence changed that): a bump PR that GitHub Actions opens starts no checks and needs a plan, so the generated job would add a red PR and remove no round; the next step is a Dependabot trial on one project with a daily schedule and a 2-day cooldown, after the runner label it waits for is fixed; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- GitLab package cache: Proposal — not built: the client thread reported 6.7 min cut to 92 s with a project cache, but the one installed GitLab project keeps its own CI file (no managed marker, no `cache:` block today), so a template cache reaches 0 projects; Hard Eng has not measured the saving in its own template; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Secrets in CI failure files: In scope — A failure upload of browser test output in a job that reads a secret is refused
- Bash rules (broad kill, `git reset --hard`, `git clean`, record writes, local production deploys): Proposal — moved to a later release: on a replay of 95,694 real session commands, real slow-path commands got 0.6 to 3 ms slower, about 20 of 367 refusals were wrong (`pkill -P`, reads of the gate time file), the perl time-limit wrapper hid wrapped forms, and the deploy list missed live forms (`wrangler versions deploy`, `wrangler secret put`) while it refused a bare `vercel`, which is a preview; the fix list is in the findings; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Column edge alignment: Proposal — not in this release: not on the approved list; it edits `ui_measure.py`, so a later change costs every installed project one more recapture; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call

## Repository context

Owners:
- Review records: `.hooks/challenge.py` (`store`, `earlier_reviews`, `reviewed_by`, `_has_clean_challenge`), `.hooks/challenge_host.py` (`finished`, `shown`, `host_review`); installed-file test: `.hooks/update.py` (`maybe_installed`, `RULE_FILES`); rule links: `.hooks/rule_files.py` (`link_targets`).
- Test gate environment: `.hooks/gitleaks_scan.py` (`run_gate_command`).
- Browser measure: `.hooks/ui_measure.py` (`HOLD_SCRIPT`, `MEASURE_SCRIPT`, `LIMITS`, `FINDING_RULES`) and `.hooks/ui_flash.py` (frame log, flash findings, press-style reader); capture freshness: `.hooks/capture_fresh.py` (`TAKING_FILES`). CI secrets rule: `.hooks/ci_secret_upload.py`, called from `.hooks/whole_project.py`.
Same cause: Proof lost on a Hard Eng update has three owners: look records (carried since release 1), captures (`TAKING_FILES`, release 1 dropped `bun_reach.py`) and the review record (this release). The review carry copies the look carry's rule: content keys, clean records only.
Single source: Review inputs: the carry reads `update.RULE_FILES` and the links of `AGENTS.md` and the code-review references at the new base through `rule_files.link_targets`, so the input list has one owner and cannot drift. Test zone: one value in `gitleaks_scan.run_gate_command`; no template copies. Flash limits: `ui_measure.LIMITS`.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine, per the maintainer's standing rule that Hard Eng design is Claude's call):
- Step 1 `carry-and-zone`: review carry, the branch-point fault, the test zone. No screen files; it starts now.
- Step 2 `refusals`: the issue 851 checks, all edits to `ui_measure.py` in one change, because each edit makes every installed capture stale once (the client notice names that recapture); and the CI secrets rule, narrowed to the shape of the real leak: a failure or always upload of browser test output (`test-results/`, `playwright-report/`, `blob-report/`, traces, screenshots, videos) in a job that reads a secret (GitHub `secrets.X` other than `GITHUB_TOKEN`; GitLab a `$NAME` that is not a predefined `CI_` or `GITLAB_` variable). The fix for a project: remove the upload. A scrub step does not count as a pass.
- Zone: `Pacific/Kiritimati` (UTC+14, no daylight saving), always set for the tests role, also when the CI image or job sets `TZ`. A test that needs a zone sets it inside the test.
- The zone is a new refusal in installed projects. Before the release to `main`, count the failures under it in the installed project with the most zone fixes; the client notice names the count, and each project fixes its tests in its next PR (one CI round at most).
- The client notice before the release to `main` follows the standing release cadence rule (tell clients before each main merge); it names the zone count, the one recapture that step 2 causes, and the new press-style finding, which most installed screens will get (the fix is one `:active` rule per control style).
Authority: Human-loop: the maintainer said "go" on 2026-12-03 to the release 2 list in the report after release 1. Commits, pushes and the rebase merge of each step PR into `develop` are covered by the standing approval to merge task PRs when green and the request to stop asking. The release to `main` follows the release cadence rule.

## Acceptance + steps

Step 1 (`features/speed-release-2/carry-and-zone/PLAN.md`):
- [x] A clean review carries across a rebase onto a base that gained only Hard Eng files → `tests/test_challenge_carry.py::test_a_clean_review_carries_across_a_rebase_onto_a_base_that_gained_only_hard_eng_files`.
- [x] A base at the branch point shows the finished review and opens no request → `tests/test_challenge_host.py::test_a_base_at_the_branch_point_shows_the_finished_review_and_opens_no_request`.
- [x] A tests gate runs in a far-off zone → `tests/test_gitleaks_env.py::test_the_tests_gate_puts_the_local_date_on_another_day_than_utc` (since #1051 the zone follows the UTC hour).
- [x] The testing rules name clock, zone and locale faults → N/A — rule text in `.agents/skills/he/references/testing.md`, no behavior to test; `tests/test_skill_links.py` keeps the file under the size limit.

Step 2 (`features/speed-release-2/refusals/PLAN.md`):
- [x] An action that empties main for two frames is a blank main → `tests/test_ui_flash_guards.py::test_an_action_that_empties_main_for_two_frames_is_a_blank_main`.
- [x] A header redrawn with the same text on navigation is a frame remount → `tests/test_ui_flash_guards.py::test_a_header_redrawn_with_the_same_text_on_navigation_is_a_frame_remount`.
- [x] A revisit that replaces content with a loading state is found → `tests/test_ui_flash_guards.py::test_a_revisit_that_replaces_content_with_a_loading_state_is_found`.
- [x] An action that keeps the path and shows a page-level loading state is found → `tests/test_ui_flash_guards.py::test_an_action_that_keeps_the_path_and_shows_a_loading_state_is_found`.
- [x] A blank main finding fails the measure record that look reads → `tests/test_ui_flash_guards.py::test_a_blank_main_finding_fails_the_measure_record`.
- [x] A control with no press style is found, and an active rule that sets scale, is nested or sits in a layer counts, while one behind hover media does not → `tests/test_ui_flash_guards.py::test_press_style_reads_active_rules_as_a_phone_does`.
- [x] The UX rules name the moments between screens → N/A — rule text in `.agents/skills/he-plan/references/ux.md`, no behavior to test; `tests/test_skill_links.py` keeps the file under the size limit.
- [x] A failure upload of browser test output in a job that reads a secret is refused → `tests/test_ci_secret_upload.py::test_a_failure_upload_of_browser_test_output_in_a_job_that_reads_a_secret_is_refused` (GitHub `secrets.X`); the real leak shape (GitLab `artifacts: when: on_failure`, `paths: [test-results/]`, script reads a project variable): `tests/test_ci_secret_upload.py::test_a_gitlab_job_that_uploads_browser_output_on_failure_while_it_reads_a_variable_is_refused`.
- [x] Hard Eng's own templates and a success upload of a signed build still pass → `tests/test_ci_secret_upload.py::test_hard_eng_templates_and_a_signed_build_upload_pass`.
- [x] A browser measure run of a fixture page keeps its time → N/A — a timing, not a test: `browser measure` on one fixture page, develop against the branch, recorded in Verification.

Whole release:
- [x] A quiet Stop keeps its modules and git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) passes unchanged.
- [x] A session start compiles no more patterns → `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) passes unchanged; timed comparison of both hooks in Verification.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` 5c81975ed: GitHub runs `Hard Eng` and `Canary` on the push completed with success (read 2026-12-03 with `gh run list --commit 5c81975ed6a5fed6665780e5530a2f31502950f8`). Hard Eng's full suite under `TZ=Pacific/Kiritimati`: 9729 passed in 845.82 s (2026-12-03, 11:32 to 11:46 UTC, local date one day after UTC).
Execution: Step 1 first: one builder (Sonnet, high, the implementation role), failing tests first. Step 2 after the press-style probe: one builder. A fresh GPT 6.2 Sol review on each step PR. At most two builders, because client work shares this Mac.

## Risks + recovery

- Review carry: a carried review could cover a base change that alters the branch's meaning. The carry needs equal raw diffs (paths, modes, blob ids), equal commit messages, an ancestor base, only Hard Eng files in the base change and no review input, CI or hook file; anything else asks for a new review, as today.
- Test zone: a client test that depends on the local date can fail on its next update when the run falls between 10:00 and 24:00 UTC; a run outside those hours can still pass. Recovery: the project fixes the test to set its own clock and zone.
- Flash checks: every installed capture is stale once after the update. Recovery: capture again.

## ux_reference

N/A — no visible change in Hard Eng; step 2 changes what the browser measure run finds on project pages.

## Verification

Result: Passed
Evidence: Each step plan records its tests, timings and checks (`features/speed-release-2/carry-and-zone/PLAN.md`, `features/speed-release-2/refusals/PLAN.md`). Step 1 merged to `develop` in PR 855. Across the release, hook timing with 61 alternating runs: quiet Stop 68.7 against 68.0 ms and session start 76.7 against 76.4 ms (step 2 head against `develop` with step 1). The browser measure run keeps its time (median 0.567 against 0.579 s after the step 2 fix round, inside the spread of single runs).
E2E: N/A — no user-facing journey; the changed paths are hook commands and the browser measure script, proven by tests on real git repositories and real pages in Chrome.
Real service: Passed — GitHub (releases and source): step 1 recorded a Passed real run of the review carry (`features/speed-release-2/carry-and-zone/PLAN.md`, Real service); step 2 calls no outside service.
Retro: The step 1 merge was refused after green CI because its step plan had no Delivery target line, and the plan checks passed it → None — Hard Eng change in this release; the next release can make the plan check ask for the line on a Complete plan. Review round 6 found client commit IDs in the step 1 plan → a privacy grep of the whole step diff before each review, done for step 2. A Complete check run while a builder ran tests timed out in Semgrep on an unchanged file → Complete checks run alone on the Mac.

Delivery target: Merge
Delivery: Pending — required remote proof.
