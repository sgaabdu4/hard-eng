# One command that counts a hook change's work

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #1053
Follow-up: None — one command replaces the timing scripts that builders wrote for each change.

## Outcome + scope

A builder who changes a hook runs `python3 .hooks/hard-eng.py hook-work --base <ref> --entry stop --entry session` and reads one verdict line per entry: whether head does no more counted work than base, and whether head's CPU difference is inside the control band (#1053). The command builds the base, head and a control tree from git, runs each in fresh processes in turns, and counts calls, process starts, imports, file opens and regex compiles inside the entry. Non-goals: judging a change that makes the base answer right (a Proposal row stays the builder's job); measuring uncommitted edits.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1053, read in full; the task owner's brief for #1053 (message 1) and its second message (message 2), each read in full; the four #1031 counting scripts, read in full; the common builder rules, read in full.
Reviewer: Pending
Deliverables: None

- #1053 problem, agents write timing scripts again and again and wall time gives no answer under load: In scope — The output prints counts, then CPU, then one verdict line per entry
- #1053 not checked, whether a helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already covers this: In scope — Logic: no helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already compares two trees
- #1053 suggestion 1, a command runs a named hook entry on base and head trees in alternating fresh processes with compiled modules: In scope — The hook code runs from the archived tree and the project root is the case clone
- #1053 suggestion 2, counts first, then the wall-time spread: In scope — The output prints counts, then CPU, then one verdict line per entry
- #1053 suggestion 3, the hook-speed rule still judges time and counts explain it: In scope — The CPU difference is inside the band of two copies of the base across all runs
- #1053 revision, develop 38e253f67: Proposal — built on `origin/develop` 386705e35, the base message 1 names; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 1, item 1, a subcommand that runs a named hook entry (stop `check --quick`, pre-push, session start, a tool guard): In scope — Each of the four entries runs on both sides with the same exit code
- Message 1, item 1, builds both trees once from git with `git archive` and compiles the modules, never `cp -R`: In scope — The hook code runs from the archived tree and the project root is the case clone
- Message 1, item 1, fresh processes in turns, counts inside the scopes the real entry opens: In scope — The stop and pre-push entries run through the dispatcher script
- Message 1, item 2, counted work first, then CPU time as best of N for base, head and a control in turns: In scope — The output prints counts, then CPU, then one verdict line per entry
- Message 1, item 2, one plain verdict line per entry: In scope — The output prints counts, then CPU, then one verdict line per entry
- Message 1, item 3, the case is a fixture repo path or the current repo, no project names, no fixed case lists: In scope — Every side runs in its own clone and the case is left as it was
- Message 1, item 4, reuse the #1031 counting method, with counts inside the scopes `check` opens: In scope — Work in a worker thread is counted
- Message 1, item 5, the command adds nothing to hook start and is imported lazily: In scope — Session start and stop load no `hook_work` module
- Message 1, item 5, prove the dispatcher's own counts are unchanged: In scope — Logic: the dispatcher branch adds no work to a hook start
- Message 1, item 6, point the hook-speed text at the command in one line with no net growth of always-loaded text: In scope — The text line points builders at the command with no net growth of the always-loaded text
- Message 1, item 6, the line goes in `.agents/skills/he/references/efficiency.md`: Proposal — no hook-speed text exists, so the nearest text builders read is the Optimisation steps there, and the same file loses the same bytes; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Message 1, order, plan first, red tests first, focused tests per step, static gates once at the end, one `challenge --local` round then one closing round, then the Complete check: In scope — Logic: static gates, two review rounds and the Complete check run once at the end
- Message 1, prove the command on the package-deletion fixture shape and on a normal one-line edit, base `origin/develop`: In scope — Logic: the command runs the four real entries on a real project
- Message 1, no push, no PR, hand back at about 60 commits: In scope — Logic: the branch stays local, with no push and no PR
- Message 2, item 1, run the scratch all_static.py on the head and save the log with its commit: In scope — Logic: the scratch all_static.py passes on the head
- Message 2, item 2, run the Writing Great Skills Reader on the one `efficiency.md` line and record its result in the plan: In scope — Logic: the Reader reads the changed line of `efficiency.md`
- Message 2, item 2, record that the agent case does not apply, with the reason that no agent case reads `efficiency.md`: In scope — Logic: no agent case reads `efficiency.md`
- Message 2, item 3, use the coverage row forms of the common rules: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 2, item 3, remove the `Same cause` line about the Draft notice, since the Draft state is expected until the second reader: In scope — Logic: every coverage row of this plan uses a form the plan check accepts
- Message 2, item 4, wait for the second reader's findings, then the full suite on the task owner's word: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/hook_work.py` (the command: trees, clones, runs, verdict); `.hooks/hook_work_child.py` (the one process that runs an entry and counts); `.hooks/hard-eng.py` (the lazy branch); `.agents/skills/he/references/efficiency.md` (the text line).
Same cause: the places that time a hook change by hand are builder scripts in scratch folders; no repository code does it. `tests/test_gate_speed.py` counts inside single tests and stays.
Single source: The entry table (script, arguments, input) lives only in `hook_work.py`; the five counts live only in the child.
Facts found while reading the code: `check` re-runs itself under `uv` when `yaml` is missing, which replaces the process and ends any in-process count, so the command asks for that runtime first (`tool_setup.ensure_python_runtime`); `gate_runner.ROOT` and the dispatcher read the project root from their own file path, so the child sets that root to the case clone and keeps every other file path in the archived tree; `sys.setprofile` covers one thread, so the child sets it for worker threads too; counts of file opens vary by about 150 between two runs of the same `check` because worker threads race, so the verdict allows the spread of the base and control runs.

## Decisions + authorization

Blockers: Reviewer: Pending — the task owner starts the second reader and the review for this batch (common builder rules, step 5); a builder starts none.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A base run against a base run says counts head <= base: yes → `tests/test_hook_work.py::test_a_tree_against_its_own_copy_does_no_more_work`
- [ ] One more call, import, file open, process start or regex compile in head says no → `tests/test_hook_work.py::test_each_kind_of_added_work_flips_the_verdict`
- [ ] Work in a worker thread is counted → `tests/test_hook_work.py::test_work_in_a_worker_thread_is_counted`
- [ ] A head that ends with another exit code gets no verdict → `tests/test_hook_work.py::test_a_head_that_exits_differently_gets_no_verdict`
- [ ] Every side runs in its own clone and the case is left as it was → `tests/test_hook_work.py::test_the_case_repository_is_left_as_it_was`
- [ ] The hook code runs from the archived tree and the project root is the case clone → `tests/test_hook_work.py::test_hook_code_comes_from_the_ref_and_the_root_from_the_case`
- [ ] A hook file changed and not committed is not measured → `tests/test_hook_work.py::test_uncommitted_hook_edits_are_not_measured`
- [ ] The CPU difference is inside the band of two copies of the base across all runs → `tests/test_hook_work.py::test_the_cpu_difference_is_inside_the_band_of_two_copies_of_the_base`
- [ ] The output prints counts, then CPU, then one verdict line per entry → `tests/test_hook_work.py::test_the_output_is_counts_then_cpu_then_one_verdict_line_per_entry`
- [ ] Session start and stop load no `hook_work` module → `tests/test_hook_work.py::test_session_and_stop_load_no_hook_work_module`
- [ ] Each of the four entries runs on both sides with the same exit code → `tests/test_hook_work.py::test_every_entry_runs_on_both_sides_with_the_same_exit_code`
- [ ] The stop and pre-push entries run through the dispatcher script → `tests/test_hook_work.py::test_the_stop_and_pre_push_entries_run_through_the_dispatcher_script`
- [ ] A crash of an entry shows its traceback, also in the unmeasured first run → `tests/test_hook_work.py::test_a_crash_of_the_entry_shows_its_traceback`
- [ ] A module file added to the hooks folder is no added call → `tests/test_hook_work.py::test_a_module_file_added_to_the_hooks_folder_adds_no_call`
- [ ] The case clone path holds no link → `tests/test_hook_work.py::test_the_case_clone_path_holds_no_link`
- [ ] The dispatcher runs the command → `tests/test_hook_work.py::test_the_dispatcher_runs_the_command`
- [ ] Logic: no helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already compares two trees → N/A — read both: `test_gate_speed.py` counts git starts, imports and patterns inside single tests with audit hooks and a call counter, and `test_ci_speed.py` guards hot-path text patterns; neither compares two trees, so the command reuses the audit-event method and shares no helper
- [ ] Logic: the dispatcher branch adds no work to a hook start → N/A — counted, not a test: `hook-work --entry stop --entry pre-push` on this branch against `origin/develop`, since both run `hard-eng.py` through the new branch; the output is under Verification
- [ ] Logic: the command runs the four real entries on a real project → N/A — real runs, not tests; the outputs are under Verification
- [ ] Logic: static gates, two review rounds and the Complete check run once at the end → N/A — process, not a test: the logs are under Verification
- [ ] Logic: the branch stays local, with no push and no PR → N/A — process, not a test: the branch was never pushed
- [ ] Logic: the scratch all_static.py passes on the head → N/A — a scratch run, not a test: every gate it runs passes on `9cdfdb1c5` (`failed: none`); the log is under Verification
- [ ] The text line points builders at the command with no net growth of the always-loaded text → N/A — checked by command, not a test: `efficiency.md` is 21,355 bytes after and 21,364 before; `tests/test_skill_links.py` passes (14) and `biome ci` on `.agents/skills` passes
- [ ] Logic: the Reader reads the changed line of `efficiency.md` → N/A — a review, not a test: the Reader found 6 problems on the first pass (one reworded line, three restored rules, one restored phrase, one offset); the second pass of the same Reader returned `READER: clean`
- [ ] Logic: no agent case reads `efficiency.md` → N/A — no `tests/agent_checks.py` case reads `efficiency.md`, so there is no case to run on Claude or Codex
- [ ] Logic: every coverage row of this plan uses a form the plan check accepts → N/A — the plan check reads the rows; `check` runs it

## Baseline + execution

Result: Pending
Evidence: Base develop `386705e35`.
Execution: one builder; red tests first in their own commit, then the child, the command, the dispatcher branch and the text line.

## Risks + recovery

The case is its committed HEAD: uncommitted work in the case is not measured. State is warm after one unmeasured run, so a path that a saved result skips is skipped on every side; the output prints the exit code and the process starts of each side so a skipped path shows. The `guard` entry reads its two project-root paths from the archived tree, which holds no project. Recovery: delete the command; no other file depends on it.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: `tests/test_hook_work.py` 29 pass; with `test_gate_speed.py`, `test_agent_hooks.py` and `test_skill_links.py`, 189 pass. The scratch `all_static.py` passes on `9cdfdb1c5` (log `hook-work-1053-scratch/all-static-9cdfdb1.log`, `failed: none`). `challenge --local` found 4 problems in round 1 (all fixed); the closing round was clean. The command on the package-deletion fixture shape and on a one-line edit, base `origin/develop`, head `9cdfdb1c5` (`proof4.log`): counts head <= base and CPU inside the control band for `session`, `guard`, `stop` and `pre-push` in both cases. The Complete check waits for the second reader; the full suite runs on the task owner's word.
E2E: N/A — agent tool command with no user journey; the tests drive the real command with a fake hooks repository.
Real service: N/A — no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
