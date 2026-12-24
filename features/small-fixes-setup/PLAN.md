# Small fixes: language setup readers (#1721, #1491, #1616, #1804)

Status: Complete

## Outcome + scope

Four readers of a project's setup give the true answer: the hook chain, the message of the Dart reader, the Bun of a tests gate, and the file list of the Python types gate. Non-goals: a new option, a new blocking rule, changed rule or skill text, other package managers.
Journeys: N/A — no person uses a screen or a message here; agents run commands.

## Sources + coverage

Sources: issue #1721 (`issue-1721.md`), read in full; issue #1491 (`issue-1491.md`), read in full; issue #1616 with its two comments (`issue-1616.md`), read in full; issue #1804 (`issue-1804.md`), read in full; the triage of the four issues (`triage-83.md`), read in full; the batch brief (`brief.md`), read in full; the shared builder rules (`shared.md`), read in full
Reviewer: A second reader read only the sources and this plan, after the first build and before the repairs. The coordinator's ruling repeats these of its points. No row for: the analyzer program that a local gate starts, the "Not checked" items of the #1616 comments and of #1804, the near miss of a word `bun`, the choice of folders in place of single files, and "let the gate require them". Another status for faults 1 to 3 of #1491 (already done) and for the login shell (half open). Missing words in two rows: the Husky row is narrower than the issue, and the `npx` row says what starts and why. Each point now has a row or new words in its row.
Deliverables: None

- #1721 family 1, "The raw `is_relative_to(root)` test fails": In scope — a tracked project hook is chained in each spelling of the root and of `core.hooksPath`
- #1721 family 1, `committed_hook_names`: In scope — the names that an install commits are the real places of the hooks inside the work tree
- #1721 family 2, "`core.hooksPath` reaches the Husky folder `_` through a linked folder with another leaf name, or with a `/.` part", narrower than the issue, because a link in another folder (`hk` to `.husky/_`) stays as on the base: In scope — the Husky hook is found in each spelling in which the real Husky runs `.husky/<hook>`
- #1721 suggestion, "one near-miss row for a hook folder that is truly outside the repository": In scope — a hook folder outside the repository, or a link in it that points outside, gives no chained hook and no name to commit
- #1491 fault 4, "name the missing reader in the message": In scope — with no network, the tests gate names Hard Eng's own Dart reader, says that it needs one run with network and says that no regression proof ran for it
- Brief #1491, "Print "no proof ran" only where that is true": In scope — the reader of changed Flutter screens names the network step and says nothing about a proof
- Brief #1491, prevention for fault 1, "only if it can be exact with `ast` and passes today without exceptions; else leave it and say why": Later — coordinator — Authority: "Optional improvements + extra infra only on explicit request" (AGENTS.md); the reason is a Decision below
- #1491 faults 1, 2 and 3: In scope — faults 1, 2 and 3 of #1491 are already fixed on the base
- #1616 open point, "A tests gate that starts Bun only through a shell or `npx`"; an `npx bun` gate starts the store's Bun directly, because npx runs its own copy of the package and does not read PATH: In scope — each row of the table of command forms gives its result
- Brief #1616, "a word `bun` that is only an argument or a path part is a near miss": In scope — a command that only names Bun keeps the result of the base
- #1616 comment, "The builder of this fix checks which analyzer program a local gate starts": In scope — the analyzer program that a local gate starts is named in Decisions
- #1616 comments, "Not proved: the Bun version of the local run on the day" and "Not checked: a CI run on a project that uses Bun; macOS before CI; a real install after a store folder is removed": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "not available on this machine"
- Brief #1616, "the full check installs the pin and the CI cache key names it": In scope — the tool batch and the native tool list name the pinned Bun for each form that starts Bun
- Brief #1616, "A login shell can reset PATH", "state the limit": In scope — Risks states the login shell limit
- Brief #1616, "test the real shell" for a login shell: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "The login shell: half open"
- Brief #1616, the update finding, "one line says so and says which gates use it": In scope — an update that moves the pinned Bun adds one line to its text with the tests gates that start it, and no line in each other case
- #1616 old coverage file (#1454) and the arrow function hit, both outside the brief: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1804 acceptance, "the gate command of the template finds a type fault in a dot folder of a made-up project": In scope — the types gate finds a planted type fault in `.github/scripts/` of a new project
- #1804 acceptance, "The gate finds nothing in `.venv` or in the files that Hard Eng installs": In scope — the types gate gives no file of a virtual environment and no installed file to Pyrefly
- #1804 suggestion, the two settings: In scope — setup writes the two Pyrefly settings for a new Python package and leaves existing settings as they are
- Brief #1804, "excludes of the exact files that Hard Eng installs", "if the list stays short enough to be readable; else the folders that hold only installed files"; folders, for the reason in a Decision below: In scope — setup writes the two Pyrefly settings for a new Python package and leaves existing settings as they are
- #1804 suggestion, "let the gate require them", rejected: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "the refusal would block an update of an old project"
- #1804 acceptance, "An update of an old project with such a fault does not stop on it without a way forward": In scope — a project without the new setting keeps the file list and the result of the base
- Brief #1804, "the settings reach it by setup or adopt with new findings going to the debt record the normal way": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief allows this only "If the old-project part cannot be made safe within about 6 commits"; that it cannot is the builder's judgement, see Decisions
- #1804, "Not checked: projects with Poetry, projects with their own `pyrefly.toml`, and the type tools of other languages": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "not available on this machine"
- Coordinator ruling, 23 Dec 2026, 1, "a file that the project's own `project-excludes` names stays out of the added dot folder files": In scope — the types gate gives Pyrefly no dot folder file that the project's own excludes name
- Coordinator ruling, 23 Dec 2026, 1, "a pattern that you cannot match with certainty means: do not add the file": In scope — an exclude that is not read with certainty adds no dot folder file
- Coordinator ruling, 23 Dec 2026, 2, "so that the background update shows it too. Print it one time only": In scope — an update that moves the pinned Bun adds one line to its text with the tests gates that start it, and no line in each other case
- Coordinator ruling, 23 Dec 2026, 3, the setup words of Bun "are no start of tests": In scope — a command that only names Bun keeps the result of the base
- Coordinator ruling, 23 Dec 2026, 3, "The stop sentence for a shell command says that the gate starts Bun": In scope — the stop of a shell gate says that the gate starts Bun, and the stop of an `npx` gate has the words of a `bun` gate
- Coordinator ruling, 23 Dec 2026, 4, "read the forms `bash -euo pipefail -c`, `bash -e -c` and `bash --login -c` too": In scope — each row of the table of command forms gives its result

## Repository context

Owners: `.hooks/hook_chain.py`, `.hooks/hook_launchers.py` (hook place and Husky hook); `.hooks/dart_coverage.py` (Dart reader of the tests gate), `.hooks/text_readers.py` (Dart reader of the screens); `.hooks/bun_reach.py` (Bun of a tests gate); `.hooks/update.py` (`install_revision`); `.hooks/python_setup.py` and `.hooks/gate_runner.py` (types gate)
Same cause: #1721 — `tracked_hooks_path`, `use_own_hooks`, `worktree_place` and `project_pre_push` already compare real paths; the two functions of `.hooks/hook_chain.py` do not. #1491 — the triage names `.hooks/text_readers.py`, but the reader of the tests gate is `erased_dart` in `.hooks/dart_coverage.py`; both download in the same way. #1616 — #1631 fixed the first word only. #1804 — #1802 fixed this repository only.
Single source: the package download of a Dart reader has two copies, in `.hooks/dart_coverage.py` and `.hooks/text_readers.py`; this change merges them. The rule for "starts Bun" has one owner, `starts_bun_tests`. Paths searched: `.hooks`, `setup.py`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's messages of 23 Dec 2026, as the coordinator passed them on: "get all the 220+ issues done" and "giving you full autonomy right now"; the coordinator owns review, push and delivery.
Decision: a hook is inside the repository when its folder, with links followed, is below the real root and not in `.git`. The hook's own link is not followed.
Decision: Husky runs the file two folder names above the path that Git uses (`dirname` of `dirname`), read as text. The installed Husky ran `.husky/<hook>` for `.husky/_`, `.husky/_/.`, `.husky//_`, a link inside `.husky`, and a linked parent folder. For a link in another folder (`hk` to `.husky/_`) it ran no project hook. There no project hook is chained: a launcher in `.husky/` would never run, so the checks before a push would be lost.
Decision: PATH cannot fix `npx bun`. With Bun 1.4.5 on PATH, the real `npx --yes bun --version` printed 1.5.0: npx runs its own copy of the npm package. So this form starts the store's Bun directly, as `bunx` does since #1631. This departs from the brief, which asks for an unchanged command; that holds for the shell forms.
Decision: the types gate gives Pyrefly a file list, and the real Pyrefly 1.5.3 reads each listed file, also when a setting excludes it. So the two settings alone change nothing in the gate. The gate adds the project's own Python files in dot folders to its list when the package has `disable-project-excludes-heuristics = true`.
Decision: a file in a dot folder stays out of the list when the project's own `project-excludes` name it. Real runs of Pyrefly 1.5.3 gave the rule: `*` and `?` also match `/`, `**/` also matches no folder, a pattern that names a folder covers all below it, and case counts. The reader and the real tool ran on the same 109 pattern lists: 92 agree, none differ, and 17 are not read. A list with a pattern that is not read adds no file.
Decision: setup excludes folders, not single files. The install record names each hook file, and `.hooks` alone holds more than 300 Python files, so a list of files is not readable.
Decision: a local gate with `fallow`, `bunx fallow` or `bun x fallow` starts the `fallow` that is first on PATH, and the check puts the tool store's pinned version there, not the version of the project's lockfile (read in `managed_scanner_command` and `export_tool_paths`, not run).
Decision: the old-project part of #1804 is not built. An update may add recorded findings only for gates whose entry, pin or named file changed, so a setting that an update adds would stop the update on its new findings. A safe way needs a change of the debt rules.
Decision: fault 1 of #1491 gets no source test. The real pytest prints the mapping for `x is not None and x[1]["K"] == v` and for `"K" in x[1]`, but only the one value for `x[1]["K"] == v`, a form that asserts use today. Whether a name holds the environment depends on values that pass through helpers, which `ast` cannot see.

### Table of command forms (#1616)

Role `tests` or `tests-behind-utc`. "Store first" means that the store's Bun folder is first on PATH.

| Command | Result |
| --- | --- |
| `bun …`, `<path>/bun …`, `bunx …` | as on the base: starts the store's Bun |
| `sh` or `bash`, flags and the values of `-o` flags, a flag word with `c` (`-c`, `-lc`, `-e -c`, `-euo pipefail -c`, `--login -c`), then a script in which a command is `bunx`, or `bun` with a word that is no setup word | store first, command unchanged |
| a shell script in which `bun` has only setup words: `install`, `i`, `add`, `remove`, `update`, `pm`, `--version`, `-v`, `--revision` | exactly as on the base |
| `sh` or `bash` with a script file, then `-c` and words | exactly as on the base |
| `npx bun …`, `npx --yes bun …`, `npx -y bun …` | starts the store's Bun with the words after `bun` |
| a script with `bun` only as an argument, in a path, in a comment, in a quoted argument, or alone, as in a pattern of `case` | exactly as on the base |
| `npx <other tool> … bun`, `npx bun@<version>`, `npx bunx`, `npx` with another option | exactly as on the base |
| each other command and each other role | exactly as on the base |

A command in a script is the first word after `&&`, `||`, `;`, `|`, `(` or a new line, after shell keywords, assignments and `exec`, `command`, `env` or `time`.

## Acceptance + steps

- [x] Regression: a tracked project hook is chained in each spelling of the root and of `core.hooksPath` → `tests/test_hook_chain.py::test_a_project_hook_is_chained_in_each_spelling_of_its_folder`; fixed file `.hooks/hook_chain.py`
- [x] Logic: the names that an install commits are the real places of the hooks inside the work tree → `tests/test_hook_chain.py::test_the_committed_hook_names_are_real_places_in_the_work_tree`
- [x] Regression: the Husky hook is found in each spelling in which the real Husky runs `.husky/<hook>` → `tests/test_hook_chain.py::test_the_husky_hook_is_the_file_that_husky_runs`; fixed file `.hooks/hook_launchers.py`
- [x] Logic: a hook folder outside the repository, or a link in it that points outside, gives no chained hook and no name to commit → `tests/test_hook_chain.py::test_a_hook_folder_outside_the_repository_is_not_chained`
- [x] Regression: with no network, the tests gate names Hard Eng's own Dart reader, says that it needs one run with network and says that no regression proof ran for it → `tests/test_dart_coverage.py::test_the_dart_reader_without_network_names_its_step`; fixed file `.hooks/dart_coverage.py`
- [x] Logic: the reader of changed Flutter screens names the network step and says nothing about a proof → `tests/test_text_readers.py::test_the_dart_screen_reader_without_network_names_its_step`
- [x] Regression: each row of the table of command forms gives its result → `tests/test_bootstrap_bun.py::test_a_shell_tests_gate_gets_the_store_bun_first_on_path` and `tests/test_bootstrap_bun.py::test_an_npx_bun_tests_gate_starts_the_store_bun`; fixed file `.hooks/bun_reach.py`
- [x] Logic: a command that only names Bun keeps the result of the base → `tests/test_bootstrap_bun.py::test_a_command_that_only_names_bun_is_not_a_bun_tests_gate`
- [x] Logic: the tool batch and the native tool list name the pinned Bun for each form that starts Bun → `tests/test_bootstrap_bun.py::test_each_form_that_starts_bun_puts_the_pin_in_the_tool_lists`
- [x] Logic: the stop of a shell gate says that the gate starts Bun, and the stop of an `npx` gate has the words of a `bun` gate → `tests/test_bootstrap_bun.py::test_a_shell_or_npx_tests_gate_stops_when_the_store_has_no_pinned_bun`
- [x] Logic: an update that moves the pinned Bun adds one line to its text with the tests gates that start it, and no line in each other case → `tests/test_bootstrap_bun.py::test_an_update_that_moves_the_pinned_bun_says_which_gates_use_it`
- [x] Regression: the types gate finds a planted type fault in `.github/scripts/` of a new project → `tests/test_types_gate.py::test_the_types_gate_of_a_new_project_reads_its_dot_folders`; fixed files `.hooks/python_setup.py` and `.hooks/gate_runner.py`
- [x] Logic: the types gate gives no file of a virtual environment and no installed file to Pyrefly → `tests/test_types_gate.py::test_the_types_gate_of_a_new_project_reads_its_dot_folders`
- [x] Logic: setup writes the two Pyrefly settings for a new Python package and leaves existing settings as they are → `tests/test_types_gate.py::test_setup_writes_the_dot_folder_settings_only_for_a_new_package`
- [x] Logic: a project without the new setting keeps the file list and the result of the base → `tests/test_types_gate.py::test_an_old_project_keeps_its_types_gate`
- [x] Logic: the types gate gives Pyrefly no dot folder file that the project's own excludes name → `tests/test_types_gate.py::test_the_types_gate_leaves_out_what_a_project_excludes_itself`
- [x] Logic: an exclude that is not read with certainty adds no dot folder file → `tests/test_types_gate.py::test_an_exclude_that_is_not_read_with_certainty_adds_no_dot_folder_file`
- [x] Risks states the login shell limit → N/A — a stated limit
- [x] the analyzer program that a local gate starts is named in Decisions → N/A — answered by reading the code
- [x] faults 1, 2 and 3 of #1491 are already fixed on the base → N/A — done before this branch: fault 1 in `e049ee2d5`, `2ca60b005`, `8d134d86f` and `3ef7f3106`, fault 2 in `6a5b1c309`, fault 3 in `61b0eabe4`

## Baseline + execution

Result: Passed
Evidence: at `01826fbf1`, before any change, the seven focused test files passed: 58 tests in `tests/test_hook_chain.py`, `tests/test_bootstrap_bun.py` and `tests/test_text_readers.py`, 58 in `tests/test_dart_coverage.py` and `tests/test_python_setup.py`, 6 in `tests/test_types_gate.py` and `tests/test_poetry_gates.py`.
Execution: One builder for the first build, in the order #1721, #1491, #1616, #1804, and one for the repairs after the second reader. For each fault the red test, then the fix.

## Risks + recovery

- Existing tests that call the changed functions: the seven files of the baseline.
- Shared reach: `project_hook` also serves the command hook that judges `git config core.hooksPath`; `starts_bun_tests` also serves the tool batch and the CI tool list.
- Cost: the aim is no added import, file open, process start or regex compile outside the fixed cases. A shell gate with the word `bun` loads `.hooks/update_gates.py`, and the shell reader when its script holds that word. A package with the new setting runs one more `git ls-files` in its types gate.
- Boundary: reads and writes stay inside the project and the tool store.
- Limit: a login shell (`bash -lc`) runs `/etc/profile`, which on some systems sets PATH anew. Then the store's Bun is not first, and the gate runs the Bun of that PATH. Use `bash -c`. No login shell was run: the session of the builder refused that probe, so this limit is not tested. A script that sets PATH has the same limit.
- Limit: a script that starts Bun by a path or through `npx bun`, and `npx <wrapper> … bun`, keep the Bun of the base.
- Limit: a script that starts Bun behind another program or a redirection (`timeout 60 bun …`, `nohup bun …`, `env -u X bun …`), in `$(…)`, `eval` or a second `sh -c`, and a gate that starts with `env sh`, `dash` or `zsh`, keep the Bun of the base. #1616 stays open for these.
- Limit: a list such as `arr=(bun test)` counts as a start of Bun.
- Limit: a run of Pyrefly by hand in a new project reads a virtual environment with another name than `.venv` when `.gitignore` does not name it. The gate does not.
- Limit: only the setup words in the table count as setup. `bun ci`, `bun a`, `bun rm` and `bun` with an option before the setup word count as a start of Bun.
- Limit: a shell with `--rcfile <file>`, or with another word between `-c` and the script, keeps the result of the base.
- Limit: the types gate does not read `project-includes`, so a dot folder file outside them is added.
- Limit: a project's own Python file inside an installed skill folder stays unread, as on the base.
- The new setting also leaves out each installed skill at its `.claude/skills` link → `tests/test_types_gate.py::test_setup_writes_the_dot_folder_settings_only_for_a_new_package`.
- Limit: a project from before this change gets no new setting. Its owner adds the two settings by hand and fixes the findings in that pull request. A project that already has `disable-project-excludes-heuristics = true` gets its dot folders checked after the update, and new findings can stop that update.
- Limit: only the package that holds the dot folder reads it. With no Python package at the root, the root's `.github/scripts` stays unread.
- Recovery: revert the fix commit of the fault. No stored format changes.

## ux_reference

N/A — nonvisual work: hooks, messages of commands and settings files.

## Verification

Result: Passed
Evidence: The red replay ran each of the 6 regression tests on the code before its fix: `bad: 0`, `order: None`, and each test failed there. The tests of the repairs failed before their fixes: 11 in `tests/test_types_gate.py`, then 1 and 13 in `tests/test_bootstrap_bun.py`. After the repairs, 29 test files that call the changed functions gave 1,424 passes and 1 fail; `tests/test_gate_speed.py`, `tests/test_gitlab_ci.py` and two hook text tests gave 97 passes and 1 fail. Format, lint, complexity, annotations, types, dead code, declarations, duplicates and `hot-paths` pass. `check --quick` passes at stage Ready. At the first build, on two projects that the real setup installed, the real Pyrefly 1.5.3 gave: new project, one finding, the planted fault, in the gate and by hand; old project, no finding. A real `sh` and `bash` ran 21 command forms with a stand-in Bun; the reader sees no start of Bun in a form that starts none, and leaves 3 rare forms as on the base (`--rcfile <file>`, `-c -e`, `-c --`).
Not passed here, and not on the base on this machine: `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` and `tests/test_doc_checks.py::test_a_git_error_in_the_ignore_lookup_fails_check_with_a_plain_message`.
Not run: a real login shell, the real pinned Bun in a shell gate and a real update that moves the pin.
Real projects: none of 34 installed projects sets `disable-project-excludes-heuristics` in a tracked TOML file, so none gets new findings from #1804.
Joined run: this part was first checked together with three other parts, then cut out onto the newest `develop` alone. The checks of this branch are in its pull request.
E2E: N/A — no user journey.
Real service: N/A — the changed code calls no outside service.
AI calls: N/A — none.
Retro: Escaped bugs on the base branch: a project hook was lost → `tests/test_hook_chain.py::test_a_project_hook_is_chained_in_each_spelling_of_its_folder`; a shell gate ran another Bun → `tests/test_bootstrap_bun.py::test_a_shell_tests_gate_gets_the_store_bun_first_on_path`; the types gate skipped dot folders → `tests/test_types_gate.py::test_the_types_gate_of_a_new_project_reads_its_dot_folders`; the Dart message named no step → `tests/test_dart_coverage.py::test_the_dart_reader_without_network_names_its_step`. The second reader found that a project's own excludes were ignored → `tests/test_types_gate.py::test_the_types_gate_leaves_out_what_a_project_excludes_itself`. A new class made each session start do more work → a step: run `hook_work.py` on the joined head before the first review.

Delivery target: Merge
Delivery: Pending — required remote proof.
