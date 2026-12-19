# Build output note: a failed build gate names an old build output folder

Status: Complete

## Outcome + scope

When a gate of role `build` fails and its package held a known build output folder before the gate command started, the failure output gains one note (#1537). The note names the folder and its age, says when a development server folder is inside, and gives the remove command to run by hand and the gate's rerun line. Non-goals: Hard Eng removes no folder, reruns nothing, refuses nothing, scans no process, changes no framework config and reads no framework output-folder setting; no new gate, setting, flag or environment variable.
Journeys: N/A — command-line tool change (`check` failure text); no user-facing screen journey.

## Sources + coverage

Sources: GitHub issue #1537 (body, no comments), read in full; the coordinator brief of 19 Dec for this build, read in full; https://nextjs.org/docs/app/guides/upgrading/version-16 (section "Concurrent `dev` and `build`"), read in full; https://nextjs.org/docs/app/api-reference/cli/next (`next dev` "Good to know" and `next typegen` output), read in full; https://nextjs.org/docs/app/api-reference/config/next-config-js/distDir, read in full.
Reviewer: a second reader of another model family, started by the coordinator, read only the sources and this plan at its first commit (e991ec615 after the rebase onto develop 1a0ab184c). It found 6 items; the coordinator ruled on each and each is repaired here: a row and a test for the order of the note's parts; the regression replay and the commit-order check in Execution and Verification; the `stat` count, with the coordinator's amended limit and a test on a passing build; the brief, not the issue, as the source of the age, remove-command and server rows; the candidate A row without a condition of my own; the `distDir` limit says that an old default folder still gets the note.
Deliverables: None

- #1537 point 3 (a failure that a clean rebuild removes names the folder): In scope — A failed build whose package held `.next` before the run prints one note
- Brief "The outcome" point 1, folder age and the remove command: In scope — A failed build whose package held `.next` before the run prints one note
- Brief "The outcome" point 1, the note starts with its condition and gives the remove command before the rerun line: In scope — The note starts with its condition
- Brief "The outcome" point 1, a development server folder inside: In scope — A development server folder inside the old output asks to stop that server first
- #1537 points 1 and 2 (what runs before a build gate today; a per-stack separate or clean output folder, or a refusal for a live server): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator brief of 19 Dec names "The outcome (candidate B only)"; the study of 19 Dec answers point 1
- Brief: the note never blocks and prints nothing when the build passes or held no known folder before the run: In scope — A passing build prints no note
- Brief: one owner for the folder list, read by `ship cleanup` and the note: In scope — `ship cleanup` still judges the same folders after the move
- Brief: no hook gets slower: In scope — A quick check loads no note module and reads no output folder
- Coordinator ruling of 19 Dec on the `stat` count, amended the same day (nothing at turn end; one directory listing for each known folder name beside that gate's manifest, and one `stat` more only when the listing holds an entry other than `types`): In scope — A passing build of a `javascript` package looks at one folder name
- Coordinator ruling of 19 Dec: a folder that holds only what `next typegen` writes is no earlier build: In scope — A failed build whose `.next` held only `types` before the run prints no note
- Brief: a reader of a framework's own output-folder setting: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the coordinator brief of 19 Dec leaves this reader out of this step

## Repository context

Owners: `.hooks/gate_runner.py` (`run_gate`: runs one gate and prints the `Rerun:` line through `process_group.emit_rerun` after a failure), `.hooks/process_group.py` (`emit_rerun`, `rerun_note`, `remembered_output`), `.hooks/worktree_cleanup.py` (`regenerable` reads `OUTPUT_FOLDERS`), `.hooks/project_files.py` (project file layout: `INSTALL_LOCKS`, `PACKAGE_MANIFESTS`; loaded by every hook entry), new `.hooks/build_output_note.py`.
Same cause: a failure caused by the state of the checkout, not by the change, that the gate output does not name. Searched `.hooks` for failure notes on that state (`command grep -n "_note(" .hooks/*.py`): `process_group.generated_files_note` (missing generated Dart files) and `tool_setup.lost_scanner_note` (a scanner gone from uv's cache) already name their cause; no note names a build output folder. Earlier fixes of this cause: none. Other places: the Dart tests gate and a Flutter `build/` folder (study of 19 Dec, part 6) have no `build` role, so this rule does not reach them; not checked further.
Single source: "which folders a tool writes beside its manifest" → `project_files.OUTPUT_FOLDERS`, moved from `worktree_cleanup.py`; its build part `project_files.BUILD_OUTPUT_FOLDERS` is the list the note reads. Searched `.hooks` for `.next` and `OUTPUT_FOLDERS`: `fallow_resolved.py`, `ui_css_imports.py` and `ui_whole.py` hold skip lists of other tools with other purposes (files that a scan must skip), not folders that a tool writes beside a manifest; they stay. `process_group.INSTALL_FOLDERS` names install folders for the install mark, a different question. No copy found.
Sizes at the start: `.hooks/process_group.py` 1,000 (limit 1,000; not changed), `.hooks/gate_runner.py` 985 (995 after the fix and the rebase onto 1a0ab184c, which adds 3 lines in `check`), `.hooks/worktree_cleanup.py` 991 (982 after the move), `.hooks/project_files.py` 912 (925 after the fix); new `.hooks/build_output_note.py` 88.
First-party list: since `355d89813` the declarations gate takes first-party names from the hook folder, so no hand list in `pyproject.toml` needs the new module; the static check proves it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 19 Dec 2026 for issue #1537 ("First priority for the owner"; "The outcome (candidate B only)"). "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decision: `OUTPUT_FOLDERS` moves to `project_files.py`, which every hook entry already loads, so the move adds no module load to any path; `worktree_cleanup` imports it from there. The move is its own commit. The fix then splits it: `BUILD_OUTPUT_FOLDERS` holds `build`, `.gradle`, `target` and `.next`; `OUTPUT_FOLDERS` is the dependency folders (`node_modules`, `.dart_tool`, `Pods`, `vendor`) plus `BUILD_OUTPUT_FOLDERS`, so `ship cleanup` judges the same eight folders.
Decision: `generated_files_note` stays in `process_group.py`. `remembered_output` runs for every gate, quick gates too; moving that note to the new module would load it when a quick Dart analysis fails at turn end.
Decision: `run_gate` reads the role once (`role = gate.get("role")`, which `note_install` now reuses, so other gates make no new call) and calls `build_note_maker` only when `role == "build"`, before `run_limited_gate`; only that call loads `build_output_note`. `build_output_note.note_maker` takes the folder look before the run and returns the call that writes the note after a failure. `run_gate` stays at complexity 10, its value on develop. The folder names to look at come from the group's language through `gate_config.LANGUAGES` with no file access, so the manifest decides them: a `javascript` group looks only at `.next`, a `dart` group only at `build`. A group with no language looks at nothing and gets no note. Each name costs one `os.listdir` before the run (coordinator's choice B, 19 Dec). A folder that is missing, empty or holds only what `next typegen` writes (`types` for `.next`) stops there: 1 call. A folder with any other entry gets one `os.stat` more for its time, read before the build rewrites it: 2 calls. A passing build does nothing more.
Decision: whether `.next/dev` was there comes from the same listing, so a failure makes no further look at the folder. It prints after the `Rerun:` line through the `note` slot of `emit_rerun`, so the text that `debt` stores for the gate stays the same. No note when the gate hit its time limit (`gate_times.STOPPED_AT_LIMIT`) or the check was stopped (`process_group.STOPPED`); `build_output_note` tests both.
Decision: the note's rerun line is `process_group.rerun_note` with the same groups that `emit_rerun` gets, so it equals the printed `Rerun:` line. The remove command is `rm -rf <path from the repository root>`, quoted with `shlex.quote`; a package at `.` gives `rm -rf .next`.
Limit: default folder names only. Hard Eng does not read `distDir` or any other output-folder setting, so a project that moves its output gets no note for the moved folder. An old default folder left in the package (such as `.next` after `distDir` moved) still gets the note; its condition and "may" keep it true, since the build may not read that folder. For JavaScript the list holds only `.next`; `dist`, `build` and `out` beside `package.json` are not in it, because adding them would change what `ship cleanup` judges.
Decision: on a Next.js package the `types` gate runs `next typegen` (`untrusted_input.next_route_types`), which writes `<distDir>/types` (Next.js CLI page), so `.next` is usually there before the build gate, even in a fresh checkout. A folder that holds only `types` is no earlier build, so it gives no note; a note that showed on nearly every failure would be noise. Checked against the real tool: `bun x next typegen` (Next.js 16.1.1) in a new scratch app with no `.next`, run twice, left `.next` holding only `types` (3 files inside); 1 input, the listing and the code agree.
Limit: the typegen entry list comes from one Next.js version (16.1.1); a later version that writes another entry beside `types` would make the note show again on such folders. The note does not call the folder old; its age line says how old it is.
Limit: the note also shows for a real code failure while an old folder is present. Its first words make it conditional; the cost of a wrong steer is one extra build.
Limit: `run_gate` sees only that the gate failed, so the note also shows when the command could not start (a missing tool). The tool error names no changed file, so the agent may remove the folder for nothing; the cost is one extra build.
Limit: a `build` gate of a group with no language gets no note, because no manifest names its folders; I chose that over one `stat` per folder name, which the coordinator's ruling also allowed. Setup writes such a gate for a JavaScript workspace root that has no sources of its own: `project_setup.adapt_workspaces` keeps its `build` gate and removes its `language`. Its member packages keep their own `build` gates with the `javascript` language, so a Next.js app inside a workspace still gets the note from its own gate.
Decision: the note's rerun line is the plain command, with no `Rerun:` word, so no reader of the log counts a second rerun line; `failed_gates.FAILED_COMMAND_LINE` finds the same failed gates with and without the note.

## Acceptance + steps

Each fix follows a failing test committed first. Commit order: this plan; the guard test for `ship cleanup`; red `tests/test_build_output_note.py` with the second reader's repairs to this plan; the move of `OUTPUT_FOLDERS`; the fix; later repairs; then red tests for the typegen-only folder and the listing count, before that fix.

- [x] Logic: `ship cleanup` still judges the same folders after the move: each of the eight folder names beside its manifest is regenerable, and `dist` beside `package.json` is not → `tests/test_build_output_note.py::test_ship_cleanup_still_judges_the_same_folders`.
- [x] Regression: A failed build whose package held `.next` before the run prints one note that names the folder, its age, the remove command and a rerun line equal to the printed `Rerun:` line, for a package at `web` and at `.` → `tests/test_build_output_note.py::test_a_failed_build_with_an_old_output_folder_names_the_folder`, after the fix in `.hooks/gate_runner.py`, `.hooks/build_output_note.py` and `.hooks/project_files.py`.
- [x] Logic: The note starts with its condition ("If the error names no file that you changed"), then names the folder and its age, then gives the remove command, then the rerun line, in that order → `tests/test_build_output_note.py::test_the_note_starts_with_its_condition_and_gives_the_remove_command_before_the_rerun_line`.
- [x] Logic: A failed build whose `.next` held only `types` before the run prints no note, an empty `.next` prints no note, and a `.next` with `types` and one other entry prints it → `tests/test_build_output_note.py::test_a_folder_that_holds_only_typegen_output_prints_no_note`.
- [x] Logic: A development server folder inside the old output asks to stop that server first → `tests/test_build_output_note.py::test_a_dev_server_folder_inside_asks_to_stop_the_server_first`.
- [x] Logic: The same failed build with no output folder prints no note, and with only `node_modules` it prints no note → `tests/test_build_output_note.py::test_a_failed_build_with_no_output_folder_prints_no_note`.
- [x] Logic: A passing build prints no note → `tests/test_build_output_note.py::test_a_passing_build_prints_no_note`.
- [x] Logic: A folder that the failing build made itself prints no note → `tests/test_build_output_note.py::test_a_folder_that_the_failing_build_made_prints_no_note`.
- [x] Logic: A failed gate of another role prints no note → `tests/test_build_output_note.py::test_a_failed_gate_of_another_role_prints_no_note`.
- [x] Logic: A build stopped at its time limit (its key is in `gate_times.STOPPED_AT_LIMIT`) prints no note; the test fails when that guard is removed → `tests/test_build_output_note.py::test_a_build_stopped_at_its_time_limit_prints_no_note`.
- [x] Logic: A passing build of a `javascript` package looks at one folder name: one `os.listdir` of `.next` when it holds only `types` (1 call), and that listing plus one `os.stat` of `.next` when it holds earlier output (2 calls); no other output-folder, `dev` or manifest look; a failed build adds no third look at `.next` → `tests/test_build_output_note.py::test_a_passing_build_looks_at_one_folder_name` and `tests/test_build_output_note.py::test_a_failed_build_with_an_old_output_folder_names_the_folder`.
- [x] Logic: A check that is being stopped prints no note; the test fails when that guard is removed → `tests/test_build_output_note.py::test_a_stopped_check_prints_no_note`.
- [x] Logic: The note changes no exit code and no other output: the failed build gives the same result and, without the note lines and elapsed times, the same output with and without the folder → `tests/test_build_output_note.py::test_the_note_changes_no_result_and_no_other_output`.
- [x] Logic: A quick check loads no note module and reads no output folder; a full check of the same project loads it for the build gate, and its group with no language reads no output folder → `tests/test_build_output_note.py::test_a_quick_check_loads_no_note_module_and_reads_no_output_folder`; the existing module-load tests `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module` and `tests/test_gate_speed.py::test_stop_with_shards_set_loads_no_shard_module` pass unchanged.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on develop 8c2b99e25 in a clean worktree: exit 0.
Execution: one builder, in the commit order above; focused tests and `check --base origin/develop --static` and `--quick` after each code commit; at the end, in one `flock` call, the focused tests and `check --base origin/develop --shard rest`; then the regression replay of each `Regression:` row on the tree before its fix with the head's tests laid over it, and the commit-order check `plan_order.order_problem(Path.cwd(), "origin/develop")`, which must give `None`. The coordinator runs `challenge`, `hook_work` and the Complete check, and pushes.

## Risks + recovery

Risk: a wrong steer on a real code failure. Recovery: the note is conditional and never blocks; the agent loses one build.
Risk: the folder time is the time of the folder entry, not of its newest file. Recovery: the note says "last changed", which is what the time is.

## ux_reference

N/A — no screen; the change is command-line text.

## Verification

Result: Passed
Evidence: on the builder's head (19 Dec, logs kept outside the repository): before the fix, 7 of the new tests failed by assertion and the guard test passed; after the fix `tests/test_build_output_note.py` 29 passed; after the typegen fix (red first: 6 failed by assertion) 33 passed. The time-limit and stop tests each fail when their guard is removed for one run. Focused run of the files that name a changed module or `run_gate` (`test_build_output_note`, `test_check_controls`, `test_debt`, `test_check_signals`, `test_current_files_gitleaks`, `test_quick_dart_analysis`, `test_worktree_ignored`, `test_worktree_cleanup`, `test_ship_cleanup`, `test_worktree_merged`, `test_snapshot_imports`, `test_gate_speed`, `test_line_counts`, `test_gitlab_ci`): 462 passed; `tests/test_updates.py -k react_doctor` 1 passed; `tests/test_agent_hooks.py -k claude_email` 1 passed. `check --base origin/develop --static` and `--quick` after each code commit: every gate passed (complexity, declarations with the new module, duplicates, dead-code, security, format, lint, types); each exit 1 came only from "plan is Ready; this check requires Complete". `hot-paths` on the four changed hook files: 0 findings. The first `check --base origin/develop --shard rest` found one fault, a test that read the real clock; the test now uses a fixed clock (its own commit). Regression replay: `test_a_failed_build_with_an_old_output_folder_names_the_folder` on c45d7c4bb (the parent of f085e3057, the first commit that changes a named file) with the head's tests laid over it: collected, 2 failed by assertion. Commit order: `plan_order.order_problem` gave `None`. Not run by the builder: `challenge`, `hook_work` and the Complete check, which the coordinator runs. Independent review by another model family: round 1 gave one required point (a passing build could print the note when a recorded finding turned the result into a failure); it was fixed with a failing test first, and round 2, a new session, was clean at `71f6a3bbf`. Hook work at `71f6a3bbf` with the timing tool: all five entries gave counts head <= base: yes and CPU inside the control band: yes.
E2E: N/A — no user journey; the tests run the real `run_gate` and `check` on a fixture repository.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending — written at task end.

Delivery target: Merge
Delivery: Pending — required remote proof.
