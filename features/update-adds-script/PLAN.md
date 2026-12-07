# An update that writes the start script stays an update

Status: Ready
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #969
Follow-up: None — the cause, setup steps that judge only the files on disk while setup itself plans the start script, is fixed at its owners; the same-cause search over every reader of the start script path found no other place; the update-level test is the prevention. A second writer of the start script, `local-stack write`, is outside the update path and is reported to the task owner.

## Outcome + scope

An installed project with a Supabase backend updated to 238e3cc11. The update wrote `scripts/local-stack.sh`, but no shellcheck gate and no local MCP server, so `update-pr` failed with "shared: missing mandatory checks: shell" (#969). A second setup pass on the updated tree also planned changes, so the update proof failed and the size check asked for a plan. Now setup counts the start script it plans when it adds the shell gate and the local MCP servers, so one update commit holds all of it, a second pass plans nothing, and the branch stays update-only. The rule that a project's own shell script needs the gate does not change. Non-goals: `local-stack write`, which writes the script outside an update (reported, not changed).
Journeys: N/A — no product user journey; this is setup and the update check.

## Sources + coverage

Sources: hard-eng issue #969, read in full; the task owner's brief for this hotfix, read in full; the installed project's update branch (read only, three commits), read in full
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

## Repository context

Owners: `setup.py` (`configure_shellcheck`, the one place that adds or extends the shell gate); `.hooks/local_stack_layout.py` (`start_script_text`, the one answer to "which start script does this pass have or write"); `.hooks/local_stack_setup.py` (`start_script` writes the text; `e2e_line` writes its E2E lines); `.hooks/supabase_setup.py` (`local_supabase_server`).
Same cause: `configure_shellcheck` read only the files on disk, and `local_supabase_server` and `local_appwrite_server` needed the script on disk; setup plans the script in the same pass, after MCP setup. The rule is `require_shared_roles` in `.hooks/dependency_graph.py`, unchanged. `release_installed` in `.hooks/update.py` refuses an update when a second setup pass plans any change.
Single source: the shell file test is `project_setup.is_shell_script` (suffix) and `project_setup.SHELL_SHEBANG` (first line), reused for planned text; the start script text comes only from `local_stack_setup.start_script`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] An update that writes the start script also writes its shell gate and local MCP server and stays update-only → `tests/test_scaffold_replay.py::test_an_update_that_writes_the_start_script_adds_its_shell_check_and_stays_an_update`; fix in `setup.py`, `.hooks/local_stack_layout.py` and `.hooks/supabase_setup.py`.
- [ ] A planned script joins a listed shell gate; a custom shell gate keeps its own inputs → `tests/test_local_stack_setup.py::test_a_planned_script_joins_the_listed_shell_check_and_a_custom_one_owns_its_inputs`.
- [ ] A project's own shell script still needs the shell gate → `tests/test_runner.py::test_new_repository_inputs_require_applicable_gates` (unchanged, passes).
- [ ] The local MCP servers count the start script that setup writes in the same pass → `tests/test_local_stack_setup.py::test_the_local_mcp_servers_count_the_start_script_that_setup_writes`.
- [ ] Every start script that setup can write passes shellcheck → `tests/test_local_stack_setup.py::test_a_flutter_suite_in_a_folder_quotes_the_settings_path_for_the_shell_check`; fix in `.hooks/local_stack_setup.py`.
- [ ] Sealed replay of the real update passes the update check with no plan → N/A — a manual replay, not a test.

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: one builder; failing tests first, then the fix.

## Risks + recovery

A project with a custom shell gate keeps it; setup adds nothing to it, as before. MCP setup now builds the start script text once more in a setup pass; hooks do not run MCP setup. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the update test drives the real `update` on a fixture project.
Real service: N/A — no service.
AI calls: N/A — the change adds no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
