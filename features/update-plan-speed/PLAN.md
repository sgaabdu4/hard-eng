# The update plan step stays well under its 60-second limit

Status: Complete

## Outcome + scope

The plan step of a Hard Eng update (`setup.py <candidate> --plan --previous-source <previous>`) runs the service scan once and the file inventory once, and skips the slow source scan for a file that cannot import Supabase. A large installed project under load then stays well under the 60-second limit, which is not raised. Non-goals: the limit in `update.py`; any in-process cache; the speed of `check`, `session` or other hook entries.
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: the task owner's brief, one message, read in full
Reviewer: N/A — one source, read in full
Deliverables: None
Review declined: setup.py:790 setup.py:93 .hooks/project_setup.py:393 .hooks/mcp_setup.py:86 tests/performance/test_setup_scaling.py:58 the update plan still lists the repository again on three rare paths (a package that has a manifest and no gate group, a legacy `families` configuration, and a project that still holds the retired Appwrite guard) :: each path runs once for a project and only in a state a project leaves after one update; the fault was the typical update of an installed project, which lists once now, and a wider change would add parameters through `gate_config`, `adapt_packages` and `retire_appwrite_cli` for no gain in the 60-second case
Review declined: .hooks/mcp_setup.py:373 setup.py:138 .hooks/mcp_setup.py:625 .hooks/agent_hooks.py:586 .hooks/swift_setup.py:233 setup.py:526 setup.py:593 the optional `services` and `files` arguments keep a fallback that lists again :: about 25 direct test calls and the check, hook and update callers pass only the root, so required arguments would change every caller and test for no change in the update plan; the production path passes both values and the tests count one listing and one scan

- Fix 1, `plan_install` computes the services once and passes them to `unused_skills` and `configure_mcp`: In scope — A plan run computes the integrated services once
- Fix 2, the repository file list is built once per plan run and passed to its users, no cache: In scope — A plan run lists the repository files once
- Fix 3, make the Supabase source scan cheap for a file that cannot import Supabase: In scope — A file with a backslash and no Supabase name skips the source scan
- Fix 3, read why the backslash rule exists before changing it: Proposal — the rule only serves an import path that is written with escapes, such as `"@supabase/supabase-js"`, so the clause in `uses_supabase` goes and that case is a stated limit, as the brief allows; yes — user, "If it only serves escaped import paths, drop it, which removes a niche case." (the task owner's brief)
- Fix 4, compile the `integrated_services` patterns once at module level: In scope — The service scan passes no pattern text to `re` for each file
- Fix 5, only if the plan step is still over about 15 s: In scope — The plan step stays under about 15 s on the measurement project, or fix 5 removes the repeated work in `swift_projects` and `marionette_server`
- Results stay equal, the plan JSON before and after is the same: In scope — The plan JSON is equal before and after, except the source revision and the changed scaffold files
- Record the before and after times, at least 2 runs each side: In scope — The Verification evidence lists the runs of each side
- Each fix has a plan row committed before its code, then a failing test, then the fix, one commit each: In scope — The branch log shows the plan rows first, then each test commit, then its fix commit
- The gates: tests of each changed module, Semgrep performance rules, 1000-line limit, `hook_work.py`, `challenge --local` rounds, and the Complete check: In scope — The Verification evidence names each command with its result
- No push, no PR; the task owner ships: In scope — The builder hands back with no push and no PR
- The hook work count of the hook entries: In scope — The hook work count shows no more imports, file opens, process starts or regex compiles than develop

## Repository context

Owners: `setup.py` (`plan_install`, `unused_skills`, `configure_mcp`, `configure_shellcheck`, `configure_deployment`, `add_package_groups`, `gate_config`); `.hooks/agent_hooks.py` (`integrated_services`); `.hooks/mcp_setup.py` (`configure_mcp`, `detected_servers`, `marionette_server`); `.hooks/swift_setup.py` (`swift_projects`); `.hooks/project_setup.py` (`adapt_packages`); `.hooks/supabase_setup.py` (`uses_supabase`); `.hooks/gate_config.py` (`repository_files`).
Same cause: the file inventory and the service scan each run in many functions that each take the project root, so each call repeats the work. This change passes the value down from `plan_install` and keeps each new parameter optional, so every other caller works as before.
Single source: the service list has one owner, `integrated_services`, called once in `plan_install`; the file list has one owner, `repository_files`, called once in `plan_install` for the project root. Calls for another root (a skill folder, the scaffold source) stay. The backslash rule is the only copy of the escaped-import case.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "make Hard Eng's update plan step fast enough that it stays well under its 60-second limit on a large project under load" (the task owner's brief)

## Acceptance + steps

- [x] A plan run computes the integrated services once → `tests/performance/test_setup_scaling.py::test_a_plan_run_computes_the_services_once`
- [x] A plan run lists the repository files once → `tests/performance/test_setup_scaling.py::test_a_plan_run_lists_the_repository_files_once`
- [x] A file with a backslash and no Supabase name skips the source scan (the escaped-import case is dropped, see the Proposal row) → `tests/performance/test_setup_scaling.py::test_a_file_with_a_backslash_and_no_supabase_name_skips_the_source_scan`
- [x] The service scan passes no pattern text to `re` for each file → N/A — dropped, no code change: the first try (module-level patterns, then moved to `supabase_setup.py`) raised the regex compiles of the stop, session and pre-push hook entries (the hook work run showed 9 more compiles and about 4,000 more calls on session and pre-push), and Python's pattern cache already compiles each text once per run; its red test and fix are reverted on the branch
- [x] The plan step stays under about 15 s on the measurement project, or fix 5 removes the repeated work in `swift_projects` and `marionette_server` → N/A — counted, not a test: the plan step time on the measurement project, in the Verification evidence
- [x] The plan JSON is equal before and after, except the source revision and the changed scaffold files → N/A — counted, not a test: a compare script on the plan JSON of one installed measurement project, run at the base and at the head
- [x] The Verification evidence lists the runs of each side → N/A — process rule; the Verification evidence gives at least 2 runs at the base and at the head
- [x] The branch log shows the plan rows first, then each test commit, then its fix commit → N/A — process rule; the branch log shows each plan row commit before its test commit and each red test commit before its fix
- [x] The Verification evidence names each command with its result → N/A — process rule; the Verification evidence names the tests, Semgrep, line count, hook work, review and Complete check commands
- [x] The builder hands back with no push and no PR → N/A — process rule; the hand-back report shows no push
- [x] The hook work count shows no more imports, file opens, process starts or regex compiles than develop → N/A — counted, not a test: `uv run python hook_work.py --base origin/develop --case <an installed project's repo>`, the verdict lines in the Verification evidence

## Baseline + execution

Result: Passed
Evidence: Base develop `39dba84f0`. `check --base origin/develop --plan-stage Draft` on the starting code: exit 0 (no package reads this change, so the secret scans ran: `secrets-files` and `secrets-history` passed). Measurement project: a generated installed project with 21,712 tracked files (1,500 TypeScript sources with backslashes, 100 Dart, 100 Python, a Flutter app with an Xcode project and Swift, a Supabase and a Sentry import, a shell script and a Dockerfile), with an older revision of Hard Eng installed; the plan runs as `update.py` runs it. Base time, 2 runs under a load of 160 to 200: 21.3 s and 33.9 s wall, 10.6 s and 10.2 s CPU. cProfile of the base on that project: `integrated_services` 2 calls, 136 s of 171 s; `_slash_imports_supabase` 3,002 calls, 84 s; `repository_files` 9 calls, 25 s; `swift_projects` 16 s; `marionette_server` 5.4 s.
Execution: one builder; the order is fix 1, 2, 3, 4, then fix 5 only if the plan step is still over about 15 s; each fix is a plan row commit, a red test commit and a fix commit; each code-defect review runs through `challenge --local`.

## Risks + recovery

The inventory passed down may differ from a new call if a plan step writes into the tree between two calls. `plan_install` writes nothing; it fills the `changes` map. Dropping the backslash rule makes a project whose only Supabase import is written with escapes miss its Supabase integration; the case is a stated limit. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Head at the hand-back (see the report). Each red test failed before its fix: services once, 2 calls against 1 expected; files once, 6 listings of the project root against 1; backslash file, 1 source scan against 0. After each fix those tests passed. Plan step on the measurement project, base then head, 2 and 3 runs: base 21.3 s and 33.9 s wall, 10.6 s and 10.2 s CPU (load 160 to 200); head 2.1 s, 1.4 s and 1.5 s wall, 1.5 s, 1.3 s and 1.4 s CPU (load 25), so fix 5 is not needed (well under 15 s). The plan JSON of the head equals the base JSON on all 3 runs (431 files; values equal except the source revision and the changed scaffold files; the measurement project holds no escaped Supabase import, so the dropped case is not covered by it). Focused tests: 74 test files found with `grep -l` for the changed functions, 1371 passed, no `-n`. Semgrep `performance.yaml` on `setup.py` and the 4 changed hook files: 0 findings. Line counts: `setup.py` 1000, `agent_hooks.py` 1000, `mcp_setup.py` 999, every other changed file lower. Hook work run 2 against base `39dba84` on an installed project's repo, with fix 4 in place: stop and guard equal to base, session and pre-push 9 more regex compiles and about 4,000 more calls, so fix 4 was reverted; hook work was not run again after the revert and is left to the joined branch. Joined branch (fix/update-base-979): hook work at `44e4ea674` against `39dba84` on the cite-or-die case: imports, file opens, process starts and regex compiles equal on stop, pre-push, session and guard; pre-push calls 594,461 against 594,457, printed as "pre-push: counts head <= base: no; CPU difference inside the control band: yes"; session and guard "counts head <= base: yes". Focused tests of the joined branch: 12 files that load `update_pr`, 248 passed. Not checked: the stop entry's check on a real change; a real update run of an installed project.
E2E: N/A — agent tool command with no user journey; the tests build real git repositories and count real calls.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Escaped bug from the base branch: the update plan step scanned the services twice and listed the repository root 6 times, so a large project passed its 60 s limit; the three red call-count tests in this plan now catch it.

Delivery target: PR
Delivery: Pending — required remote proof (by the task owner).
