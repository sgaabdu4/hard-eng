# Check output keeps one status per line, an update finds its base with no origin/HEAD, and a plan-only commit keeps its review

Status: Ready

## Outcome + scope

Three fixes. (1) Gates that run at the same time never join their `CHECK`, `PASS`, `FAIL`, `COVERED` or `BLOCKED` lines on one line, so an agent or a log compare that reads one status per line sees every gate (#1161). (2) An update in a clone with no `origin/HEAD` reads the remote's default branch once, fetches it and records it as `origin/HEAD`, as `git clone` does, so the update base and the debt mark of a project that ships into another branch than the default name that branch; before, both took the default branch's name (#1162). (3) Pre-push and `ship` apply the same carry of a clean review across plan or docs commits that `challenge` applies, with no model call, so a plan-only commit after a clean round needs no extra `challenge` run (a false stop counted on 11 Dec). Non-goals: the text of any status line; other output that a gate's own command writes; the plan step, which stays free of network calls.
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
- [x] A gate whose output ends with no newline still leaves the next status on its own line → `tests/test_check_output_lines.py::test_gates_that_run_at_once_print_each_status_on_its_own_line`
- [x] A repository with no stored review refuses a big push with no carry search → `tests/test_challenge_carry.py::test_a_repository_with_no_review_record_refuses_with_no_carry_search`
- [x] Any line that gates running at the same time print stands on its own line, and text with no newline is kept → `tests/test_check_output_lines.py::test_plain_prints_of_gates_that_run_at_once_stand_on_their_own_lines`
- [x] A Dart report with a raw JSON line whose `type` or `result` is an object still gives the failing test's summary → `tests/test_dart_test_report.py::test_a_raw_line_with_an_object_type_keeps_the_summary`
- [x] A gate's `OUTPUT` header, its log and its Dart test summary reach the terminal in one write, so another gate's `CHECK` line cannot cut the Stop hook's failure summary → `tests/test_check_output_lines.py::test_a_gate_output_block_reaches_the_terminal_in_one_write`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on the starting code (develop `8ca6c3e5e` plus this plan): exit 0; no package reads the change, so the secret scans ran and passed.
Execution: the task owner builds it; each fix is a red test commit and then a fix commit; `hook_work.py` and `challenge --local` run at the end.

## Risks + recovery

A gate thread's part line waits for its newline, so it appears a little later; the order inside each gate stays, and text left with no newline when the gates end is written with one. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — Hard Eng commands with no user journey; the tests run the real commands on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
