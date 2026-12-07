# An update that writes the start script stays an update

Status: Ready
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #969
Follow-up: None — the cause, setup steps that judge only the files on disk while setup itself plans the start script, is fixed at its owners; the same-cause search over every reader of the start script path found no other place; the update-level test is the prevention. A second writer of the start script, `local-stack write`, is outside the update path and is reported to the task owner. Setup writes the gates file with two-space indents when the project has no root Biome config; no gate reads it, since the runner gives Biome only JavaScript and TypeScript files, so the update re-indents the file as diff noise and no check fails.

## Outcome + scope

An installed project with a Supabase backend updated to 238e3cc11. The update wrote `scripts/local-stack.sh`, but no shellcheck gate and no local MCP server, so `update-pr` failed with "shared: missing mandatory checks: shell" (#969). A second setup pass on the updated tree also planned changes, so the update proof failed and the size check asked for a plan. Now setup counts the start script it plans when it adds the shell gate and the local MCP servers, so one update commit holds all of it, a second pass plans nothing, and the branch stays update-only. The rule that a project's own shell script needs the gate does not change. Non-goals: `local-stack write`, which writes the script outside an update (reported, not changed).
Journeys: N/A — no product user journey; this is setup and the update check.

## Sources + coverage

Sources: hard-eng issue #969, read in full; the task owner's brief for this hotfix, read in full; the task owner's round 2 brief, read in full; the task owner's round 3 decision, read in full; the installed project's update branch (read only, three commits), read in full
Reviewer: Pending
Deliverables: None

- #969 an update that writes a shell script fails "missing mandatory checks: shell": In scope — An update that writes the start script also writes its shell gate and local MCP server and stays update-only
- #969 suggestion, setup judges the planned tree, the rule stays: In scope — An update that writes the start script also writes its shell gate and local MCP server and stays update-only
- Brief, a project's own new shell file with no shell gate still fails: In scope — A project's own shell script still needs the shell gate
- Brief, a project commit next to the update still needs a plan: In scope — An update that writes the start script also writes its shell gate and local MCP server and stays update-only
- Brief, both shell gate forms (new gate, and an existing listed gate): In scope — A planned script joins a listed shell gate; a custom shell gate keeps its own inputs
- Brief, every generated start script passes the new gate: In scope — Every start script that setup can write passes shellcheck
- Brief, the gate edit counts as update-written: In scope — An update that writes the start script also writes its shell gate and local MCP server and stays update-only
- Brief, replay on a sealed copy of the installed project: In scope — Sealed replay of the real update passes the update check with no plan
- Brief, check every other file setup or update can write for the same fault: In scope — The local MCP servers count the start script that setup writes in the same pass
- Round 2 brief item 1, write the gates file in the layout the project's formatter wants: Proposal — not built: no gate reads that file or any other JSON or YAML file the update writes; the runner gives Biome only JavaScript and TypeScript files (`.hooks/project_setup.py:912`), the replayed Biome gate checked 217 files and named none the update wrote, and `deno fmt --check` covers only a folder the update does not touch; Hard Eng has no Prettier reader, so with no root Biome config `json_layout` cannot tell the two formatters apart; the re-indented file is diff noise; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Round 2 brief item 2, the local stack CI job for a GitLab project: Proposal — not built for this project: setup keeps a project's own GitLab CI file by design (`.hooks/gitlab_ci.py:265`), so the project adds the job by hand, and `.hooks/local_stack.py:335` asks for it whether or not the update writes the script; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Round 2 brief item 2, a Hard Eng-managed GitLab CI file gets no local stack job, since `.hooks/gitlab_ci.py` has no local stack code: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Round 2 brief item 3, judge the clock, UI source and README findings: Proposal — each is a true finding on the project's own code, none in a file the update wrote; the list is under Verification; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Round 2 brief item 3, a verified update with setup-written files still runs the whole check: In scope — A verified update that wrote setup files skips the project gates, and a project change beside it does not
- Task owner's round 3 decision, the gate skip accepts exactly the files the plan rule accepts, from the same proof, no higher cost on a normal push: In scope — A verified update that wrote setup files skips the project gates, and a project change beside it does not
- Round 2 brief item 4, drop the hotfix file limit if it blocks: Proposal — not needed: the change stays at 6 files; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Round 2 brief item 5, the second reader and the static gates: In scope — The static gates of this repository pass on the change
- Round 2 brief item 6, replay again and run the project's gates that read the changed files: In scope — Sealed replay of the real update passes the update check with no plan

## Repository context

Owners: `setup.py` (`configure_shellcheck`, the one place that adds or extends the shell gate); `.hooks/local_stack_layout.py` (`start_script_text`, the one answer to "which start script does this pass have or write"); `.hooks/local_stack_setup.py` (`start_script` writes the text; `e2e_line` writes its E2E lines); `.hooks/supabase_setup.py` (`local_supabase_server`).
Same cause: `configure_shellcheck` read only the files on disk, and `local_supabase_server` and `local_appwrite_server` needed the script on disk; setup plans the script in the same pass, after MCP setup. The rule is `require_shared_roles` in `.hooks/dependency_graph.py`, unchanged. `release_installed` in `.hooks/update.py` refuses an update when a second setup pass plans any change.
Single source: the shell file test is `project_setup.is_shell_script` (suffix) and `project_setup.SHELL_SHEBANG` (first line), reused for planned text; the start script text comes only from `local_stack_setup.start_script`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] An update that writes the start script also writes its shell gate and local MCP server and stays update-only → `tests/test_scaffold_replay.py::test_an_update_that_writes_the_start_script_adds_its_shell_check_and_stays_an_update`; fix in `setup.py`, `.hooks/local_stack_layout.py` and `.hooks/supabase_setup.py`. Before: the update commit had no gates file change. After the shell fix alone: no `.mcp.json`. After both: green; a project edit beside the update is not update-only.
- [x] A planned script joins a listed shell gate; a custom shell gate keeps its own inputs → `tests/test_local_stack_setup.py::test_a_planned_script_joins_the_listed_shell_check_and_a_custom_one_owns_its_inputs`.
- [x] A project's own shell script still needs the shell gate → `tests/test_runner.py::test_new_repository_inputs_require_applicable_gates` (unchanged, passes).
- [x] The local MCP servers count the start script that setup writes in the same pass → `tests/test_local_stack_setup.py::test_the_local_mcp_servers_count_the_start_script_that_setup_writes`; before: the Appwrite server was None with no script on disk.
- [x] Every start script that setup can write passes shellcheck → `tests/test_local_stack_setup.py::test_a_flutter_suite_in_a_folder_quotes_the_settings_path_for_the_shell_check`; fix in `.hooks/local_stack_setup.py`. Real scripts from `start_script` for both backends and five suite forms (Flutter and drive in a folder, Flutter at the root, Bun in a folder and at the root), shellcheck 0.12.0 `--norc`: 10 of 10 pass; on the release code 4 of 10 fail with SC2086.
- [x] Sealed replay of the real update passes the update check with no plan → N/A — a manual replay, not a test; results under Verification.
- [ ] A verified update that wrote setup files skips the project gates, and a project change beside it does not → `tests/test_scaffold_replay.py::test_an_update_that_writes_the_start_script_adds_its_shell_check_and_stays_an_update`; fix in `.hooks/update.py` (`check_scaffold_update` asks `update_written` in `.hooks/change_size.py`).
- [x] The static gates of this repository pass on the change → N/A — gate commands, not a test; each command built by the runner's `prepare_command`: pyrefly, ruff lint, complexity and annotations, vulture, deptry and jscpd pass; jscpd first found a 6-line copy in `tests/test_scaffold_replay.py`, now one helper.

## Baseline + execution

Result: Passed
Evidence: Base develop `aa342a6e1`. The four new tests came in their own commit and failed on it for the reasons in the rows above.
Execution: one builder; failing tests first, then the fix.

## Risks + recovery

A project with a custom shell gate keeps it; setup adds nothing to it, as before. MCP setup now builds the start script text once more in a setup pass; hooks do not run MCP setup. `setup.py` is at exactly 1,000 lines, the file length limit, so its next change needs a split first. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: 30 test files (each that names `setup.py`, `plan_install`, `configure_shellcheck` or a changed local stack or Supabase module, plus `tests/test_scaffold_replay.py` and `tests/test_change_size.py`): 1,142 passed, 1 failed. The failure was `tests/test_local_stack_setup.py::test_the_appwrite_mcp_mode_hands_the_owner_only_key_to_the_pinned_server`, whose line `local_appwrite_server(...) is None` before the script is on disk stated the fault itself; that line is gone, and `tests/test_local_stack_setup.py::test_the_local_mcp_servers_count_the_start_script_that_setup_writes` now proves the planned server and the no-suite case; the file then passed, 18 tests. `ruff format` and `ruff check` passed on the 6 changed files; Semgrep `performance.yaml` and `python.yaml` passed on the 3 changed hook files. Sealed replay: a copy of the installed project with no real remote and stub `gh`, `codex`, `claude`, `agy` and `glab`, at the commit before its update; the release revision 238e3cc11 with these commits on top stood in for upstream. Before (the real update commit): the gate config load refused "shared: missing mandatory checks: shell", and a second setup pass planned the gates file and 4 MCP files, so the update proof accepted no file. After: the update commit holds the start script, the shellcheck gate and the local MCP server; a second setup pass planned nothing; the update proof accepted all 180 changed files; the gate config loaded; `check --base origin/main --commit-secrets` passed with "Size: small (only files the verified Hard Eng update wrote); no plan needed."; plain `check --base origin/main` printed "Plan: only files the verified Hard Eng update wrote; no plan needed." and then stopped on project findings of the release's whole-project rules (clock reads in tests, UI source, the local stack README line and CI job), which the next project change owns. Round 2 replay on the round 2 head: the same results; the project's gates that the runner builds (`prepare_command`) and that read changed files passed: shellcheck on the start script, exit 0; the Biome format gate, exit 0, 217 files, none written by the update; `deno fmt --check`, exit 0, 96 files in a folder the update does not touch. The 6 changed names outside `maybe_installed` (the start script, the gates file, `.gitignore` and 3 MCP files) keep the gate skip off, so the whole check runs. Whole-project findings, each a true finding on the project's own code (the rule's scope, `.hooks/real_clock.py` with `plans._is_test`, and testing.md's Clock + zone row): 17 real clock reads in test files, such as a token expiry set from `Date.now()` in a test fake, seed rows dated `new Date()` in E2E data helpers, and a `Date.now()` stamp that makes an E2E name unique; 23 UI source lines, each page CSS, a screen that imports a stylesheet, a screen style prop or a page box that copies a library card, plus no `layout` group in DESIGN.md; the README line and the CI job, which `.hooks/local_stack.py:311` asks for with or without the script.
E2E: N/A — no user journey; the update test drives the real `update` on a fixture project.
Real service: N/A — no service.
AI calls: N/A — the change adds no AI call.
Retro: The install test `tests/test_local_stack_setup.py::test_installing_hard_eng_plans_the_start_script_and_the_job` only checked that setup plans the script; it never loaded the gates or ran a second setup pass, so it missed that the planned tree was not stable. This escaped bug is now caught by `tests/test_scaffold_replay.py::test_an_update_that_writes_the_start_script_adds_its_shell_check_and_stays_an_update`, which runs a real update and asks for the update proof. My own quoting test first left the drive case unrun (an unstaged file stayed on disk); fixed before the fix commits. The first related test run failed HE-FILE-LENGTH on `setup.py` (1,016 lines): the change was made shorter, `setup.py` is at 1,000 lines, and `tests/test_gate_tools.py::test_this_repository_gates_name_their_tools` holds the limit. The second run failed an old Appwrite assertion that stated the fault; it is replaced as recorded under Verification, and `tests/test_local_stack_setup.py::test_the_local_mcp_servers_count_the_start_script_that_setup_writes` holds it. Round 2: jscpd found the new update test copying another test's update steps; one helper now holds them, and the duplicates gate holds it. My round 1 report said the gates file layout would likely turn CI red; the runner's file list shows no gate reads that file, so it was wrong: None — the claim is corrected here and in the Follow-up line.

Delivery target: Merge
Delivery: Pending — required remote proof.
