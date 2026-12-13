# Capture states: `browser capture` takes a states file, retakes a capture from its record, runs each step in its own process group, and exits 1 when a page has findings

Status: Ready

## Outcome + scope

`browser capture --states <file>` takes each listed page with its short click and wait steps at every standard width; `browser capture --again <record>` retakes a capture from the steps that its record keeps; each tool step runs in its own process group; capture prints one summary line for each page and exits 1 when any page has findings, and `look prepare` keeps going on findings (#997). Non-goals: starting the app or a fake backend, signing in inside the command, widths in the states file, JSON output, a dry run, and the entry-point map of the 9 Dec comment.
Journeys: N/A — no app screen; the change is a command of the Hard Eng CLI, proved by its tests against a real browser.

## Sources + coverage

Sources: issue #997 body and its three comments, read in full; the coordinator's builder brief for #997 in this session, read in full; `~/hard-eng-wt/scratch-1166/triage-unowned-A.md` item 10, read in full.
Reviewer: None — the coordinator's brief sets one review round and one closing round through `challenge`, with no second reader for this plan.
Deliverables: None

- #997 Suggestion 1, `--states <file>` lists the route and a few click steps: In scope — A states file captures each state after its click and wait steps, and its record keeps the steps for `--again`
- #997 Suggestion 1, the role of each listed page: Proposal — one saved sign-in from `browser signin` (`--state`) serves the whole run, as for a single capture; a states file holds no role; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, the widths of each listed page: Proposal — every page is taken at the standard widths (390, 768, 1280), as every capture is; a states file holds no widths; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, the command starts the app once: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief for this PR names the states file, `--again`, the process group, the summary line and the exit code only
- #997 Suggestion 1, the command signs in once: Proposal — the run uses the saved sign-in that `browser signin` wrote once, given with `--state`; the command does not sign in itself; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #997 Suggestion 1, check that each page is not the sign-in page: In scope — A states file captures each state after its click and wait steps, and its record keeps the steps for `--again`
- #997 Suggestion 1, write each record with its full steps: In scope — A states file captures each state after its click and wait steps, and its record keeps the steps for `--again`
- #997 Suggestion 2, `--again <record>` retakes a stale capture from its record: In scope — `--again` retakes a capture from the steps in its record
- #997 Suggestion 3, both run only on request, so no hook gets slower: In scope — No hook does more work
- #997 comment of 8 Dec, one summary line for each page (findings by rule, commit, dirty state, page): In scope — Capture prints one line for each page and exits 1 when a page has findings
- #997 comment of 8 Dec, exit 1 when any page has findings, keeping the images: In scope — Capture prints one line for each page and exits 1 when a page has findings
- #997 comment of 8 Dec, list and test every `.hooks` caller of `capture` before the exit code changes: In scope — Logic: `look prepare` keeps capturing when a page has findings
- #997 comment of 8 Dec, capture runs in its own process group: In scope — Logic: Each tool step runs in its own process group
- #997 comment of 9 Dec, one map of entry points and tests, uncovered surfaces, command traits: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's brief says to skip the entry-point map of the 9 Dec comment
- Brief, short click or wait steps only: In scope — Logic: A states file with a step other than click or wait, or a name that is not a file name, is refused
- Brief, the failing test first in `tests/test_browser.py`: Proposal — the new capture tests go in `tests/test_browser_capture_states.py`, beside the other `test_browser_capture_*` files, as `tests/test_browser.py` has 983 of its 1,000 lines; the exit code test there changes in place; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief, keep the `look_prepare.py` edit to the exit-code callers: In scope — Logic: `look prepare` keeps capturing when a page has findings
- Brief, `browser.md` tells agents the new forms: In scope — The capture section of `browser.md` gives the states file form and `--again`

## Repository context

Owners: `.hooks/browser.py` (`capture`, `capture_page`, `shoot_page`, `run_tool`); a new `.hooks/browser_states.py` (states file and record replay reading, the step runner, the page summary), loaded only inside `capture`, since `gate_runner` loads `browser` at the top of every hook; `.hooks/process_group.py` (`run_in_group`); `.hooks/look_prepare.py` (the one `.hooks` caller of `capture`); `.agents/skills/e2e/references/browser.md` (section Capture).
Same cause: None — one new command form; the exit code change reaches its one `.hooks` caller, `look_prepare.prepare`.
Single source: the step check lives in `browser_states.read_steps`, used for the states file and for a record's replay; the per-page findings line lives in `browser_states.page_line`; `measure` keeps its own per-width line.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief for #997 in this session: build #997 on `fix/capture-states` from `origin/develop` d19b6aa21, open one PR into develop with Closes #997, do not merge or watch.

Decision: a states file is JSON: a list of objects with `name` (letters, digits, `_` and `-`, as it names the image files), `url` and `steps`; each step is `["click", <selector>]` or `["wait", <selector or milliseconds>]`, at most 8 steps; no step types text, so no typed value reaches a record.
Decision: each capture record gains `replay`, `{"url": ..., "steps": [...]}`, written after the images; `steps` stays the list of input verbs that `ui_regress` and `look_pictures` read; the URL drops secret query pairs and emails as the recorded route does; no local path and no sign-in file goes in a record.
Decision: `--again <record>` retakes every standard width of that record's capture name from its `replay`; a record with no `replay` (a `measure` record or one from before this change) is refused with the command to take it again; the sign-in comes from `--state` again, and rings from `--ring` again.
Decision: `run_tool` runs each tool step through `process_group.run_in_group`, so a time limit or a stop kills the step and every process it started; `run_in_group` takes `errors` for the tool's binary output; the tool's daemon starts its own session (checked with `ps -o pid,ppid,pgid`: its process group is its own process id, parent 1), so a step's group never holds it, and capture's `close` still ends it.
Decision: capture prints the image paths on stdout as before and one line for each page on stderr: the name, the route, the findings by rule at each width or "clean", the commit and "uncommitted screen changes" when the record says so; this line replaces the per-width findings line of `shoot_page` for capture, and `measure` keeps its per-width line.
Decision: capture exits 1 when any page has findings; an error still raises and exits 1 through `browser_command`; `look prepare` calls `browser.dispatch` after the sandbox check, so an error stops it and findings do not, as `look` judges the findings.

## Acceptance + steps

- [ ] A states file captures each state after its click and wait steps, and its record keeps the steps for `--again` → `tests/test_browser_capture_states.py::test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it` fails before the change (`--states` is unknown) and passes after
- [ ] `--again` retakes a capture from the steps in its record → `tests/test_browser_capture_states.py::test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it` passes; `tests/test_browser_capture_states.py::test_again_refuses_a_record_with_no_replay` passes
- [ ] Capture prints one line for each page and exits 1 when a page has findings → `tests/test_browser_capture_states.py::test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it` passes; `tests/test_browser.py::test_capture_draws_boxes_at_each_width` passes with exit 1 for the page with overflow (exit 0 before)
- [ ] Logic: A states file with a step other than click or wait, or a name that is not a file name, is refused → `tests/test_browser_capture_states.py::test_a_states_file_takes_only_click_and_wait_steps` passes
- [ ] Logic: Each tool step runs in its own process group → `tests/test_browser_capture_states.py::test_each_tool_step_runs_in_its_own_process_group` passes (it fails before the change); `tests/test_browser.py::test_binary_tool_output_names_the_tool` passes
- [ ] Logic: `look prepare` keeps capturing when a page has findings → `tests/test_look_prepare.py::test_look_prepare_takes_every_capture_when_a_page_has_findings` passes (it fails before the change)
- [ ] The capture section of `browser.md` gives the states file form and `--again` → N/A — skill text, not code: every test that names `browser.md`, `tests/test_skill_links.py` and `biome ci .agents/skills` pass
- [ ] No hook does more work → N/A — a measure, not a test: `hook_work.py --base d19b6aa21` reads "counts head <= base: yes" for pre-push, session and guard

## Baseline + execution

Result: Pending
Evidence: Pending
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
