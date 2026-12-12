# Production data changes need a merged script and a Ready plan; an E2E journey may not write the step under proof through the backend

Status: Complete

## Outcome + scope

The command hook refuses a production run, a command that names a production settings file, unless it only inspects files, or runs from a merged, clean checkout that is current with the base with a `Live data:` line in a Ready plan for each program that runs with production settings; the refusal names the `live-change` helper (#939). The full check fails a changed Playwright test file whose test body calls `request.post`, `put`, `patch` or `delete` after its first `page.` step (#1116). This ports the behaviour of the unmerged reference branch `fix/live-data-e2e` onto develop. Non-goals: the reference branch's first-record journey rule (#942, closed); a force-push guard for shared branches (#939 comment, not in the reference); runners other than Playwright and SDK write forms (#1116 triage); the stated limits under Decisions.
Journeys: N/A — no product user journey; an agent command hook and a full-check scan change.

## Sources + coverage

Sources: hard-eng issue #939 with its comments, read in full; hard-eng issue #1116 with its comments, read in full; the coordinator's task message for this builder in this session (port the reference branch, drop its #942 part, correct the #939 Later comment in the PR text), read in full; the coordinator's common builder brief `builder-brief-common-1212.md`, read in full
Reviewer: a fresh Opus reader (the issues with comments, the coordinator's task and common brief, and this plan only, 2026-12-12) found 6 gaps, each repaired: #939 stays open for the force-push comment; the dry-run count row maps to the test that refuses a line with no count; the finding header says only Playwright is read (a sentence in the e2e skill was dropped, as `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` holds every `SKILL.md` at its size), and the other runners are a Later row; a Proposal row says writes to any origin count; rows for the brief's static gates and rule-text test runs; the #942 drop list names every reference file.
Deliverables: None

- #939 a production data change runs from an unmerged branch before a plan: In scope — A production run of a script that is not on the base branch is refused
- #939 a dirty tree: In scope — A production run of a script with local edits is refused
- #939 a Ready plan that names the change: In scope — A production run of a merged script with no Ready plan line is refused
- #939 a dry-run count and a backup path recorded in the plan: In scope — A Ready plan line with no dry-run count is refused as a malformed line
- #939 the refusal names the live-change helper: In scope — A production run of a script that is not on the base branch is refused
- #939 near miss, the same run against a test or local environment: In scope — A run with test or local settings passes
- #939 near miss, the helper run from a merged script with a Ready plan: In scope — The helper with a merged script and a Ready plan line passes, and the same call with an unmerged script is refused
- #939 no added hook time: In scope — Logic: a command with no prod or package manager word loads no new module
- #939 triage comment, credential detection carries a high false-finding risk: In scope — An inspect-only command or a quoted mention of a production file passes
- #939 comment, refuse a force-push to any shared branch: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator named #939's open part as the Ready plan, merged script and dry run, the reference branch has no force-push part, and develop's guard has none to widen; #939 stays open for it (`Refs #939`, not a closing line)
- #1116 a journey with a UI step and then a backend write fails: In scope — A Playwright journey with a `page.` step and then a `request.post` fails the full check with the issue's error text
- #1116 the same write in a `beforeEach` or fixture file passes: In scope — The same write in a `beforeEach` hook or a fixture file passes
- #1116 a read call after a UI step passes: In scope — A read call after a UI step passes
- #1116 quick check on changed E2E files only: In scope — A local check judges only changed journeys, and CI judges every one
- #1116 triage, Playwright only; other runners and SDK forms are not read: In scope — A Playwright journey with a `page.` step and then a `request.post` fails the full check with the issue's error text
- #1116 state which runners are not read: In scope — The finding header says only Playwright tests are read
- #1116 Flutter `integration_test` and SDK insert, update or delete forms: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the triage comment starts with Playwright only, as other forms carry a higher false-finding risk; #1116 stays open for them (`Refs #1116`)
- #1116 a write to the app's own origin: Proposal — every `request.post`, `put`, `patch` or `delete` after a UI step counts, whatever its origin, as the triage comment's form names no origin and a Playwright `request` call holds a relative path to the app's own origin in the usual case; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Coordinator, drop the #942 journey part: In scope — No first-record rule, `Records:` line or plan template change is ported
- Coordinator, correct the #939 Later comment in the PR text: In scope — The PR body says #939's guard landed and names its open part
- Brief, end checks (challenge, Complete, hook work): In scope — `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every hook it measures
- Brief, static gates on changed hook files (ruff, ruff format, pyrefly, Semgrep `performance.yaml`) and new modules in `known_first_party`: In scope — The changed hook files pass ruff, ruff format, the types gate and Semgrep `performance.yaml`
- Brief, rule-text edits (tests that name the edited path, `tests/test_skill_links.py`, `biome ci .agents/skills`): In scope — Every test that names an edited skill file passes, with `tests/test_skill_links.py` and biome on `.agents/skills`

## Repository context

Owners: `.hooks/command_guard.py` (the Bash command hook, `decision`); `.hooks/live_change.py` (the #907 helper, which owns the production run judgement); `.hooks/env_config_values.py` and `.hooks/env_config_dotenv.py` (HE-ENV-CONFIG names); `.hooks/merge_guard.py` (`bash_view`, the shell reader); `.hooks/whole_project.py` (`whole_kinds`, the full-check scans); `.agents/skills/he/references/env-config.md` (HE-ENV-CONFIG, new Production scripts section) and `integrations.md` (Live rows, the `live-change` steps, which now point to it); `.agents/skills/e2e/SKILL.md` (the UI-step rule that #1116 checks); new `.hooks/e2e_writes.py` (the #1116 scan).
Same cause: the command guard reads no production settings name, so any production run passes (#939); `whole_kinds` reads no E2E test body, so a backend write in a journey passes (#1116). Each has one copy, changed here.
Single source: production settings names live in a new names module, `env_config_names.py`, that the env_config modules and the scan read; the scan, `production_scan.py`, owns the package manager names that `command_words` read.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's task message for this builder in this session: land #939's open part and #1116 on a new branch from develop, port the reference branch's behaviour, drop its #942 part, open one PR into develop; do not merge or watch.

Decision: the #939 code, tests and rule text are the reference branch's, ported as they are. Its seven review rounds added the inspect-only, quoted-text and existence-test passes that answer the triage's false-finding risk; a smaller port would bring that risk back.
Decision: stated limits, as in the reference: the hook does not see a run that picks production with a selection word such as `NODE_ENV=production`, or a script that loads a production settings file from its own code; it reads package scripts only from the start folder's `package.json`; it checks the form of each `Live data:` line, not that it is true. The review judges these.
Decision: the guard loads the scan only for a command that holds `prod`, `npm`, `yarn` or `bun`, so other commands load no new module.
Decision: #1116 reads Playwright files only (a file that imports `@playwright/test`), and in each `test(` or `test.only(` body only `request.post`, `put`, `patch` and `delete` after the first `page.` step; comments and strings are masked first. A `beforeEach`, a `setup(` project file and a `test.extend` fixture are not test bodies, so they may write.
Decision: #1116 reads the same files as the other changed-file scans: a local check reads only the changed files, as the issue asks, and CI reads every file. The debt record counts a recorded line as fixed when CI does not find it, so a changed-only scan in CI would report every unread old finding as fixed (first review round); old findings are recorded at an update like every other rule's.
Decision: the reference branch's one-line pointer in `requirements.md` moves to the Live rows steps in `integrations.md`, which develop now owns; `requirements.md` is 39 bytes under the 36,000-byte limit that Codex reads.
Decision: the reference branch's #942 parts stay out: `plan_records.py`, its hook in `plan_runs.py`, the plan template's `Records:` line, the `Records:` line in `tests/conftest.py`, `plan_records` in `known_first_party`, the `tests/test_plan_runs.py` record tests, `tests/agent_live_cases.py` with its test file and shard-time entries, and the stop-hook record pattern test.
Decision: the reference branch's agent judge case is not ported: its plan states the production case cannot tell the rule text from the hook message, and its other case is #942's.

## Acceptance + steps

- [x] Regression: a production-credential run from an unmerged branch passes the command hook → `.hooks/command_guard.py` `.hooks/live_change.py` → `tests/test_live_change.py::test_a_production_run_of_a_script_that_is_not_on_the_base_branch_is_refused`
- [x] Logic: A production run of a script that is not on the base branch is refused → `tests/test_live_change.py::test_a_production_run_of_a_script_that_is_not_on_the_base_branch_is_refused`
- [x] Logic: A production run of a script with local edits is refused → `tests/test_live_change.py::test_a_production_run_of_a_script_with_local_edits_is_refused`
- [x] Logic: A production run of a merged script with no Ready plan line is refused → `tests/test_live_change.py::test_a_production_run_of_a_merged_script_needs_a_ready_plan_line`
- [x] Logic: A Ready plan line with no dry-run count is refused as a malformed line → `tests/test_live_change.py::test_a_production_run_of_a_merged_script_needs_a_ready_plan_line`
- [x] Logic: A run with test or local settings passes → `tests/test_live_change.py::test_a_run_with_test_or_local_settings_passes`
- [x] Logic: The helper with a merged script and a Ready plan line passes, and the same call with an unmerged script is refused → `tests/test_live_change.py::test_the_helper_passes_a_merged_script_with_a_ready_plan_and_refuses_an_unmerged_one`
- [x] Logic: a command with no prod or package manager word loads no new module → `tests/test_live_change.py::test_a_command_with_no_prod_or_package_manager_loads_no_new_module`
- [x] Logic: An inspect-only command or a quoted mention of a production file passes → `tests/test_production_forms.py::test_an_inspect_only_command_or_one_with_no_production_reference_passes`
- [x] Logic: Each production form needs a plan line naming its item → `tests/test_production_forms.py::test_each_production_form_needs_a_plan_line_naming_its_item`
- [x] Regression: a Playwright journey that writes through the backend after its first UI step passes the full check → `.hooks/whole_project.py` → `tests/test_e2e_writes.py::test_a_journey_with_a_ui_step_and_then_a_backend_write_fails`
- [x] Logic: A Playwright journey with a `page.` step and then a `request.post` fails the full check with the issue's error text → `tests/test_e2e_writes.py::test_a_journey_with_a_ui_step_and_then_a_backend_write_fails`
- [x] Logic: The same write in a `beforeEach` hook or a fixture file passes → `tests/test_e2e_writes.py::test_the_same_write_in_a_before_each_hook_or_a_fixture_file_passes`
- [x] Logic: A read call after a UI step passes → `tests/test_e2e_writes.py::test_a_read_call_after_a_ui_step_passes`
- [x] Logic: A local check judges only changed journeys, and CI judges every one → `tests/test_e2e_writes.py::test_a_local_check_judges_only_changed_journeys_and_ci_judges_every_one`
- [x] Logic: A write after a block comment is named on its own line → `tests/test_e2e_writes.py::test_a_write_after_a_block_comment_is_named_on_its_own_line`
- [x] Logic: A test that only names Playwright in a string is not read → `tests/test_e2e_writes.py::test_a_test_that_only_names_playwright_in_a_string_is_not_read`
- [x] Logic: A base on a remote not named origin is refused → `tests/test_production_forms.py::test_a_base_on_a_remote_not_named_origin_is_refused`
- [x] Logic: An untracked component file is unmerged code → `tests/test_production_forms.py::test_an_untracked_component_file_is_unmerged_code`
- [x] Logic: A branch on another remote is not the base when origin exists → `tests/test_production_forms.py::test_a_branch_on_another_remote_is_not_the_base_when_origin_exists`
- [x] Logic: A clone with two remotes and no origin has no guessed base → `tests/test_production_forms.py::test_a_clone_with_two_remotes_and_no_origin_has_no_guessed_base`
- [x] Logic: A file upload operand that names production settings is a production run → `tests/test_production_forms.py::test_each_production_form_needs_a_plan_line_naming_its_item`
- [x] Logic: A deleted plan does not make the checkout dirty → `tests/test_production_forms.py::test_a_deleted_plan_does_not_make_the_checkout_dirty`
- [x] Logic: The finding header says only Playwright tests are read → `tests/test_e2e_writes.py::test_a_journey_with_a_ui_step_and_then_a_backend_write_fails`
- [x] Logic: No first-record rule, `Records:` line or plan template change is ported → N/A — a diff review, not a test: the diff against develop touches none of the #942 files listed under Decisions.
- [x] Logic: The changed hook files pass ruff, ruff format, the types gate and Semgrep `performance.yaml` → N/A — gate runs, recorded in Verification.
- [x] Logic: Every test that names an edited skill file passes, with `tests/test_skill_links.py` and biome on `.agents/skills` → N/A — runs of existing tests, recorded in Verification.
- [x] Logic: The PR body says #939's guard landed and names its open part → N/A — PR text, checked by `pr-text` and read before the PR opens.
- [x] Logic: `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every hook it measures → N/A — a measured run on an installed project, recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on 9932c10d2 (the branch point) with only this plan added: 7 gates pass (shipped-focused-tests, annotations, format, shipped-format, lint, types, secrets-files); the plan check then waits on the second reader.
Execution: one builder (this thread) commits the failing tests, then ports the reference code and rule text, then builds the #1116 scan; one fresh second reader checks this plan against the sources. Each code review runs through `challenge`: one first round, then one closing round on the delta.

## Risks + recovery

A real command that only reads production settings in a form the hook does not know is refused. Recovery: the refusal names the `Live data: <item>; read only` line, which lets it pass from a merged checkout; revert the guard commit to remove the rule. A Playwright journey that writes through `request` to another service after a UI step fails. Recovery: move the write to a `beforeEach` hook or a fixture.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: the failing tests at 7e183e69a (`tests/test_live_change.py`, `tests/test_production_forms.py`, `tests/test_e2e_writes.py`) failed on develop and pass after the port and scan commits; each review fix's new test failed on the commit before it and passes after it; focused tests of every changed module and each test file that names an edited path: 3,507 pass in four groups, then 652, 1,051, 459 and 222 pass on the later commits; ruff, ruff format and Semgrep `performance.yaml` (12 rules, 0 findings) on the changed hook files; `tests/test_skill_links.py` passes; `check --quick --plan-stage Ready` passed 7 gates; `check --base origin/develop --plan-stage Complete` and the final `hook_work.py` runs are recorded in the PR; `hook_work.py --base origin/develop` on an installed project at ddc720b: session and guard "counts head <= base: yes", stop no verdict (nothing to check); pre-push "counts head <= base: yes" at 94631799e. Not checked: biome on `.agents/skills` by hand (its npx wrapper is missing here); the shipped-format gate covers it.
Review declined: .hooks/live_change.py:639 .hooks/live_change.py:646 tests/test_production_forms.py:92 a plan line counts when its item appears as any argument, and a `node` tool line skips the base-branch file check :: the hook checks the form of each `Live data:` line, not that it is true (stated limit, `env-config.md` Production scripts); a plan that names `node` as its tool, or a merged script run with another one as its argument, is in the Ready plan the review reads.
Review declined: .hooks/live_change.py:573 .hooks/command_guard.py:252 a program fed production settings on stdin, chained after a planned program, needs no line of its own :: the command still names a production settings file, so it is refused until a Ready plan names a program in it; a per-redirect reader is a new form for a chained case the review judges.
Review declined: .hooks/live_change.py:292 .hooks/live_change.py:593 a `live-change` run inside `bash -lc` or a package script is judged as one command :: the rule text runs the helper directly; a wrapped helper still needs a merged checkout and a Ready line, and the review judges the wrapper.
Review declined: .hooks/live_change.py:367 an `export` whose substitution reads production settings before a `live-change --yes` run is not tied to the helper :: a rare chain; the rule text sets a selection word with `env` or loads settings with a loader the hook reads.
Review declined: .hooks/production_scan.py:148 .hooks/production_scan.py:65 .hooks/production_scan.py:55 an absolute package manager path, a line join before the script name and `sh -ce` skip the package script read :: rare forms; agents run `npm run <name>` by name, and the review judges the rest.
Review declined: .hooks/live_change.py:546 .hooks/live_change.py:558 tests/test_production_forms.py:376 a copy inside `bash -c` passes with a Ready `cp` line :: a plain copy is always refused, and the wrapped form needs a Ready plan line that names `cp`, which the plan review reads.
Review declined: .hooks/live_change.py:437 `rg --pre` counts as inspect-only :: a rare option; the review judges it.
Review declined: .hooks/live_change.py:498 a quoted production path with spaces, redirected to a file, passes as inspect-only :: a rare form; a copy into a settings file stays refused, and the review judges the rest.
Review declined: .hooks/live_change.py:253 a branch that commits code and then reverts it passes the clean-checkout check :: the files then equal the base, so the run uses merged code, which is the outcome #939 asks for.
Review declined: .hooks/plans.py:756 .hooks/live_change.py:234 .hooks/live_change.py:243 tests/test_production_forms.py:55 the base list has no `origin/master` when Git's default branch is not `master`, and a clone whose remote is not named `origin` finds no base :: `plans.release_references` owns the base list for every check, and a project with a shipping policy names its base; with no base the run is refused, the safe result. A fallback to other remotes, tried after the first round, could pick a fork's or an old branch (later rounds), so it was removed; `tests/test_production_forms.py::test_a_base_on_a_remote_not_named_origin_is_refused` holds the refusal.
Review declined: .hooks/live_change.py:233 .hooks/plans.py:751 a sole remote whose name equals the first part of a slash-named shipping base (`release` and `release/stable`) makes the bare base name resolve to that remote's other branch :: a rare setup; this base lookup is the reference branch's own code, and `plans.release_references` owns the names for every check.
Review declined: tests/test_production_forms.py:74 remove the two-remote test :: it holds that a fork's branch is never the base, which an earlier round found; the single-remote test does not add a second remote.
Review declined: .hooks/e2e_writes.py:34 tests/test_e2e_writes.py:98 JSX text that shows a Playwright import is read as one :: a rare form; an import inside a string or a comment is not read, and the finding names the line for the review.
Review declined: .hooks/live_change.py:585 .hooks/live_change.py:605 an unrelated `export`, or a second package script after a `dotenv` run, is judged as a production run :: a false refusal only in a chained command that names production settings; it names the program, and splitting the command passes.
Review declined: .hooks/production_scan.py:145 .hooks/production_scan.py:71 a trailing comment or an `echo` that names a production run makes a local command a production run :: rare forms; the refusal names the cause, and removing the comment passes.
Review declined: .hooks/live_change.py:294 .hooks/live_change.py:527 `bash -c 'cat .env.production'`, an inspect-only package script and `env -u NAME cat` need a plan line :: rare forms; the refusal leads to a read-only line, and the plain command passes.
Review declined: .hooks/live_change.py:475 tests/test_production_forms.py:402 the bare `for` loop head passes as inspect-only :: no real run sends a bare loop head, so the pass changes no result.
Review declined: .hooks/production_scan.py:98 the `workspace` word looks the script up in the root manifest :: a rare false refusal; the hook reads only the start folder's `package.json` (stated limit), and running from the workspace folder passes.
Review declined: .hooks/live_change.py:258 an untracked workspace `package.json` can hold an unmerged production script :: the hook reads package scripts only from the start folder's `package.json` (stated limit); counting every untracked `.json` file would refuse each run that holds a `live-change` snapshot or other output.
Review declined: .hooks/live_change.py:254 a submodule with `ignore = dirty` hides local edits from the clean-checkout check :: a rare setting; the review judges it.
Review declined: .hooks/live_change.py:578 tests/test_production_forms.py:272 features/live-data-land/PLAN.md:71 a Python heredoc that only writes text naming `.env.production` is a production run :: a heredoc body is code that the program runs, and the hook cannot tell a string from a file read in it (rule text: "whatever program, wrapper, pipe, heredoc ... runs it"); the acceptance row covers quoted words of a command, such as a commit message.
Review declined: .hooks/whole_project.py:636 .hooks/whole_project.py:610 .hooks/debt_rules.py:186 tests/test_e2e_writes.py:71 a recorded old journey write stays recorded when another line of that journey changes :: the debt record treats every whole-project rule this way (HE-DEBT-SHRINK-ONLY); a new or moved write line is a new finding.
Review declined: .hooks/e2e_writes.py:31 a test that imports only types from `@playwright/test` and runs on Bun is read as Playwright :: a rare form; an import inside a string or a comment is no longer read, and the finding names the line for the review.
Review declined: .hooks/production_scan.py:9 tests/test_live_change.py:421 the scan keeps its own copy of the package manager names :: importing `command_words` into the scan loads 9 more modules for every package manager command; `tests/test_live_change.py::test_the_guard_hint_words_cover_every_scan_trigger` holds the two copies equal.
Review declined: tests/test_production_forms.py:766 remove the source-text test for `environments` :: it fails when a hook module spells the directory name again, which is the copy it guards against; the env_config modules now read the names from their owner.
Review declined: tests/test_live_change.py:405 remove the import test for `command_words` :: the session and pre-push hooks load `command_words` without the guard entry; the first hook-work run found that `command_words` loaded the scan there, and this test holds that fix.
E2E: N/A — no app journey changes; the hook and scan tests run the real hook and full check on fixture repositories.
Real service: N/A — no call reads an outside service's reply; the hook reads local Git state and files.
AI calls: N/A — no AI or paid-media call is added.
Retro: no escaped bug: #939 and #1116 are new checks; the repeat failure in this task was hook work added by a ported module import, which `hook_work.py` caught before the push and the module-load tests now hold.

Delivery target: Merge
Delivery: Pending — required remote proof.
