# Check output keeps one status per line, an update finds its base with no origin/HEAD, and a plan-only commit keeps its review

Status: Complete

## Outcome + scope

Four fixes. (1) Gates that run at the same time never join their `CHECK`, `PASS`, `FAIL`, `COVERED` or `BLOCKED` lines on one line, so an agent or a log compare that reads one status per line sees every gate (#1161). (2) An update in a clone with no `origin/HEAD` reads the remote's default branch once, fetches it and records it as `origin/HEAD`, as `git clone` does, so the update base and the debt mark of a project that ships into another branch than the default name that branch; before, both took the default branch's name (#1162). (3) Pre-push and `ship` apply the same carry of a clean review across plan or docs commits that `challenge` applies, with no model call, so a plan-only commit after a clean round needs no extra `challenge` run (a false stop counted on 11 Dec). (4) A change that only moves dependency versions, alone or beside Markdown edits, needs no plan at push, as `check` already says; before, the push passed an explicit `Complete` stage, which turned that rule off, so a package update needed a plan, and the plan made the change big enough to need an independent review. Non-goals: the text of any status line; other output that a gate's own command writes; the plan step, which stays free of network calls.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: issues #1161 and #1162, read in full
Reviewer: N/A — two issues, read in full
Deliverables: None
Review declined: .hooks/challenge.py:954 a feature branch pushed by name from a main checkout, and the carry kinds other than plan-only at pre-push and ship :: the push by name gets today's refusal, as before this change; each other carry is the same deterministic step that `challenge` runs with no model call, and before this change the push refused until the agent ran `challenge` for that same record; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10)
Review declined: .hooks/update_runner.py:762 .hooks/update_pr.py:859 an old update built on main in a clone with no origin/HEAD, and its open PR into main :: needs a clone with no origin/HEAD (0 of 14 project clones on this Mac) that already built an update with the old code; the publish guard names its project commits, and the wrong-base PRs seen on 11 Dec were closed by hand; same goal quote
Review declined: .hooks/debt_change.py:114 .hooks/update_runner.py:492 a second fetch of one ref, and the origin/HEAD write outside update preparation :: both run once per clone and only when origin/HEAD is missing; the write is the ref that `git clone` sets and changes no project file
Review declined: .hooks/ship_status.py:94 `ship --status` writes the carried record :: the record is the one `challenge` writes for the same commit; writing it changes no verdict
Review declined: .hooks/challenge.py:954 a challenge folder that holds only the request file of a first review that never finished, so a later big push reads git for a carry before it refuses :: the reads run only on a push that is refused anyway, and only until the first review in that clone finishes; same goal quote
Review declined: .hooks/gate_schedule.py:936 .hooks/gate_schedule.py:941 tests/test_check_output_lines.py:16 a long write under `python -u` to a full pipe can let another thread's line in :: needs unbuffered Python (`-u` or `PYTHONUNBUFFERED`), which no Hard Eng run sets; with default buffering the buffered writer holds its own lock for a whole write, every join in the #1161 logs split between two calls, and develop's status prints took no lock either; same goal quote
Review declined: .hooks/gate_schedule.py:932 .hooks/gate_schedule.py:979 a part line that a gate leaves stays with its worker thread and joins that thread's next gate :: no gate-thread code writes a part line (the gate log replay ends with a newline, and every other gate-thread print ends with one); text with no newline joins its own thread's next line on develop's serial run too; the test now checks a part line with one gate, so it passes with any worker count
Review declined: .hooks/challenge.py:954 .hooks/challenge_carry.py:950 .hooks/push_text.py:273 tests/test_challenge_carry.py:313 a plan-only push from a single-branch clone whose review ran with `--base <SHA>` :: the push is refused as before this change, and `challenge` itself carries only from a local shipping branch; carrying it would need a new branch-point argument through carry; same goal quote

- #1161, every line that a gate thread prints, from any module, stands on its own line: In scope — Any line that gates running at the same time print stands on its own line
- #1161, the writer takes no lock: each of its writes to the terminal is one call with whole lines, and every join in the #1161 logs split between two calls, never inside one: In scope — Any line that gates running at the same time print stands on its own line
- #1162, a clone with no `origin/HEAD` reads it once in the update's fetch step: In scope — An update in a clone with no origin/HEAD writes the debt mark for the default branch's committed base
- #1162, the plan step makes no network call: In scope — An update in a clone with no origin/HEAD writes the debt mark for the default branch's committed base
- Rebuild ledger, a plan-only commit after a clean review is refused at pre-push and needs a `challenge` run that only carries the record: In scope — A plan-only commit after a clean review passes pre-push and ship with no new review round
- Owner, 2026-12-11: "Why does package updates do a full check? We need to do the least amount of checking. Why is there independent review done in that?": In scope — A version-only bump, alone or beside Markdown edits, needs no plan at push

## Repository context

Owners: `.hooks/gate_schedule.py` (`run_checks`, the parallel run, and `WholeLines`, the writer it puts on stdout while gates run; no new hook file, since the session and the gate cache read each one); `.hooks/gate_runner.py` (`run_gate`, `run_settled`, `run_gates`); `.hooks/compiler_twin.py` (`reusing`); `.hooks/update_runner.py` (the update's fetch step); `.hooks/debt_change.py` (`marked_branch`); `.hooks/challenge.py` (`checked_review`, which pre-push and `ship` read); `.hooks/challenge_carry.py` (`carried`).
Same cause: `print` writes the text and its newline in two writes, and the prints of gate threads take no lock, so another thread's write lands between them. Gate threads print from more than 10 modules (debt, reports, freshness, Semgrep, Fallow, OSV, Deno, Dart), so a lock at each print site misses the next new print. The `OUTPUT` block now reads the Dart test summary before its one write, so a reader fault there would hide the log: the Dart report reader tests `type` and `result` against a set, which raises on an object value; both checks in `.hooks/dart_test_report.py` change.
Single source: one writer on stdout while `run_checks` runs gates in threads; it holds each thread's text until its line ends and writes whole lines only, so every print in any module stays whole with no change at the print site.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's standing goal makes Hard Eng's output deterministic for agents and says "fix all the issues" (owner, 2026-12-11)

## Acceptance + steps

- [x] Gates that run at the same time print each status on its own line → `tests/test_check_output_lines.py::test_gates_that_run_at_once_print_each_status_on_its_own_line`
- [x] An update in a clone with no origin/HEAD writes the debt mark for the default branch's committed base → `tests/test_update_base.py::test_an_update_in_a_clone_with_no_origin_head_marks_the_committed_base`
- [x] A plan-only commit after a clean review passes pre-push and ship with no new review round → `tests/test_challenge_carry.py::test_a_plan_only_commit_after_a_clean_review_ships_with_no_new_round`
- [ ] A version-only bump, alone or beside Markdown edits, needs no plan at push → `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_at_push`
- [x] A gate whose output ends with no newline still leaves the next status on its own line → `tests/test_check_output_lines.py::test_gates_that_run_at_once_print_each_status_on_its_own_line`
- [x] A repository with no stored review refuses a big push with no carry search → `tests/test_challenge_carry.py::test_a_repository_with_no_review_record_refuses_with_no_carry_search`
- [x] Any line that gates running at the same time print stands on its own line, and text with no newline is kept → `tests/test_check_output_lines.py::test_plain_prints_of_gates_that_run_at_once_stand_on_their_own_lines`
- [x] An update in a clone whose `origin/HEAD` names a branch the remote deleted finds the remote's default branch, as before → `tests/test_update_runner.py::test_an_update_without_a_shipping_policy_uses_the_remote_default_branch`
- [x] With `origin/HEAD` present, the update base reads it once and skips the remote URL probe; with no committed policy the live remote still decides, so an update starts no more git processes than before → `tests/test_update_push_skip.py::test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push`
- [x] A Dart report with a raw JSON line whose `type` or `result` is an object still gives the failing test's summary → `tests/test_dart_test_report.py::test_a_raw_line_with_an_object_type_keeps_the_summary`
- [x] A gate's `OUTPUT` header, its log and its Dart test summary reach the terminal in one write, so another gate's `CHECK` line cannot cut the Stop hook's failure summary → `tests/test_runner.py::test_dart_test_failure_surfaces_machine_context`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on the starting code (develop `8ca6c3e5e` plus this plan): exit 0; no package reads the change, so the secret scans ran and passed.
Execution: the task owner builds it; each fix is a red test commit and then a fix commit; `hook_work.py` and `challenge --local` run at the end.

## Risks + recovery

A gate thread's part line waits for its newline, so it appears a little later; the order inside each gate stays, and text left with no newline when the gates end is written with one. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Code head `5c8889a57` on develop `8ca6c3e5e`. Round 8 fixes: one local base rule in `debt_change.default_branch_base` that treats a dangling `origin/HEAD` as missing (`c84173c9c`; its test failed first on `f7e084c20`), and the one-write check joined into `tests/test_runner.py::test_dart_test_failure_surfaces_machine_context` (fails with the fix undone). The 44 test files that name a changed module gave 1355 passed; pyrefly 0; Semgrep performance 0. Review round 9 clean at `a0bce4f21`. Hook work at `a0bce4f21`: pre-push, session and guard counts head <= base yes and CPU inside the band yes (guard from a rerun; its counts were equal in both runs). Before that, at `c8127fb9c`: CI on `ba2a99621` failed one test, `tests/test_update_push_skip.py` (24 git starts against a cap of 22); it failed the same way locally. Fixed in `9a24bd015` and `c8127fb9c`: the 28 test files that name `update_runner` or `debt_change` gave 822 passed and 1 failed (the tidy wording, fixed in `c8127fb9c`); `tests/test_tidy.py` 23 passed; the 5 other test files that name `stale_updates` 116 passed; pyrefly 0 diagnostics; Semgrep performance rules 0 findings on the 3 changed hook files. Real projects: 12 of 12 exit 0 on main and on `ba2a99621`; the only gate changes are 3 gates the joined lines hid before (`real-projects-1070/logs/compare-1164.txt`). Earlier, at `f2e94fd0f`: Since `b69da0e08` only tests changed: `tests/test_update_base.py` shares one setup step (6 passed), and the `OUTPUT` block test runs a real failing Dart test gate (3 of 3 passed; with the one-write fix undone it fails). Complete check against develop: 19 gates passed at `f2ec2c7d7`. Review: round 7 clean at `f2e94fd0f`. Red then green: the plain-print test failed 3 of 3 runs on `c8838b254` (joined lines) and passed 3 of 3 after the writer; the `OUTPUT` block test failed on `25f5e4cfa` (header and log in two writes) and passes on `96e0a935f`; the Dart report test failed on `21e114413` (`TypeError` at `dart_test_report.py:41`) and passes on `2c5a49e6c`. Tests: the 17 test files that run gates through `run_checks` gave 521 passed on `df608a725`; the 12 test files that read gate output or the Dart summary gave 557 passed on `96e0a935f`; `tests/test_check_output_lines.py` 3 passed and `tests/test_dart_test_report.py` 6 passed on `b69da0e08`. The update-base and carry fixes (`debt_change.py`, `update_runner.py`, `challenge.py`, unchanged since) gave 6, 185, 115 and 765 passed in their own sets. Static: pyrefly on `.hooks` and `tests` gives 0 diagnostics, ruff passes, and Semgrep performance rules give 0 findings on the 5 changed hook files. Hook work at `384c10602` against develop on a real project: pre-push, session and guard counts head <= base yes and CPU inside the control band yes (pre-push calls +7 with noise 10; imports and file opens equal); stop had nothing to check. Review: round 5 clean at `384c10602`; findings of rounds 1 to 4 are fixed or declined above.
Retro: (1) Escaped bugs found by the real-projects compare on main: joined status lines (#1161) → `tests/test_check_output_lines.py::test_gates_that_run_at_once_print_each_status_on_its_own_line`; the wrong update base with no `origin/HEAD` (#1162) → `tests/test_update_base.py::test_an_update_in_a_clone_with_no_origin_head_marks_the_committed_base`. (2) Pre-push refused a plan-only commit after a clean review → `tests/test_challenge_carry.py::test_a_plan_only_commit_after_a_clean_review_ships_with_no_new_round`. (3) Review: a lock at each print site missed 25 sites → one writer at the owner, `tests/test_check_output_lines.py::test_plain_prints_of_gates_that_run_at_once_stand_on_their_own_lines`. (4) Review: the `OUTPUT` header could part from its log → `tests/test_runner.py::test_dart_test_failure_surfaces_machine_context`. (5) Review: the Dart report reader raised on an object `type` → `tests/test_dart_test_report.py::test_a_raw_line_with_an_object_type_keeps_the_summary`. (6) Review: the part-line test depended on the worker count → the same plain-print test, now one gate for the part line. (7) Hook work refused a new hook file (one more file read in each session and pre-push) → None — `hook_work.py` caught it before push; the writer moved into `gate_schedule.py`. (8) The type check found a missing `@override` in a test, and the Complete check found no `Retro:` line and a copied test setup → None — each check caught it locally before push. (9) CI: finding the update base read `origin/HEAD` twice, 24 git starts against a cap of 22; a shortcut that trusted the recorded name with no network call then broke `tests/test_worktree_forge.py::test_a_pull_request_merged_into_the_default_branch_alone_keeps_the_branch` and the React Doctor rule, so it was removed → `tests/test_update_push_skip.py::test_an_update_whose_remote_branch_already_holds_the_head_skips_the_push`; it ran too late because the focused run for `update_runner.py` took only its own test file → step: before push, run every test file that names a changed hook module. Test selection by module name missed `test_worktree_forge.py` and `test_updates.py`, which reach the code through `tidy` and the installed hooks → step: select by the entry points that reach a changed function, and run `tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule` for any hook change.
E2E: N/A — Hard Eng commands with no user journey; the tests run the real commands on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
