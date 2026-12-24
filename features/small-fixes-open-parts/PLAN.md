# Open parts of the memory kill, the dot folder and the route start script reports

Status: Complete

## Outcome + scope

A tests gate that is killed says that failed names can be missing, names the memory peak and keeps its pytest folders off a memory-backed `/tmp` (#1496), a full check names the own dot folder files that the types gate skips (#1804), and a URL capture that closes its session refuses route start scripts (#1435). Non-goals: no new option, no new dependency, no change of the worker cap, no change of a gate of an old project, no new block in a hook, and no change of the command, the environment or the output of a gate that nobody kills.
Journeys: N/A — agents and developers run these commands; no app screen or message flow changes.

## Sources + coverage

Sources: the brief of this batch, read in full; the shared builder rules, read in full; issue #1496 with its two comments, read in full; issue #1804, read in full; issue #1435, read in full.
Reviewer: a second reader (a separate agent run, 24 Dec 2026) read the change against its base and ran it. It proved that the first form of the name record, a pytest plugin, changed passing runs: a bare `--cov` measured the plugin file, and a set `PYTHONPATH` broke projects with an own environment file or an isolated script. It also found the new error for a missing or broken `pyproject.toml`, a `.` in the command that hid the line, the cost of the sweep in each session start, and sentences that claimed too much. The plugin is gone, and the rest is repaired with a test for each. A last reader read the joined branch. It found that the line denied names that `-v` or a late kill had printed, that a very long word in the command or a broken record of the installed files stopped the full check, and that the sweep took folders in `/var/tmp` that a person made. Each is repaired with a test.
Deliverables: None

- #1496 suggestion 1, "Choose it from the CPU count and the available memory together": In scope — a tests gate on a small machine gets the worker cap that its memory books
- #1496 suggestion 2, "say so in one line with the peak": In scope — the signal note names the largest memory sampled for the gate
- #1496 suggestion 2, "and the worker count": In scope — the signal note names the largest memory sampled for the gate
- #1496 suggestion 2, "print the test names that failed before the kill": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: pytest writes the names only at its end; with `-q` or with workers its progress holds marks and no names, and a plugin or an option changes runs that pass
- Brief 1a, "A kill that leaves no names says so": In scope — a killed pytest tests gate says that failed names can be missing
- Brief 1a, "no changed output of a passing run, no new dependency": In scope — a tests gate that nobody kills starts pytest with the command and the environment of the base
- #1496 suggestion 3, "Keep the pytest temp folder off a memory-backed `/tmp`": In scope — the pytest folder of a tests gate is on disk when `/tmp` is memory-backed
- Brief 1c, "A project's own `--basetemp` or TMPDIR wins": In scope — a project's own base folder or temporary folder setting stays
- Brief 1c, "the sweep of old folders still finds them": In scope — the sweep removes an old gate folder from the disk folder
- #1496 comment, "The memory value per worker comes from this repository's own suite": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1496 comment, "A command whose `-n auto` sits only in a settings file or in `PYTEST_ADDOPTS` gets no cap": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1496 comment, "An argument file that directly follows a bare value option": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1496 comment, "Not checked: a 12 GB machine": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1804 acceptance, "A failing test first: the gate command of the template finds a type fault in a dot folder": In scope — a new project's types gate finds a fault in its own dot folder
- #1804 acceptance, "The gate finds nothing in `.venv` or in the files that Hard Eng installs": In scope — a new project's types gate finds a fault in its own dot folder
- #1804 acceptance, "An update of an old project with such a fault does not stop on it without a way forward": In scope — an old project keeps its types gate as it is
- Brief 2, "Its full check prints one line, at most once for each run": In scope — a full check prints one line with the count, the folders and the two settings
- Brief 2, "only when it has own tracked Python files in dot folders that the types gate skips": In scope — no line appears when the gate skips no own tracked file
- Brief 2, "It blocks nothing and no hook prints it": In scope — the push hook prints no such line
- #1804, "The last three excludes also hide a project's own scripts in those folders": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1804, "Not checked: projects with Poetry, projects with their own `pyrefly.toml`, and the type tools of other languages": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1435 choice 1 for a URL capture, brief 3, "Give it the refusal that the states capture has": In scope — a capture that closes its session to restore IndexedDB refuses route start scripts
- Brief 3, "A URL capture that keeps its session goes on as today": In scope — a URL capture that keeps its session goes on
- #1435 narrow case, "forget the route script list when the close returns 0": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026
- #1435 choice 2, keep the scripts and record their hashes: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026

## Repository context

Owners: `.hooks/temp_budget.py` (the pytest folders, the command and the output of a tests gate); `.hooks/gitleaks_scan.py` (`run_gate_command`, which starts each gate); `.hooks/gate_memory.py` (the sampled peak); `.hooks/process_group.py` (`stopped_note`); `.hooks/stale_updates.py` (`sweep_temporary`); `.hooks/python_setup.py` (the dot folder files and settings); `.hooks/resolved_settings.py` (`validate_resolved`, which only the full check runs for all gates); `.hooks/browser_states.py` (`run_capture`, `refuse_route_scripts`).

Same cause: #1496: a kill leaves only what was written before it; the signal note is the one place that a signal is explained (`stopped_note`, used by the status line, the error line and the rerun behind UTC). #1804: #1802 repaired this repository, the template repair covers new packages; this is the old package part. #1435: each close runs `forget_session`; the refusal of the states capture (features/small-fixes-capture-tests) helped. The third close is the one that restores IndexedDB (`set_viewport`), also in a states capture of one page with no steps and in a retake with no steps; one condition covers all.
Single source: the installed exclude list is `dot_folder_settings` in `python_setup.py`, which setup and the new line both read; the gate and the line both find files with `dot_folder_files`. The signal words stay in `stopped_note`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's message of 23 Dec 2026: "get all the 220+ issues done" and "giving you full autonomy right now". The coordinator owns the review, the push and the delivery.

- Decision: no plugin and no option for the failed names. The rule is that a run that nobody kills has the command, the environment and the output of the base.
- Decision: the line about the names goes to the output of the gate, not to the status line.
- Decision: a URL capture with a saved state closes its session only when the state holds an IndexedDB copy. A real browser run showed both cases. Only the copy case is refused.
- Decision: the disk folder is `/var/tmp`. It is used only when the temporary folder is on `tmpfs` or `ramfs` and no `TMPDIR`, `TEMP` or `TMP` is set.

Line about the names, all else exactly as on the base:

| Role and command | Gate end | Result |
| --- | --- | --- |
| not a tests gate, or no `pytest` word | any | as on the base |
| pytest tests gate | not SIGKILL | as on the base |
| pytest tests gate | the check was stopped, or the time limit ended it | as on the base |
| pytest tests gate | SIGKILL, or exit 137 | one line says that names of failed tests can be missing from the output above |

Pytest folder of a tests gate, all else exactly as on the base:

| Command | `TMPDIR`, `TEMP` or `TMP` | Temporary folder | Result |
| --- | --- | --- | --- |
| no `pytest`, or not a tests gate | any | any | as on the base |
| names `--basetemp` | any | any | the named folder, as on the base |
| any other pytest tests gate | set | any | as on the base |
| any other pytest tests gate | none | on disk, or not known | as on the base |
| any other pytest tests gate | none | memory-backed, `/var/tmp` not on disk or not writable | as on the base |
| any other pytest tests gate | none | memory-backed, `/var/tmp` on disk | the gate folder is in `/var/tmp` |

Line about dot folders, all else exactly as on the base:

| Run | Package | Own tracked files that the gate would read with the two settings and skips now | Result |
| --- | --- | --- | --- |
| quick, static, push hook, or no types gate | any | any | no line |
| full check | not Python, or its types gate is not Pyrefly | any | no line |
| full check | has `disable-project-excludes-heuristics`, true or false | any | no line |
| full check | settings file, or the record of the installed files, missing, broken or of another form | any | no line, and the check that owns the file reports it as on the base |
| full check | has no such setting | none | no line |
| full check | has no such setting | one or more | one line |

The gate hands Pyrefly each file below `sources`, `test` and `tests` by name, dot folders included, so with `sources: ["."]` it skips no file. A folder that the command itself names does not do that: Pyrefly leaves out the dot folders below it.

Refusal of a capture, all else exactly as on the base:

| Session holds route start scripts | Pages or steps that close the session | State holds an IndexedDB copy | Result |
| --- | --- | --- | --- |
| no | any | any | as on the base |
| yes | yes | any | refused, the words of the base |
| yes | no | no | as on the base |
| yes | no | yes | refused |

## Acceptance + steps

- [x] Regression: a capture that closes its session to restore IndexedDB refuses route start scripts, before anything opens or closes (#1435 choice 1) → `tests/test_browser_init_scripts.py::test_a_capture_that_restores_indexed_db_refuses_route_start_scripts`; fixed file `.hooks/browser_states.py`
- [x] Logic: a URL capture that keeps its session goes on (brief 3) → `tests/test_browser_init_scripts.py::test_a_route_start_script_runs_at_each_width_of_a_url_capture_with_a_saved_state`
- [x] Regression: a full check prints one line with the count, the folders and the two settings (brief 2) → `tests/test_types_gate_dot_line.py::test_a_full_check_names_the_dot_folder_files_that_the_types_gate_skips`; fixed file `.hooks/python_setup.py`
- [x] Logic: no line appears when the gate skips no own tracked file (brief 2) → `tests/test_types_gate_dot_line.py::test_no_line_when_the_types_gate_skips_no_own_tracked_file`
- [x] Logic: the push hook prints no such line (brief 2) → `tests/test_types_gate_dot_line.py::test_no_line_when_the_types_gate_skips_no_own_tracked_file`
- [x] Logic: a new project's types gate finds a fault in its own dot folder (#1804 acceptance) → `tests/test_types_gate.py::test_the_types_gate_of_a_new_project_reads_its_dot_folders`
- [x] Logic: an old project keeps its types gate as it is (#1804 acceptance) → `tests/test_types_gate.py::test_an_old_project_keeps_its_types_gate`
- [x] Regression: a killed pytest tests gate says that failed names can be missing (#1496 suggestion 2) → `tests/test_killed_tests_gate.py::test_a_killed_tests_gate_says_that_no_failed_name_was_recorded`; fixed file `.hooks/temp_budget.py`
- [x] Logic: a killed pytest tests gate says that failed names can be missing (brief 1a) → `tests/test_killed_tests_gate.py::test_only_a_killed_pytest_tests_gate_adds_a_line`
- [x] Logic: a tests gate that nobody kills starts pytest with the command and the environment of the base (brief 1a) → `tests/test_killed_tests_gate.py::test_a_tests_gate_starts_pytest_with_the_command_and_environment_of_the_base`
- [x] Logic: a folder in the command does not hide the line, and a settings file that cannot be read gives no line (second reader) → `tests/test_types_gate_dot_line.py::test_a_folder_in_the_command_does_not_make_the_gate_read_its_dot_files` and `tests/test_types_gate_dot_line.py::test_a_settings_file_that_cannot_be_read_gives_no_line`
- [x] Logic: a long word in the command is no file, and a broken record of the installed files gives no line (last reader) → `tests/test_types_gate_dot_line.py::test_a_long_word_in_the_command_is_no_file` and `tests/test_types_gate_dot_line.py::test_a_broken_record_of_the_installed_files_gives_no_line`
- [x] Logic: a check of one gate prints no line (last reader) → `tests/test_types_gate_dot_line.py::test_a_check_of_one_gate_prints_no_line`
- [x] Regression: the signal note names the largest memory sampled for the gate (#1496 suggestion 2) → `tests/test_killed_tests_gate.py::test_the_signal_note_names_the_sampled_memory_peak`; fixed file `.hooks/process_group.py`
- [x] Logic: a tests gate on a small machine gets the worker cap that its memory books (#1496 suggestion 1) → `tests/test_temp_budget.py::test_a_tests_gate_on_a_small_machine_starts_pytest_with_the_cap_its_memory_books`
- [x] Regression: the pytest folder of a tests gate is on disk when `/tmp` is memory-backed (#1496 suggestion 3) → `tests/test_killed_tests_gate.py::test_the_pytest_folder_of_a_tests_gate_leaves_a_memory_backed_temporary_folder`; fixed file `.hooks/temp_budget.py`
- [x] Logic: a project's own base folder or temporary folder setting stays (brief 1c) → `tests/test_killed_tests_gate.py::test_a_project_setting_or_a_disk_temporary_folder_keeps_the_pytest_folder`
- [x] Logic: the sweep removes an old gate folder from the disk folder (brief 1c) → `tests/test_killed_tests_gate.py::test_the_sweep_removes_an_old_gate_folder_from_the_disk_folder`
- [x] Logic: the sweep keeps each other folder in the disk folder (last reader) → `tests/test_killed_tests_gate.py::test_the_sweep_takes_only_folders_of_the_tests_gate_from_the_disk_folder`

## Baseline + execution

Result: Passed
Evidence: On the starting commit: `tests/test_temp_budget.py`, `tests/test_types_gate.py` and `tests/test_check_controls.py`: 76 passed, 1 failed; `tests/test_browser_init_scripts.py`: 19 passed. The failure is `test_cleanup_removes_a_read_only_test_folder_and_reports_only_what_went`, which needs a user who is not root; this machine runs as root.
Execution: One builder. Order: this plan, then for each fault a failing test and its fix: #1435, #1804, the names, the peak, the folder. The code review runs through `challenge` on the joined head.

## Risks + recovery

- Existing tests: `run_gate_command` is called by `tests/test_temp_budget.py`, `tests/test_bootstrap_bun.py`, `tests/test_current_files_gitleaks.py`, `tests/test_gitleaks_env.py`, `tests/test_freshness.py`, `tests/test_runner.py` and `tests/test_tool_environment.py`; `stopped_note` by `tests/test_check_controls.py`; `sweep_temporary` by `tests/test_temporary_sweep.py` and `tests/test_storage_hygiene.py`; `dot_folder_settings` through `configure_python` by the setup tests; `validate_resolved` by `tests/test_resolved_settings.py`; `run_capture` by the capture tests. No expected value of the base changes.
- Shared reach: `run_gate_command` starts every gate, and the new steps run only for a pytest tests gate. `stopped_note` serves every gate that a signal ends. `sweep_temporary` also serves the daily tidy.
- Cost: a pytest tests gate reads the mount table once. The sweep of old folders lists one more folder, `/var/tmp`, and loads no new module. A full check of a Python package with no dot folder setting lists the tracked files once, and runs one `git ls-files` only when it found such files.
- Boundary: the sweep also reads `/var/tmp`, which all accounts share and which a restart does not empty. It removes there only old folders of a tests gate of this account: `hard-eng-gate-` and eight characters that are not only letters and not only digits. A folder of a killed gate with another last part stays.
- Limit of #1435, as on the base: a start script that adds to the page can stop the restore of IndexedDB. The browser then says so and goes on without the database. The refusal names the way for the scripts and does not repeat this.
- Limit: the names of the tests that failed before a kill are missing, unless the project itself runs pytest with `-v` or the kill came after the summary of pytest; then they are in the output above the line.
- Limit: a `--basetemp` that is only in a settings file is overridden, as on the base.
- Limit: the peak is sampled once a second, and only where this system has `/proc`. With no sample the note has no peak sentence.
- Limit: tests that call `tempfile` themselves still use the temporary folder of the system.
- Limit: a `project-excludes` entry that Hard Eng cannot read with certainty gives no line.

## ux_reference

N/A — nonvisual work: command line output only.

## Verification

Result: Passed
Evidence: Each failing test was red before its fix and passes now. On `develop` at `3519891d8`: the 160 test files that name a changed module gave 7,646 passed and 10 failed, and the same 10 fail on plain `develop` on this machine. Red replay: 11 candidates, `order: None`, `bad: 0`. Hook cost for session, Stop and guard: "counts head <= base: yes; CPU difference inside the control band: yes". For pre-push there is no verdict, because the security gate of its sample project fails on this machine on the base too. Static at Complete passes. The `rest` shard passes but for source-freshness, whose registry this machine cannot reach. The types gate also passes for macOS. Real tools: Pyrefly, run on a made-up project, reads no file below a dot folder when the command names `.` or `.github`, and reads each file that `sources` hold; the line and the gate agree on both. `memory_backed` and `stat -f` agree for 10 of 11 paths before `devtmpfs` was added, the one difference being `/dev`. A real pytest run, serial and with a worker, printed the line after a SIGKILL. Not checked: macOS, a machine with a real `tmpfs`, a real kernel kill for lack of memory.
E2E: N/A — no user journey; the tests run the real commands.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Escaped bugs on the base branch: a kill with no peak and no word about the names → `tests/test_killed_tests_gate.py::test_the_signal_note_names_the_sampled_memory_peak` and `tests/test_killed_tests_gate.py::test_a_killed_tests_gate_says_that_no_failed_name_was_recorded`; skipped dot folder files → `tests/test_types_gate_dot_line.py::test_a_full_check_names_the_dot_folder_files_that_the_types_gate_skips`; lost route start scripts → `tests/test_browser_init_scripts.py::test_a_capture_that_restores_indexed_db_refuses_route_start_scripts`. A plugin in the tests gate changed passing runs, found before delivery; prevention `tests/test_killed_tests_gate.py::test_a_tests_gate_starts_pytest_with_the_command_and_environment_of_the_base`.

Delivery target: Merge
Delivery: Pending — required remote proof.
