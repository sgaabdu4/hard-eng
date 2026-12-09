# One command that counts a hook change's work

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #1053
Follow-up: None — one command replaces the timing scripts that builders wrote for each change.

## Outcome + scope

A builder who changes a hook runs `python3 .hooks/hard-eng.py hook-work --base <ref> --entry stop --entry session` and reads one verdict line per entry: whether head does no more counted work than base, and whether head's CPU difference is inside the control band (#1053). The command builds the base, head and a control tree from git, runs each in fresh processes in turns, and counts calls, process starts, imports, file opens and regex compiles inside the entry. Non-goals: judging a change that makes the base answer right (a Proposal row stays the builder's job); measuring uncommitted edits.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1053, read in full; the task owner's brief for #1053 (message 1), read in full; the four #1031 counting scripts, read in full; the common builder rules, read in full.
Reviewer: Pending
Deliverables: None

- #1053 problem, agents write timing scripts again and again and wall time gives no answer under load: In scope — one command with counted work first and CPU time as best of N beside a control
- #1053 not checked, whether a helper in `tests/test_gate_speed.py` or `tests/test_ci_speed.py` already covers this: In scope — read both; `test_gate_speed.py` counts git starts, imports and patterns inside single tests with audit hooks and a call counter, and `test_ci_speed.py` guards hot-path text patterns; neither compares two trees, so the command reuses the audit-event method and shares no helper
- #1053 suggestion 1, a command runs a named hook entry on base and head trees in alternating fresh processes with compiled modules: In scope — `hook-work --entry` on three archived and compiled trees, one fresh process per run, in turns
- #1053 suggestion 2, counts first, then the wall-time spread: In scope — the counts table prints before the CPU table
- #1053 suggestion 3, the hook-speed rule still judges time and counts explain it: In scope — the verdict line gives the count answer and the CPU band answer apart, and the text line says CPU judges
- #1053 revision, develop 38e253f67: Proposal — built on `origin/develop` 386705e35, the base the brief names; yes — the task owner's brief, "git switch -c fix/hook-work-1053 origin/develop"
- Brief 1, a subcommand that runs a named hook entry (stop `check --quick`, pre-push, session start, a tool guard): In scope — entries `stop`, `pre-push`, `session`, `guard`
- Brief 1, builds both trees once from git with `git archive` and compiles the modules, never `cp -R`: In scope — `git archive` of `.hooks` and `.agents` at each ref, extracted with tarfile, then `compileall`
- Brief 1, fresh processes in turns, counts inside the scopes the real entry opens: In scope — `stop`, `pre-push` and `guard` run the real script of each tree (`hard-eng.py` or `polling.py`) as `__main__`, so their counts include the dispatcher; `session` calls `agent_hooks.handle_event` with the case folder, because the dispatcher takes its project root from its own path and the clone is not under the archived tree
- Brief 2, counted work first: calls, child and git process starts, imports, file opens, regex compiles: In scope — five counts and a git start count
- Brief 2, CPU time as best of N for base, head and a control in turns: In scope — `--samples` (default 40) and `--runs` (default 2), turns rotate
- Brief 2, one plain verdict line per entry: In scope — one line, counts yes or no, CPU inside or outside the band
- Brief 3, the case is a fixture repo path or the current repo, no project names, no fixed case lists: In scope — `--case PATH`, default the current repo; entries are the only table
- Brief 4, reuse the #1031 counting method; counts taken outside the scopes `check` opens matched no real caller: In scope — audit events and a call counter in every thread, run around the real script of the entry (`session` excepted, as above)
- Brief 5, the command adds nothing to hook start; import it lazily from the dispatcher and prove the dispatcher's counts are unchanged: In scope — the dispatcher branch sits after the session and stop fast path; a test shows `session` and `stop` load no `hook_work` module; the new branch runs on every other command, so the `stop` and `pre-push` entries, which run `hard-eng.py` itself, are the count proof, base against head
- Brief 6, point the hook-speed text at the command in one line with no net growth of always-loaded text: Proposal — the nearest rule text is the Optimisation steps in `.agents/skills/he/references/efficiency.md`, since no hook-speed text exists; the line goes there and the same file loses the same bytes; yes — the task owner's brief, "Point the hook-speed text that builders read at the command"
- Brief order, plan first, red tests first, focused tests per step, static gates once at the end, one `challenge --local` round then one closing round, the Complete check with `--base origin/develop`: In scope — see Baseline + execution
- Brief order, prove the command on the #1031 package-deletion fixture shape and on a normal one-line edit, base `origin/develop`: In scope — Verification holds both outputs
- Brief last line, no push, no PR, hand back at about 60 commits: In scope — this branch stays local

## Repository context

Owners: `.hooks/hook_work.py` (the command: trees, clones, runs, verdict); `.hooks/hook_work_child.py` (the one process that runs an entry and counts); `.hooks/hard-eng.py` (the lazy branch); `.agents/skills/he/references/efficiency.md` (the text line).
Same cause: the Stop hook's repeat failure (Draft asks for Ready, Ready asks for a second reader) has one cause: the plan stage Ready needs the second reader, which the task owner starts (common builder rules, step 5), so the plan stays Draft with the reviewer blocker until then. The places that time a hook change by hand are builder scripts in scratch folders; no repository code does it. `tests/test_gate_speed.py` counts inside single tests and stays.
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
- [ ] The CPU verdict is inside the band when head's difference is not above the control's → `tests/test_hook_work.py::test_the_cpu_difference_is_inside_the_band_of_two_copies_of_the_base`
- [ ] The output prints counts, then CPU, then one verdict line per entry → `tests/test_hook_work.py::test_the_output_is_counts_then_cpu_then_one_verdict_line_per_entry`
- [ ] Session start and stop load no `hook_work` module → `tests/test_hook_work.py::test_session_and_stop_load_no_hook_work_module`
- [ ] Each of the four entries runs on both sides with the same exit code → `tests/test_hook_work.py::test_every_entry_runs_on_both_sides_with_the_same_exit_code`
- [ ] The stop and pre-push entries run through the dispatcher script → `tests/test_hook_work.py::test_the_stop_and_pre_push_entries_run_through_the_dispatcher_script`
- [ ] A crash of an entry shows its traceback, also in the unmeasured first run → `tests/test_hook_work.py::test_a_crash_of_the_entry_shows_its_traceback`
- [ ] A module file added to the hooks folder is no added call → `tests/test_hook_work.py::test_a_module_file_added_to_the_hooks_folder_adds_no_call`
- [ ] The case clone path holds no link → `tests/test_hook_work.py::test_the_case_clone_path_holds_no_link`
- [ ] The dispatcher runs the command → `tests/test_hook_work.py::test_the_dispatcher_runs_the_command`
- [ ] Logic: the dispatcher branch adds no work to a hook start → N/A — counted, not a test: `hook-work --entry stop --entry pre-push` on this branch against `origin/develop`, since both run `hard-eng.py` through the new branch; the output is under Verification
- [ ] Logic: the command runs the four real entries on a real project → N/A — real runs, not tests; the outputs are under Verification
- [ ] The text line points builders at the command with no net growth of the always-loaded text → N/A — checked by command, not a test: `efficiency.md` is 21,359 bytes after and 21,364 before; `tests/test_skill_links.py` passes (14) and `biome ci` on `.agents/skills` passes; the Reader and the Claude judge case stay open because no `tests/agent_checks.py` case reads `efficiency.md`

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
Evidence: Pending.
E2E: N/A — agent tool command with no user journey; the tests drive the real command with a fake hooks repository.
Real service: N/A — no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
