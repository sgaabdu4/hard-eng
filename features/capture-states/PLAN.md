# Capture states: `browser capture` takes a states file, retakes a capture from its record, runs each step in its own process group, and exits 1 when a page has findings

Status: Ready

## Outcome + scope

`browser capture --states <file>` takes each listed page with its short click and wait steps at every standard width; `browser capture --again <record>` retakes a capture from the steps that its record keeps; each tool step runs in its own process group; capture prints one summary line for each page and exits 1 when any page has findings, and `look prepare` keeps going on findings (#997). Non-goals: starting the app or a fake backend, signing in inside the command, widths in the states file, JSON output, a dry run, and the entry-point map of the 9 Dec comment.
Journeys: N/A — no app screen; the change is a command of the Hard Eng CLI, proved by its tests against a real browser.

## Sources + coverage

Sources: issue #997 body and its three comments, read in full; the coordinator's builder brief for #997 in this session, read in full; `~/hard-eng-wt/scratch-1166/triage-unowned-A.md` item 10, read in full.
Reviewer: a fresh Gemini 4 Neon reader (the three sources and this plan only, 2026-12-13) found 18 gaps, 16 repaired: rows for the state name, the record writer of the triage, #1258, the worktree, the rebase rule, the review form and the delivery steps; the sign-in page, stop hook, summary fields, kept images, caller list, step cap and `look_prepare.py` scope now have proof lines; the process group and the 9 Dec command traits are Proposal rows; `browser.md` is a Decision. Declined: "Delivery target: Merge" is the end state that the coordinator's merge reaches, and this builder neither merges nor watches; the review runs through `challenge`, the project's one review command.
Deliverables: None

- #997 Suggestion 1, `--states <file>` lists the route and a few click steps: In scope — A states file captures each state after its click and wait steps, and its record keeps the steps for `--again`
- #997 Suggestion 1, the role of each listed page: Proposal — one saved sign-in from `browser signin` (`--state`) serves the whole run, as for a single capture; a states file holds no role; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, the widths of each listed page: Proposal — every page is taken at the standard widths (390, 768, 1280), as every capture is; a states file holds no widths; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, the command starts the app once: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief for this PR names the states file, `--again`, the process group, the summary line and the exit code only
- #997 Suggestion 1, the command signs in once: Proposal — the run uses the saved sign-in that `browser signin` wrote once, given with `--state`; the command does not sign in itself; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, check that each page is not the sign-in page: In scope — Each page of a states file passes the sign-in page check of a single capture
- Brief and triage, the state name of each page: In scope — A states file captures each state after its click and wait steps, and its record keeps the steps for `--again`
- Triage, persist structured step arguments through `browser_notes.record_action` and `ui_measure.write_record`: Proposal — `browser_states.keep_replay` adds a `replay` key to each record after its images; `record_action` keeps logging verbs, as `ui_regress` and `look_pictures` read `steps` as verbs, and `ui_measure.py` holds 1,000 of its 1,000 lines; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, write each record with its full steps: In scope — A states file captures each state after its click and wait steps, and its record keeps the steps for `--again`
- #997 Suggestion 2, `--again <record>` retakes a stale capture from its record: In scope — `--again` retakes a capture from the steps in its record
- #997 Suggestion 3, both run only on request, so no hook gets slower: In scope — No hook does more work
- #997 comment of 8 Dec, one summary line for each page (findings by rule, commit, dirty state, page): In scope — Capture prints one line for each page and exits 1 when a page has findings
- #997 comment of 8 Dec, exit 1 when any page has findings, keeping the images: In scope — Capture prints one line for each page and exits 1 when a page has findings
- #997 comment of 8 Dec and brief, list and test every caller of `capture` before the exit code changes: In scope — Every caller of `capture` is listed and its tests pass
- #997 comment of 8 Dec and brief, capture runs in its own process group (`process_group.run_in_group`): Proposal — each tool step that capture starts runs through `run_in_group` in its own group, so a time limit or a stop kills that step and all it started; capture itself stays in its caller's group, so the caller's stop still reaches it; the tool's daemon makes its own session, and capture's `close` ends it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 comment of 9 Dec, one map of entry points and tests, and uncovered surfaces with no `Journeys:` entry: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief says to skip the entry-point map of the 9 Dec comment, and the uncovered-surface check is part of that map
- #997 comment of 9 Dec, command traits (composable subcommands, `--dry-run`, errors that say what to do, JSON output, rich `--help`): Proposal — capture stays one subcommand with flags; each states file or replay error names the form to use; no JSON output, no dry run and no new help text, as capture changes no project file; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief, short click or wait steps only: In scope — Logic: A states file with a step other than click or wait, a ninth step, or a name that is not a file name, is refused
- Brief, the failing test first in `tests/test_browser.py`: Proposal — the new capture tests go in `tests/test_browser_capture_states.py`, beside the other `test_browser_capture_*` files, as `tests/test_browser.py` has 983 of its 1,000 lines; the exit code test there changes in place; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief, keep the `look_prepare.py` edit to the exit-code callers, and rebase if the #946 builder's change merges first: In scope — Logic: `look prepare` keeps capturing when a page has findings
- Brief, keep #1258 as it is; build on `fix/capture-states` in `~/hard-eng-wt/capture-states` from d19b6aa21: In scope — One PR into develop with Closes #997, from its own branch and checkout, not merged or watched
- Brief, review: one round, one closing round on the delta, niche findings declined in one line each: In scope — One review round and one closing round pass
- Brief, Complete against origin/develop, hook work, PR text check, PR into develop with Closes #997, report the head, do not merge or watch: In scope — One PR into develop with Closes #997, from its own branch and checkout, not merged or watched

## Repository context

Owners: `.hooks/browser.py` (`capture`, `capture_page`, `shoot_page`, `run_tool`); a new `.hooks/browser_states.py` (states file and record replay reading, the step runner, the page summary), loaded only inside `capture`, since `gate_runner` loads `browser` at the top of every hook; `.hooks/process_group.py` (`run_in_group`); `.hooks/look_prepare.py` (the one `.hooks` caller of `capture`); `.agents/skills/e2e/references/browser.md` (section Capture).
Same cause: N/A — a new command form and a new exit code, not a bug fix; the exit code change reaches its one `.hooks` caller, `look_prepare.prepare`.
Single source: the step check lives in `browser_states.read_steps`, used for the states file and for a record's replay; the per-page findings line lives in `browser_states.page_line`; `measure` keeps its own per-width line.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief for #997 in this session: build #997 on `fix/capture-states` from `origin/develop` d19b6aa21, open one PR into develop with Closes #997, do not merge or watch.

Decision: a states file is JSON: a list of objects with `name` (letters, digits, `_` and `-`, as it names the image files), `url` and a required `steps`; each step is `["click", <selector>]` or `["wait", <selector or milliseconds>]`, a number of milliseconds also allowed, at most 8 steps; no step types text, so no typed value reaches a record; `--name` works only with a URL.
Decision: a page with steps starts from a new session at each width, with `--state` loaded again, so a click that a width stored (a dismissed banner) does not change the next width; each later page also starts from a new session; the HTTP, blank and sign-in page checks run again after the steps, on the page that is photographed; a page with steps is not taken again after a tool error with no reply, as a click can send a form.
Decision: each capture record gains `replay`, `{"url": ..., "steps": [...]}`, written after the images; `steps` stays the list of input verbs that `ui_regress` and `look_pictures` read; a URL with a user name, a password, a secret query pair or an email keeps only `{"steps": [...]}` in `replay`, so `--again` refuses it and never opens a changed URL, no credential reaches a record, and `ui_regress` still tells its states apart; no local path and no sign-in file goes in a record.
Decision: `--again <record>` retakes every standard width of the capture that the record's `image` names, from its `replay`; a record with no `replay` (a `measure` record, one from before this change, or one whose URL held a credential) is refused with the command to take it again; the sign-in comes from `--state` again, and rings from `--ring` again.
Decision: `ui_regress` treats two records with other `replay` steps as two screens, so a base capture of one dialog is never the base of another dialog on the same route; records without `replay` compare as before.
Decision: `browser_states.py` joins `capture_fresh.TAKING_FILES`, as it decides which state is photographed; `process_group.py` runs the steps and changes no image, so it stays out.
Decision: `run_tool`, `limit_sessions` and `drop_namespace` run each tool call through `process_group.run_in_group`, so a time limit or a stop kills the call and every process it started; `run_in_group` takes `errors` for the tool's binary output; capture installs `exit_when_stopped`, as the launcher's fast path for `browser` skips `gate_runner`, so a SIGTERM ends the running step's group and closes the session; the tool's daemon starts its own session (checked with `ps -o pid,ppid,pgid`: its process group is its own process id, parent 1), so a step's group never holds it, and capture's `close` still ends it.
Decision: capture prints the image paths on stdout as before and one line for each page on stderr: the name, the route, the findings by rule at each width or "clean", the commit and "uncommitted screen changes" when the record says so; `measure` prints the same line for its one width when it has findings, in place of the old per-width findings line of `shoot_page`, so one function writes the findings line.
Decision: the capture section of `.agents/skills/e2e/references/browser.md`, the command's skill text, gives the states file form, `--again`, the page line and the exit code, and `he-plan/references/ux.md` no longer says that capture takes no click.
Decision: capture exits 1 when any page has findings; an error still raises and exits 1 through `browser_command`; `look prepare` calls `browser.dispatch` after the sandbox check, which runs only when a capture is needed, so an error stops it and findings do not, as `look` judges the findings.
Review declined: tests/test_look_prepare.py:129 the findings fake writes clean records, so the test does not reach the evidence check after real findings :: the test proves the one change, that the loop goes on past a findings code; the evidence check and `look` judge findings in their own tests, which this change does not touch.
Review declined: .hooks/browser.py:794 keep `measure`'s old per-width findings line :: one function now writes the findings line for capture and `measure`; reading one small record after a `measure` run costs nothing a person waits for.
Review declined: .hooks/browser_states.py:108 each record is read and written again for `replay` and read again for the page line :: three small JSON files for each page, only on an explicit capture; `ui_measure.py` holds 1,000 of its 1,000 lines, so `write_record` takes no new argument.

## Acceptance + steps

- [ ] A states file captures each state after its click and wait steps, and its record keeps the steps for `--again` → `tests/test_browser_capture_states.py::test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it` fails before the change (`--states` is unknown) and passes after
- [ ] `--again` retakes a capture from the steps in its record → `tests/test_browser_capture_states.py::test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it` passes; `tests/test_browser_capture_states.py::test_again_refuses_a_record_with_no_replay` passes
- [ ] Capture prints one line for each page and exits 1 when a page has findings → `tests/test_browser_capture_states.py::test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it` passes (exit 1, the line names the route, the findings by rule and the commit, and all 3 images stay); `tests/test_browser_capture_states.py::test_the_page_line_names_findings_by_rule_the_commit_and_screen_changes` passes; `tests/test_browser.py::test_capture_draws_boxes_at_each_width` passes with exit 1 for the page with overflow (exit 0 before)
- [ ] Each page of a states file passes the sign-in page check of a single capture → `tests/test_browser_capture_pages.py::test_a_capture_with_a_saved_sign_in_that_lands_on_the_sign_in_page_fails` passes; every page, from a URL or a states file, goes through the same `capture_page`, which runs `refuse_sign_in_page` before its steps
- [ ] Logic: A states file with a step other than click or wait, a ninth step, or a name that is not a file name, is refused → `tests/test_browser_capture_states.py::test_a_states_file_takes_only_click_and_wait_steps` passes for a `fill` step, nine `wait` steps and the name `../up`
- [ ] Logic: Each tool step runs in its own process group → `tests/test_browser_capture_states.py::test_each_tool_step_runs_in_its_own_process_group` passes (it fails before the change); `tests/test_browser.py::test_binary_tool_output_names_the_tool` passes
- [ ] Logic: `look prepare` keeps capturing when a page has findings → `tests/test_look_prepare.py::test_look_prepare_takes_every_capture_when_a_page_has_findings` passes (it fails before the change); `git diff d19b6aa21 -- .hooks/look_prepare.py` changes only the capture call and the sandbox check before it
- [ ] Logic: A page with a click is not taken again after a tool error with no reply → `tests/test_browser_capture_retry.py::test_a_no_reply_error_on_a_page_with_a_click_is_not_retried` passes
- [ ] Logic: A URL with a password or a secret keeps its steps but no replay URL, so `--again` refuses it and two of its states stay two screens; a wait takes a number; `--name` needs a URL → `tests/test_browser_capture_states.py::test_a_url_with_a_password_or_a_secret_keeps_its_steps_but_no_url` and `tests/test_browser_capture_states.py::test_a_wait_takes_milliseconds_as_a_number_and_name_needs_a_url` pass
- [ ] Logic: Two states of one route with other replay steps are not one screen → `tests/test_browser_capture_states.py::test_two_states_of_one_route_with_other_steps_are_not_one_screen` passes
- [ ] Logic: `browser_states.py` is a capture-taking file → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture` passes
- [ ] Every caller of `capture` is listed and its tests pass → N/A — a set of runs: `.hooks/look_prepare.py` is the one `.hooks` caller; every test file that runs `browser capture` passes: `tests/test_agent_browser.py`, `tests/test_browser.py`, `tests/test_browser_capture_errors.py`, `tests/test_browser_capture_pages.py`, `tests/test_browser_capture_retry.py`, `tests/test_browser_documents.py`, `tests/test_capture_freshness.py`, `tests/test_capture_notes.py`, `tests/test_local_ui_proof.py`, `tests/test_look_decision_placement.py`, `tests/test_look_pictures.py`, `tests/test_look_prepare.py`, `tests/test_look_stale.py`, `tests/test_merged_ui_route.py`, `tests/test_pre_push_look.py`, `tests/test_ship_cleanup.py`, `tests/test_tool_environment.py`, `tests/test_ui_frames_browser.py`, `tests/test_process_group.py`
- [ ] The capture section of `browser.md` gives the states file form and `--again` → N/A — skill text, not code: every test that names `browser.md` or `ux.md`, `tests/test_skill_links.py` and `biome ci .agents/skills` pass
- [ ] No hook does more work → N/A — a measure, not a test: `hook_work.py --base d19b6aa21` reads "counts head <= base: yes" for pre-push, session and guard, and stop gives its verdict or "no verdict" when it finds nothing to check
- [ ] One review round and one closing round pass → N/A — a review record: `challenge --local` runs once on the change and once on the delta of its fixes; each niche finding is declined in one `Review declined:` line
- [ ] One PR into develop with Closes #997, from its own branch and checkout, not merged or watched → N/A — delivery: `fix/capture-states` in `~/hard-eng-wt/capture-states` from d19b6aa21, rebased first if the #946 change to `look_prepare.py` has merged; the Complete check against `origin/develop` and `pr-text --body-file` pass; #1258 is not touched; the report gives the head

## Baseline + execution

Result: Passed
Evidence: `git worktree add -b fix/capture-states ~/hard-eng-wt/capture-states d19b6aa21`; at d71a983bf the 7 new test cases fail before the change: `--states` and `--again` are unknown flags (exit 2), the tool step shares the caller's process group, and `look prepare` stops at the first findings code (exit 1).
Execution: one builder (this session) builds and verifies; each code-defect review runs through `challenge`.

## Risks + recovery

A project script that reads `browser capture`'s exit code as "no error" now sees 1 on findings; the summary line names the findings, and the images and records are kept as before. Recovery: the script reads the summary line or the records.

## ux_reference

N/A — no visible change; a CLI command and its records.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no app journey; the capture tests drive a real browser against a local page.
Real service: N/A — no outside service; the tests serve local pages.
AI calls: N/A — no AI call in code.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
