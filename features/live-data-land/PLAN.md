# Production data changes need a merged script and a Ready plan; an E2E journey may not write the step under proof through the backend

Status: Ready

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
- #1116 quick check on changed E2E files only: In scope — An unchanged journey file is not judged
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
Decision: #1116 judges only the changed files when the check knows them, as the issue asks, also in CI; with no changed set, every file.
Decision: the reference branch's one-line pointer in `requirements.md` moves to the Live rows steps in `integrations.md`, which develop now owns; `requirements.md` is 39 bytes under the 36,000-byte limit that Codex reads.
Decision: the reference branch's #942 parts stay out: `plan_records.py`, its hook in `plan_runs.py`, the plan template's `Records:` line, the `Records:` line in `tests/conftest.py`, `plan_records` in `known_first_party`, the `tests/test_plan_runs.py` record tests, `tests/agent_live_cases.py` with its test file and shard-time entries, and the stop-hook record pattern test.
Decision: the reference branch's agent judge case is not ported: its plan states the production case cannot tell the rule text from the hook message, and its other case is #942's.

## Acceptance + steps

- [ ] Regression: a production-credential run from an unmerged branch passes the command hook → `.hooks/command_guard.py` `.hooks/live_change.py` → `tests/test_live_change.py::test_a_production_run_of_a_script_that_is_not_on_the_base_branch_is_refused`
- [ ] Logic: A production run of a script that is not on the base branch is refused → `tests/test_live_change.py::test_a_production_run_of_a_script_that_is_not_on_the_base_branch_is_refused`
- [ ] Logic: A production run of a script with local edits is refused → `tests/test_live_change.py::test_a_production_run_of_a_script_with_local_edits_is_refused`
- [ ] Logic: A production run of a merged script with no Ready plan line is refused → `tests/test_live_change.py::test_a_production_run_of_a_merged_script_needs_a_ready_plan_line`
- [ ] Logic: A Ready plan line with no dry-run count is refused as a malformed line → `tests/test_live_change.py::test_a_production_run_of_a_merged_script_needs_a_ready_plan_line`
- [ ] Logic: A run with test or local settings passes → `tests/test_live_change.py::test_a_run_with_test_or_local_settings_passes`
- [ ] Logic: The helper with a merged script and a Ready plan line passes, and the same call with an unmerged script is refused → `tests/test_live_change.py::test_the_helper_passes_a_merged_script_with_a_ready_plan_and_refuses_an_unmerged_one`
- [ ] Logic: a command with no prod or package manager word loads no new module → `tests/test_live_change.py::test_a_command_with_no_prod_or_package_manager_loads_no_new_module`
- [ ] Logic: An inspect-only command or a quoted mention of a production file passes → `tests/test_production_forms.py::test_an_inspect_only_command_or_one_with_no_production_reference_passes`
- [ ] Logic: Each production form needs a plan line naming its item → `tests/test_production_forms.py::test_each_production_form_needs_a_plan_line_naming_its_item`
- [ ] Regression: a Playwright journey that writes through the backend after its first UI step passes the full check → `.hooks/whole_project.py` → `tests/test_e2e_writes.py::test_a_journey_with_a_ui_step_and_then_a_backend_write_fails`
- [ ] Logic: A Playwright journey with a `page.` step and then a `request.post` fails the full check with the issue's error text → `tests/test_e2e_writes.py::test_a_journey_with_a_ui_step_and_then_a_backend_write_fails`
- [ ] Logic: The same write in a `beforeEach` hook or a fixture file passes → `tests/test_e2e_writes.py::test_the_same_write_in_a_before_each_hook_or_a_fixture_file_passes`
- [ ] Logic: A read call after a UI step passes → `tests/test_e2e_writes.py::test_a_read_call_after_a_ui_step_passes`
- [ ] Logic: An unchanged journey file is not judged → `tests/test_e2e_writes.py::test_an_unchanged_journey_is_not_judged`
- [ ] Logic: The finding header says only Playwright tests are read → `tests/test_e2e_writes.py::test_a_journey_with_a_ui_step_and_then_a_backend_write_fails`
- [ ] Logic: No first-record rule, `Records:` line or plan template change is ported → N/A — a diff review, not a test: the diff against develop touches none of the #942 files listed under Decisions.
- [ ] Logic: The changed hook files pass ruff, ruff format, the types gate and Semgrep `performance.yaml` → N/A — gate runs, recorded in Verification.
- [ ] Logic: Every test that names an edited skill file passes, with `tests/test_skill_links.py` and biome on `.agents/skills` → N/A — runs of existing tests, recorded in Verification.
- [ ] Logic: The PR body says #939's guard landed and names its open part → N/A — PR text, checked by `pr-text` and read before the PR opens.
- [ ] Logic: `hook_work.py --base origin/develop` prints "counts head <= base: yes" for every hook it measures → N/A — a measured run on an installed project, recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick` on 9932c10d2 (the branch point) with only this plan added: 7 gates pass (shipped-focused-tests, annotations, format, shipped-format, lint, types, secrets-files); the plan check then waits on the second reader.
Execution: one builder (this thread) commits the failing tests, then ports the reference code and rule text, then builds the #1116 scan; one fresh second reader checks this plan against the sources. Each code review runs through `challenge`: one first round, then one closing round on the delta.

## Risks + recovery

A real command that only reads production settings in a form the hook does not know is refused. Recovery: the refusal names the `Live data: <item>; read only` line, which lets it pass from a merged checkout; revert the guard commit to remove the rule. A Playwright journey that writes through `request` to another service after a UI step fails. Recovery: move the write to a `beforeEach` hook or a fixture.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no app journey changes; the hook and scan tests run the real hook and full check on fixture repositories.
Real service: N/A — no call reads an outside service's reply; the hook reads local Git state and files.
AI calls: N/A — no AI or paid-media call is added.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
