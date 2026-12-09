# One command that counts a hook change's work

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #1053
Follow-up: None — one command replaces the timing scripts that builders wrote for each change.

## Outcome + scope

A builder who changes a hook runs `python3 .hooks/hard-eng.py hook-work --base <ref> --entry stop --entry session` and reads one verdict line per entry (#1053). The command installs each side's `.hooks` tree into its own clone of the case, as a real install has it. It runs the exact command line that the hook settings run (`hard-eng.py session claude`, `hard-eng.py stop claude`, the pre-push line, the guard line) from that clone, for base, head and a control (a second base copy), in turns, in fresh processes. Every Python process, child processes included, counts calls, imports (each module once per process), file opens, process starts and regex compiles from before the interpreter loads the dispatcher. Imports, file opens, process starts and regex compiles on head must be equal or lower than on base, with no tolerance. Calls and CPU time are judged inside the control band. Non-goals: judging a change that makes the base answer right (a Proposal row stays the builder's job); measuring uncommitted edits.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1053, read in full; the task owner's brief for #1053 (message 1), its second message (message 2) and its third and fourth messages (messages 3 and 4), each read in full; the four #1031 counting scripts, read in full; the common builder rules, RESUME-RULES.md and RESTART-BRIEF.md, each read in full; the second reader's findings at `9cdfdb1c5`, read in full.
Reviewer: Pending
Deliverables: None

- #1053 problem, agents write timing scripts again and again and wall time gives no answer under load: In scope — The output is counts, then CPU, then one verdict line per entry
- #1053 not checked, whether a helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already covers this: In scope — Logic: no helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already compares two trees
- #1053 suggestion 1, a command runs a named hook entry on base and head trees in alternating fresh processes with compiled modules: In scope — The hooks run from the tree installed in their own clone
- #1053 suggestion 2, counts first, then the wall-time spread: In scope — The output is counts, then CPU, then one verdict line per entry
- #1053 suggestion 3, the hook-speed rule still judges time and counts explain it: In scope — The CPU difference is inside the band of two copies of the base
- #1053 suggestion 2, wall-time spread replaced by CPU time: Proposal — CPU time replaces wall time, because message 1 asks for CPU time as best of N and the common rules say CPU time is still the judge; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1053 revision, develop 38e253f67: Proposal — built on `origin/develop` 386705e35, the base message 1 names; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 1, item 1, a subcommand that runs a named hook entry (stop `check --quick`, pre-push, session start, a tool guard): In scope — Every entry runs on all sides with the same outcome
- Message 1, item 1, builds both trees once from git with `git archive` and compiles the modules, never `cp -R`: In scope — The hooks run from the tree installed in their own clone
- Message 1, item 1, fresh processes in turns, counts inside the scopes the real entry opens: In scope — Each entry runs the command line of the hook settings
- Message 1, item 2, counted work first, then CPU time as best of N for base, head and a control in turns: In scope — The output is counts, then CPU, then one verdict line per entry
- Message 1, item 2, one plain verdict line per entry: In scope — The output is counts, then CPU, then one verdict line per entry
- Message 1, item 3, the case is a fixture repo path or the current repo, no project names, no fixed case lists: In scope — The case repository is left as it was
- Message 1, item 4, reuse the #1031 counting method, with counts inside the scopes `check` opens: In scope — Work in a child Python process is counted
- Message 1, item 5, the command adds nothing to hook start and is imported lazily: In scope — Session and stop load no hook_work module
- Message 1, item 5, prove the dispatcher's own counts are unchanged: In scope — Logic: the dispatcher branch adds no work to a hook start
- Message 1, item 6, point the hook-speed text at the command in one line with no net growth of always-loaded text: In scope — Logic: the hook-speed line stays at the head with no net growth of the always-loaded text
- Message 1, item 6, the line goes in `.agents/skills/he/references/efficiency.md`: Proposal — no hook-speed text exists, so the nearest text builders read is the Optimisation steps there, and the same file loses the same bytes; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 1, order, plan first, red tests first, focused tests per step: In scope — Logic: each test commit came before the code commit that makes it pass
- Message 1, order, static gates (ruff, the scratch all_static.py, Semgrep) once at the end: In scope — Logic: ruff, Semgrep and the scratch all_static.py ran on the final tree
- Message 1, order, one `challenge --local` round, then one closing round on its fixes: In scope — Logic: one `challenge --local` round and a closing round ran, and one more round ran on the change since `9cdfdb1c5`
- Message 1, order, then the Complete check with `--base origin/develop`: In scope — Logic: the Complete check runs with `--base origin/develop`
- Message 1, prove the command on the package-deletion fixture shape and on a normal one-line edit, base `origin/develop`: In scope — Logic: the command runs the four real command lines on the package-deletion shape, a one-line edit and a passing case
- Message 1, no push, no PR, hand back at about 60 commits: In scope — Logic: the branch stays local and under the commit cap
- Message 1, report head, commit count, each test and check with its result, the command's output on the proof cases, and what was not checked: In scope — Logic: the final head and its hooks tree are named
- Message 2, item 1, run the scratch all_static.py on the head and save the log with its commit: In scope — Logic: ruff, Semgrep and the scratch all_static.py ran on the final tree
- Message 2, item 2, run the Writing Great Skills Reader on the one `efficiency.md` line and record its result in the plan: In scope — Logic: the Reader reads the changed line of `efficiency.md`
- Message 2, item 2, record that the agent case does not apply, with the reason that no agent case reads `efficiency.md`: In scope — Logic: no agent case reads `efficiency.md`
- Message 2, item 3, use the coverage row forms of the common rules: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 2, item 3, remove the `Same cause` line about the Draft notice, since the Draft state is expected until the second reader: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 2, item 4, wait for the second reader's findings, then the full suite on the task owner's word: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 3, item 1, install each side's `.hooks` tree into its own case clone, as a real install has it: In scope — The hooks run from the tree installed in their own clone
- Message 3, item 1, run the exact command lines the hook settings run, from that clone, with no direct `handle_event` call and no ROOT patch: In scope — Each entry runs the command line of the hook settings
- Message 3, item 1, count from before the interpreter loads the dispatcher, so the child's own imports never hide one on the hook path: In scope — An import that the counter itself makes still counts
- Message 3, item 2, a passing case where stop and pre-push exit 0 on every side, a clone of this repo with a one-line doc edit: In scope — Logic: a case where stop and pre-push exit 0 on every side is measured
- Message 3, item 2, state that the stop and pre-push paths of the two current cases end early: In scope — Logic: the limits of the guard entry and of the older cases are stated
- Message 3, item 3, imports, file opens, process starts and regex compiles are equal or lower on head, with no tolerance: In scope — One more import, file open, process start or regex compile in head says no, one test for each counter
- Message 3, item 3, calls may use the control band, because they vary between runs: Proposal — the verdict allows a difference in calls up to the largest of the base spread, the control spread and the base-control gap, since thread timing moves them by a few hundred between runs of one tree; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 3, item 3, find why imports vary by up to 10 between runs and fix the harness if it causes it: In scope — A module imported twice counts once, so racing threads give the same import count in every run
- Message 3, item 4, one test per counter showing that one extra import, file open, process start or regex compile on head gives no: In scope — One more import, file open, process start or regex compile in head says no, one test for each counter
- Message 3, item 5, keep the CPU band and record its exact definition: Proposal — for each run, head minus base is no more than the largest of three values: the spread of the base runs, the spread of the control runs, and that run's gap between control and base; it refines the common rules' "Head passes when each run's difference is inside the control band", which gives no formula; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 3, item 5, make the plan's words match the code: In scope — The CPU difference is inside the band of two copies of the base
- Message 3, item 6, red first: the missing test for the "output ends" line: In scope — A head with another outcome gets no verdict and the line where its output ends
- Message 3, item 7, confirm "measure any speedup per Optimisation above" and "because tiny fixtures hide O(N²) scaling" are back at the head: In scope — Logic: the hook-speed line stays at the head with no net growth of the always-loaded text
- Message 3, item 7, rerun test_skill_links.py, `biome ci .agents/skills`, ruff and Semgrep on the final tree and save each log with its commit and exit code: In scope — Logic: ruff, Semgrep and the scratch all_static.py ran on the final tree
- Message 3, item 8, rerun the proof on all three cases with the new entries: In scope — Logic: the command runs the four real command lines on the package-deletion shape, a one-line edit and a passing case
- Message 3, item 8, then one `challenge --local` round on the change since `9cdfdb1c5`: In scope — Logic: one `challenge --local` round and a closing round ran, and one more round ran on the change since `9cdfdb1c5`
- Message 3, plan record, fill Verification with the proof lines and fix the byte count: In scope — Logic: the hook-speed line stays at the head with no net growth of the always-loaded text
- Message 3, plan record, a row for the `capture_fresh.TAKING_FILES` constraint: In scope — Logic: no changed file is in `capture_fresh.TAKING_FILES`
- Message 3, plan record, a row for the Complete check: In scope — Logic: the Complete check runs with `--base origin/develop`
- Message 3, plan record, a row for the review rounds, all with commits and verdicts: In scope — Logic: one `challenge --local` round and a closing round ran, and one more round ran on the change since `9cdfdb1c5`
- Message 3, plan record, the final head and hooks tree: In scope — Logic: the final head and its hooks tree are named
- Message 3, plan record, the commit cap, the count and the 85 cap: In scope — Logic: the branch stays local and under the commit cap
- Message 3, plan record, split the old line 34 into one row per item: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 3, plan record, state the limits of the guard entry: In scope — Logic: the limits of the guard entry and of the older cases are stated
- Message 3, plan record, rows for owner message 2 and this one: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 4, run `plans.validate_plan` and the `plan_coverage.py` row rules in memory on the plan with Status Ready, the Reviewer line set and Blockers None, and get 0 errors: In scope — Logic: the plan has 0 errors when read as Ready with the Reviewer line set and Blockers None
- Message 4, each acceptance line names `tests/<file>.py::<test>` or `N/A — <reason>`: In scope — Logic: the plan has 0 errors when read as Ready with the Reviewer line set and Blockers None
- Message 4, each count, timing, Semgrep or check log names its commit and hooks tree in its own text: In scope — Logic: each count, timing, Semgrep and check log names its commit and hooks tree in its own text
- Message 4, a Semgrep log also holds its command, configs, file list and exit code: In scope — Logic: each count, timing, Semgrep and check log names its commit and hooks tree in its own text
- Message 4, save the message as an owner message: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 3, then the full suite on the task owner's word: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Common rules, rule or skill text changes need the Writing Great Skills Reader and a Claude judge case: In scope — Logic: no agent case reads `efficiency.md`

## Repository context

Owners: `.hooks/hook_work.py` (the whole command, one module file: trees, clones, counter, runs, verdict); `.hooks/hard-eng.py` (the lazy branch); `.agents/skills/he/references/efficiency.md` (the text line).
Same cause: the places that time a hook change by hand are builder scripts in scratch folders; no repository code does it. `tests/test_gate_speed.py` counts inside single tests and stays.
Single source: The entry table (script, arguments, input) and the counter source live only in `hook_work.py`.
Facts found while building: (1) A real stop hook runs `check --quick` as a child process, so the counter loads in every Python process through a `sitecustomize` on `PYTHONPATH`, which chain-loads the system one; the counts of the parent and its children are summed. (2) `check` re-runs itself under `uv` when `yaml` is missing, so the command runs under the same runtime first. (3) The import count varied by up to 10 between runs because an import audit event fires once for each thread that races into the same import; the harness now counts each module name once for each process, and six runs of `stop` on the doc-edit case give 386 imports every time (event counting gave 443, 446, 443, 443, 443, 443). (3b) File opens of a pre-push varied by 1 to 3 between runs of the same tree because a pre-push opens the lock of every push copy that any other run leaves in the shared temp folder, and other agents and parallel proof runs leave copies there; each clone now has its own temp folder (`TMPDIR`), and eight alternating runs on three cases at once give the same file opens on every run. (3c) A pre-push takes its base from the remote of the clone, so the first design gave the head side a push range that held its install commit: the comment check read the changed hook file and added one file open and about 2,500 calls to head only. Each clone now has its own bare remote that holds the install commit as its default branch, and a head that differs from its base only by the four lines of the dispatcher branch gives equal counts, calls included, for pre-push and stop. (4) The session start reads every tracked project file for the file-size check, so one more tracked hook file adds one file open at every session start and more calls and opens at pre-push; this is real work of a new hook file, so the whole branch reads `counts head <= base: no` for `session` and `stop` on the proof cases, and the dispatcher branch is proven count-neutral on its own by a head that differs from its base only by the four lines of the branch (the module is on both sides). (5) `sys.setprofile` covers one thread, so the counter sets it for worker threads too. (6) Git freshens object mtimes in the shared clone's source, so the case-left-as-it-was test excludes `.git` and compares refs.

## Decisions + authorization

Blockers: Reviewer: Pending — the task owner starts the second reader and the review for this batch (common builder rules, step 5); a builder starts none.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A tree against its own copy says counts head <= base: yes → `tests/test_hook_work.py::test_a_tree_against_its_own_copy_does_no_more_work`
- [ ] One more import, file open, process start or regex compile in head says no, one test for each counter → `tests/test_hook_work.py::test_one_more_of_a_counted_kind_gives_no_and_raises_its_own_row` for each counter and `tests/test_hook_work.py::test_the_verdict_allows_no_extra_of_a_strict_counter`
- [ ] Calls may differ inside the control band → `tests/test_hook_work.py::test_calls_may_differ_inside_the_spread_of_two_copies_of_the_base`
- [ ] A module imported twice counts once, so racing threads give the same import count in every run → `tests/test_hook_work.py::test_a_module_imported_twice_counts_once`
- [ ] An import that the counter itself makes still counts → `tests/test_hook_work.py::test_an_import_that_the_counter_itself_makes_still_counts`
- [ ] Work in a worker thread is counted → `tests/test_hook_work.py::test_work_in_a_worker_thread_is_counted`
- [ ] Work in a child Python process is counted → `tests/test_hook_work.py::test_work_in_a_child_python_process_is_counted`
- [ ] A head with another outcome gets no verdict and the line where its output ends → `tests/test_hook_work.py::test_a_head_with_another_outcome_gets_no_verdict_and_its_last_line`
- [ ] A crash of the head shows the last line of its traceback → `tests/test_hook_work.py::test_a_crash_of_the_head_shows_the_last_line_of_its_traceback`
- [ ] A stop that finds nothing to check gets no verdict → `tests/test_hook_work.py::test_a_stop_that_finds_nothing_to_check_gets_no_verdict`
- [ ] Two copies of the base that disagree give no verdict → `tests/test_hook_work.py::test_two_copies_of_the_base_that_disagree_give_no_verdict`
- [ ] The case repository is left as it was → `tests/test_hook_work.py::test_the_case_repository_is_left_as_it_was`
- [ ] Each entry runs the command line of the hook settings → `tests/test_hook_work.py::test_each_entry_runs_the_command_line_of_the_hook_settings`
- [ ] The hooks run from the tree installed in their own clone → `tests/test_hook_work.py::test_the_hooks_run_from_the_tree_installed_in_their_own_clone`
- [ ] Every clone sees the same changed files as the case → `tests/test_hook_work.py::test_every_clone_sees_the_same_changed_files_as_the_case`
- [ ] The session folder is restored before each run → `tests/test_hook_work.py::test_the_session_folder_is_restored_before_each_run`
- [ ] The clone path holds no link → `tests/test_hook_work.py::test_the_clone_path_holds_no_link`
- [ ] Uncommitted hook edits are not measured → `tests/test_hook_work.py::test_uncommitted_hook_edits_are_not_measured`
- [ ] Every entry runs on all sides with the same outcome → `tests/test_hook_work.py::test_every_entry_runs_on_all_sides_with_the_same_outcome`
- [ ] The CPU difference is inside the band of two copies of the base → `tests/test_hook_work.py::test_the_cpu_difference_is_inside_the_band_of_two_copies_of_the_base`
- [ ] The output is counts, then CPU, then one verdict line per entry → `tests/test_hook_work.py::test_the_output_is_counts_then_cpu_then_one_verdict_line_per_entry`
- [ ] A module file added to the hooks folder adds no call → `tests/test_hook_work.py::test_a_module_file_added_to_the_hooks_folder_adds_no_call`
- [ ] Session and stop load no hook_work module → `tests/test_hook_work.py::test_session_and_stop_load_no_hook_work_module`
- [ ] The dispatcher runs the command → `tests/test_hook_work.py::test_the_dispatcher_runs_the_command`
- [ ] Logic: no helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already compares two trees → N/A — read both: `test_gate_speed.py` counts git starts, imports and patterns inside single tests with audit hooks and a call counter, and `test_ci_speed.py` guards hot-path text patterns; neither compares two trees, so the command shares no helper with them
- [ ] Logic: the dispatcher branch adds no work to a hook start → N/A — counted, not a test: a source repository where the base is `origin/develop` plus `hook_work.py` and the head adds only the lazy branch to `.hooks/hard-eng.py` (four lines), measured on the doc-edit case with all four entries; a head with the branch and no module fails the types gate, so the module is on both sides; the counts are under Verification
- [ ] Logic: a case where stop and pre-push exit 0 on every side is measured → N/A — real runs, not tests: the doc-edit case is a clone of this repository's base `386705e35` with a one-line README edit; stop prints `quick checks passed` and pre-push passes on base, head and control; the two older cases are kept, and their limits are in Risks + recovery
- [ ] Logic: the command runs the four real command lines on the package-deletion shape, a one-line edit and a passing case → N/A — real runs, not tests: the outputs are under Verification
- [ ] Logic: ruff, Semgrep and the scratch all_static.py ran on the final tree → N/A — scratch runs, not tests: logs and exit codes are under Verification
- [ ] Logic: the hook-speed line stays at the head with no net growth of the always-loaded text → N/A — checked by command, not a test: the line and both reasons (`measure any speedup per Optimisation above`, `because tiny fixtures hide O(N²) scaling`) are present; the byte count and the skill checks are under Verification
- [ ] Logic: the Reader reads the changed line of `efficiency.md` → N/A — a review, not a test: the Reader found 6 problems on the first pass (one reworded line, three restored rules, one restored phrase, one offset); the second pass of the same Reader returned `READER: clean`; the speedup pointer was cut at that time and is restored at the head (no new Reader pass, since the line is the develop text)
- [ ] Logic: no agent case reads `efficiency.md` → N/A — no `tests/agent_checks.py` case reads `efficiency.md`, so there is no Claude or Codex case to run for it
- [ ] Logic: no changed file is in `capture_fresh.TAKING_FILES` → N/A — checked by reading the list against `git diff --name-only origin/develop`: none of the changed files is listed, so the constraint does not bind this change
- [ ] Logic: the Complete check runs with `--base origin/develop` → N/A — a check, not a test: it refuses while the plan is Draft, which is expected until the second reader; the log is under Verification
- [ ] Logic: one `challenge --local` round and a closing round ran, and one more round ran on the change since `9cdfdb1c5` → N/A — reviews, not tests: the rounds, commits and verdicts are under Verification
- [ ] Logic: the final head and its hooks tree are named → N/A — a record, not a test: head `755122b43`, `.hooks` tree `427f71f0d49fe0e146a975efc2fa3a0ad42e6fb3`; no hook file changed after the timed tree
- [ ] Logic: the branch stays local and under the commit cap → N/A — process, not a test: 36 commits over `origin/develop` (hand back at about 60, the 85 cap is never raised); no push and no PR
- [ ] Logic: each test commit came before the code commit that makes it pass → N/A — process, not a test: the red commits are listed under Baseline + execution
- [ ] Logic: every coverage row of this plan uses a form the plan check accepts → N/A — the plan check reads the rows; `check` runs it
- [ ] Logic: the limits of the guard entry and of the older cases are stated → N/A — a record, not a test: Risks + recovery states them
- [ ] Logic: the plan has 0 errors when read as Ready with the Reviewer line set and Blockers None → N/A — a check, not a test: `plans.validate_plan` returned `Ready` for a copy of this plan with Status Ready, a Reviewer line that names a finished reader, Blockers None and Result Passed, and `plan_coverage.form_errors` gave no error on it
- [ ] Logic: each count, timing, Semgrep and check log names its commit and hooks tree in its own text → N/A — a record, not a test: the proof logs end with the head commit, the hooks tree and the base commit; the static and test logs begin with the commit, the hooks tree and the command and end with the exit code; the Semgrep log holds its configs and file list in its command

## Baseline + execution

Result: Pending
Evidence: Base develop `386705e35`.
Execution: one builder; red tests first in their own commits (`65f6715ce`, `f1ac4263a`, `24b8cc6e3`, `978e9f372`, `516f81b60`, `738247a9b`, `24e31aae6`, `90968156a`, `82c2ee1f7`, `49a2b3516`), then the code; the redesign to real command lines in `738247a9b` to `7e9163595`; the Draft state is expected until the second reader.

## Risks + recovery

The case is its committed HEAD: uncommitted work in the case is not measured. State is warm after one unmeasured run, so a path that a saved result skips is skipped on every side. The output prints the exit code of each side and not whether the hook blocked, so the plan states what each case ends with (read by running each entry once on the base tree `386705e35`): doc-edit is the passing case: stop prints `quick checks passed` and pre-push passes, so both run their whole path. On one-line-edit stop ends with `Failed gates: secrets-files, lint, format, shipped-focused-tests, types` (exit 0 with a block) and pre-push passes. On package-deletion both stop (exit 0 with a block) and pre-push (exit 1) end at the plan refusal `Size: big ... a plan is needed`. So the stop path of one-line-edit and the stop and pre-push paths of package-deletion end early, before the later gates run; their counts hold the work up to that point and on every side alike. Limits of the guard entry: it runs `polling.py` from the clone with one Bash payload, so it starts no process and reads 14 files; it measures the guard's import and call work, not a gate. Proofs name the base commit `386705e35` and not `origin/develop`, because `origin/develop` moved while the proofs ran and a base tree newer than the project makes the gates fail on the base itself. The head of this branch adds a hook file, so session, stop and pre-push can read `no` on counts by design (Facts found, item 4); a builder who adds no hook file sees `yes`. Recovery: delete the command; no other file depends on it.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: head `755122b43`, `.hooks` tree `427f71f0d49fe0e146a975efc2fa3a0ad42e6fb3`, 36 commits over `386705e35`, the base of this branch. `efficiency.md` is 21,329 bytes at the head and 21,364 on develop.
Tests (logs `tests-hook-work.log` and `tests-related.log`, each naming commit `755122b43` and `.hooks` tree `427f71f0d`, exit 0): `tests/test_hook_work.py` 47 passed; with `tests/test_skill_links.py`, `tests/test_gate_speed.py` and `tests/test_agent_hooks.py`, 160 passed. The full suite waits for the task owner's word.
Static checks on the same commit and tree, each log naming its commit, tree, command and exit code: `ruff check` and `ruff format --check` on `.hooks` and `tests` exit 0 (`ruff-check.log`, `ruff-format.log`); `biome ci .agents/skills` exit 0 (`biome.log`); Semgrep with `p/python`, `.agents/skills/he/semgrep/python.yaml` and `.agents/skills/he/semgrep/performance.yaml` on `.hooks/hook_work.py`, `.hooks/hard-eng.py` and `tests/test_hook_work.py`: 164 rules, 0 findings, exit 0 (`semgrep.log`); the scratch all_static.py `failed: none` (`all-static.log`, the same run found an unused function and eight repeated test lines on the way; each is fixed in its own commit, `af255cd1e` and `755122b43`).
Skill text: `efficiency.md` is 21,329 bytes against 21,364 on develop; both `measure any speedup per Optimisation above` and `because tiny fixtures hide O(N²) scaling` are present; `tests/test_skill_links.py` is part of the 160 passes above.
Timed tree: proofs ran on head `7e9163595`, `.hooks` tree `a38351aa9`. One hook file changed after it: `af255cd1e` removes the unused function `no_input` from `hook_work.py`. A recount of all four entries on the doc-edit case with head `755122b43` (logs `recount-session.log`, `recount-guard.log`, `recount-pre-push.log`, `recount-stop.log`, one sample, three counted runs) gives the same imports, file opens, process starts and regex compiles as the proofs; it is not a timed best of 40.
Final `.hooks` tree `427f71f0d49fe0e146a975efc2fa3a0ad42e6fb3` at `755122b43` and at every later commit, which change only this plan.
Faults of the harness that the proofs found, each fixed after a red test: file opens that vary between runs because a pre-push opens the lock of every push copy that other runs leave in the shared temp folder (`90968156a`, `936c07649`); a pre-push base taken from the original case repository, so the head side checked its install commit (`82c2ee1f7` to `7e9163595`); a base of `origin/develop` that moved while the proofs ran, replaced by the commit `386705e35`. The older proofs that these faults spoiled are not used.
Dispatcher branch: a scratch source repository with base `a837eac4e` (develop plus the module) and head `e6d46c450` (the four lines of the branch) on the doc-edit case: counts head <= base `yes` for session, guard and stop, and for pre-push on the rerun (`proof9-dispatcher.log`, `proof9b-reruns.log`). Its first pre-push run read CPU `no` by 11 ms on a machine with a load average above 40, and the rerun read `yes`.
Complete check: `python3 .hooks/hard-eng.py check --base origin/develop` is run after the plan record; it refuses while the plan is Draft, which is expected until the second reader (`complete2.log`).
Proof, base `386705e35` (the base of this branch), best of 40 in 2 runs, 5 counted runs, one line for each case and entry:
  - doc-edit session (`proof10-doc-edit.log`): exit 0/0/0; imports 189/189, opens 903/904, starts 8/8, regex 780/780 (base/head); calls 1275177/1275341 noise 200; counts no, CPU yes
  - doc-edit guard (`proof10-doc-edit.log`): exit 0/0/0; imports 14/14, opens 14/14, starts 0/0, regex 27/27 (base/head); calls 4709/4709 noise 0; counts yes, CPU yes
  - doc-edit pre-push (`proof10-doc-edit.log`): exit 0/0/0; imports 460/460, opens 1587/1587, starts 45/45, regex 2214/2214 (base/head); calls 1706973/1707121 noise 16; counts no, CPU yes
  - doc-edit stop (`proof10-doc-edit.log`): exit 0/0/0; imports 386/386, opens 3384/3385, starts 54/54, regex 1677/1677 (base/head); calls 4868297/4869355 noise 205; counts no, CPU yes
  - one-line-edit session (`proof10-one-line-edit.log`): exit 0/0/0; imports 189/189, opens 467/468, starts 7/7, regex 780/780 (base/head); calls 596687/597043 noise 110; counts no, CPU yes
  - one-line-edit guard (`proof10-one-line-edit.log`): exit 0/0/0; imports 14/14, opens 14/14, starts 0/0, regex 27/27 (base/head); calls 4709/4709 noise 0; counts yes, CPU yes
  - one-line-edit pre-push (`proof10-one-line-edit.log`): exit 0/0/0; imports 460/460, opens 878/878, starts 40/40, regex 2205/2205 (base/head); calls 905342/905342 noise 16; counts yes, CPU yes
  - one-line-edit stop (`proof10-one-line-edit.log`): exit 0/0/0; imports 359/359, opens 827/828, starts 45/45, regex 1644/1644 (base/head); calls 992112/992540 noise 168; counts no, CPU yes
  - package-deletion session (`proof10-package-deletion.log`): exit 0/0/0; imports 189/189, opens 467/468, starts 7/7, regex 780/780 (base/head); calls 594987/595339 noise 38; counts no, CPU yes
  - package-deletion guard (`proof10-package-deletion.log`): exit 0/0/0; imports 14/14, opens 14/14, starts 0/0, regex 27/27 (base/head); calls 4709/4709 noise 0; counts yes, CPU yes
  - package-deletion pre-push (`proof10-package-deletion.log`): exit 1/1/1; imports 455/455, opens 852/852, starts 39/39, regex 2043/2043 (base/head); calls 838781/838781 noise 16; counts yes, CPU yes
  - package-deletion stop (`proof10-package-deletion.log`): exit 0/0/0; imports 336/336, opens 620/621, starts 26/26, regex 1272/1272 (base/head); calls 741876/742218 noise 0; counts no, CPU yes
  - dispatcher session (`proof9-dispatcher.log`): exit 0/0/0; imports 189/189, opens 904/904, starts 8/8, regex 780/780 (base/head); calls 1274316/1274313 noise 104; counts yes, CPU yes
  - dispatcher guard (`proof9-dispatcher.log`): exit 0/0/0; imports 14/14, opens 14/14, starts 0/0, regex 27/27 (base/head); calls 4709/4709 noise 0; counts yes, CPU yes
  - dispatcher pre-push (`proof9-dispatcher.log`): exit 0/0/0; imports 460/460, opens 1587/1587, starts 45/45, regex 2214/2214 (base/head); calls 1707121/1707121 noise 16; counts yes, CPU no (rerun in `proof9b-reruns.log`: CPU yes)
  - dispatcher stop (`proof9-dispatcher.log`): exit 0/0/0; imports 386/386, opens 3385/3385, starts 54/54, regex 1677/1677 (base/head); calls 4869369/4869267 noise 98; counts yes, CPU yes
Reviews: Round 1 at `a2b8ed7f9` was not done (the head moved during the review; its five findings had no verdict). Round 2 at `61cd9152d` found one must-fix and three worth-fixing problems, all fixed in `9cdfdb1c5`. Round 3 at `9cdfdb1c5` was the closing round: clean. All three ran in a new Claude session, because Codex and agy were out of quota. Round 4, on the change since `9cdfdb1c5`: pending.
E2E: N/A — agent tool command with no user journey; the tests drive the real command with a fake hooks repository.
Real service: N/A — no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
