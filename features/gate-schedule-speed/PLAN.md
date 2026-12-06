# The gate scheduler books memory from measured peaks and reuses a twin compiler result

Status: Complete

## Outcome + scope

On Linux the scheduler books each heavy gate by its measured peak memory, not a flat 6 GiB. It also reports the strict TypeScript result for a project compiler check that repeats it, when the two compilers are byte-identical. No gate is skipped, sampled or weakened, and no hook gets slower. Non-goals: any change to the configured gate order, a queue, a load reading, a new CI cache step.

The speed gain is not proven. The replay numbers below rest on assumed peaks. The real gain needs one real Linux CI run that prints the peak table.

## Sources + coverage

Sources: N/A — the request is the only source
Deliverables: None

## Repository context

Owners: `.hooks/gate_schedule.py` (booking, admission), `.hooks/gate_times.py` (the per-checkout record file and its lock), `run_gate` and `run_gates` in `.hooks/gate_runner.py`, `run_in_group` in `.hooks/process_group.py`. New owners: `.hooks/gate_memory.py` (the `/proc` sampler and the booking rule) and `.hooks/compiler_twin.py` (the twin check). Two moves keep each file under 1000 lines: `.hooks/suite_filters.py` and `.hooks/dart_changed.py`.
Same cause: the booking was flat because nothing measured a gate. Searched `.hooks` for `BYTES_PER_SERIAL_GATE` and `serial_budget`: only `gate_schedule.py` and `hot_paths.py` (Semgrep job count) read them.
Single source: one record file (`hard-eng-gate-times.json` in the git common folder) keeps both the pass times and the peaks. The project-kept seed is `hard-eng.gate-peaks.json` beside `hard-eng.gates.json`, because the client CI runs on a throwaway machine reset to an empty checkout and loses any record kept inside `.git`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The owner asked for the fastest CI with no check weakened, in the brief for this task.
Decisions:

1. Measure with one `/proc` sampler thread that sums the resident size of every process in the gate's session (`run_in_group` starts a new session). It runs only on Linux, only while a booking gate runs, and costs one pass over `/proc` each second. `getrusage` is not used: it reports the largest single process, which under-books a tree.
2. Booking = recorded peak times 1.25 plus 256 MiB, at least 512 MiB. The peak is the larger of the project seed and the local record. The booking never exceeds the old flat share (6 GiB for a serial gate, jobs times 512 MiB for a scan) while the peak fits in it, and a peak above the flat share books the peak itself. A gate with no record books 6 GiB as before.
3. A seed that is too low is never silent: when a run measures a peak above the booking, the run prints the measured value and the file to update. A measured peak above the seed raises the booking at once through the local record.
4. A live check adds to the booking check: a measured gate starts only when it fits in the memory available now, less what the running measured gates still have to grow into. It never loosens the booking check.
5. The count cap from memory (`memory // 6 GiB`) stays for gates with no record. With memory known, the booking sum already limits them the same way, so the count cap uses CPU only.
6. The twin reuse runs only when the strict `tsc` gate has finished, both gates use the same flags and build no other config, and every file of the `typescript` package and the `@typescript/*` packages beside it is byte-identical. Any doubt means the copy runs. No gate moves.

## Acceptance + steps

- [x] A gate with no record books 6 GiB and a run with no records admits the same number of heavy gates as before → `tests/test_gate_memory.py::test_gates_with_no_record_run_as_many_at_once_as_the_old_budget_allowed`
- [x] A recorded peak books peak times 1.25 plus 256 MiB, never above the flat share while it fits → `tests/test_gate_memory.py::test_a_recorded_peak_books_the_peak_plus_a_margin_never_above_the_flat_share_while_it_fits`
- [x] The sampler sums the resident size of a whole process tree in one session → `tests/test_gate_memory.py::test_resident_size_sums_every_process_of_a_session_even_with_brackets_in_a_name`
- [x] A gate record takes the larger of the local peak and the project file → `tests/test_gate_memory.py::test_a_gate_peak_takes_the_larger_of_the_local_peak_and_the_project_file`
- [x] A measured gate waits when the memory available now is short → `tests/test_gate_memory.py::test_a_measured_gate_waits_when_memory_available_now_is_short`
- [x] The first gate starts when nothing runs, whatever its booking → `tests/test_gate_memory.py::test_the_first_gate_starts_when_nothing_runs_whatever_its_booking`
- [x] A run prints the table to save only when a peak is missing or low → `tests/test_gate_memory.py::test_a_run_prints_the_table_to_save_only_when_a_peak_is_missing_or_low`
- [x] A real gate run records its peak where the system can measure, and the next run books from it → `tests/test_gate_memory.py::test_a_real_gate_run_records_its_peak_where_the_system_can_measure_and_the_next_run_books_from_it`
- [x] Peaks book only where this system measures them → `tests/test_gate_memory.py::test_peaks_book_only_where_this_system_can_measure_them`
- [x] A replay with assumed peaks is shorter and the serial gates of each package start in the configured order → `tests/test_gate_replay.py::test_assumed_recorded_peaks_shorten_a_replayed_job_and_keep_each_package_order`
- [x] `run_gates` reuses the strict result only for a byte-identical compiler → `tests/test_compiler_twin.py::test_run_gates_reuses_the_strict_result_only_for_a_byte_identical_compiler`
- [x] A patched compiler of the same version does not match → `tests/test_compiler_twin.py::test_a_patched_compiler_of_the_same_version_does_not_match`
- [x] A project check after its finished twin reports the twin result without running → `tests/test_compiler_twin.py::test_a_project_check_after_its_finished_twin_reports_the_twin_result_without_running`
- [x] A project check configured before its twin keeps its place and runs → `tests/test_compiler_twin.py::test_a_project_check_configured_before_its_twin_keeps_its_place_and_runs`
- [x] Round 1 review fix, compiler twin: reuse is refused when `hard-eng.debt.json` holds an entry for either the types or the project types gate, or cannot be trusted; a reused failure is recorded in `FAILED_GATES` → `tests/test_compiler_twin.py::test_same_compiler_refuses_reuse_when_either_gate_has_debt_or_debt_is_invalid` + `tests/test_compiler_twin.py::test_run_gates_runs_project_types_through_debt_judge_when_project_types_has_stale_debt` + `tests/test_compiler_twin.py::test_run_gates_runs_project_types_through_debt_judge_when_types_passes_only_via_debt` + `tests/test_compiler_twin.py::test_run_gates_records_reused_failure_in_failed_gates`. Red on the base code: 7 failed, 17 passed. Green: 185 passed across `tests/test_compiler_twin.py`, `tests/test_debt.py`, `tests/test_gate_speed.py`, `tests/test_memory_budget.py` and `tests/test_gate_memory.py`

## Baseline + execution

Result: Passed
Evidence: on `fix/fast-and-hard-2` at 147951b98 the tests of `tests/test_memory_budget.py`, `tests/test_gate_limits.py` and `tests/test_ci_speed.py` passed before the first edit. The new test files fail on that code at import, because the new modules do not exist there. `tests/test_shards.py::test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact` fails on that code too (the venv has no `pytest-xdist`).
Execution: one builder; the two file moves first, then the replay test, the sampler and the booking, then the twin reuse, then the documents.

## Risks + recovery

- A peak sampled once a second can miss a short spike. The 1.25 factor, the 256 MiB headroom, the live check and the summed resident size (which counts shared pages twice) cover it.
- The real gain is unknown until a Linux CI run prints the peak table. If the real peaks are near the flat share, the change gives no gain and costs no time.
- Recovery: revert the commit; a record file with extra keys loads in the older code as the same pass times.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: 578 focused tests pass on macOS, with the new test files and every test that reads the changed modules and documents; one test fails on the base code too (no `pytest-xdist`). The replay of a logged CI job (modelled on its gates of 8 seconds or more, 8 CPUs, 14 GiB) uses assumed peaks, so the numbers are assumptions and not a measured gain. Median wall time over 5 runs: 557 s with no record; 415 s, 419 s and 416 s with assumed peaks of 1, 2 and 3 GiB; 558 s with 4 GiB and 559 s with 6 GiB. A real Linux container run of the sampler measured 267 MiB for a process tree that holds 250 MiB, and a real two-run test there recorded a peak, printed the table to save and booked from the record on the second run. Import time of `gate_schedule` and `gate_runner` against `fix/fast-and-hard-2`, 40 interleaved runs each: 43.3 ms against 43.5 ms, and 78.4 ms against 78.3 ms (median). The twin reuse was compared with the real compiler on 8 inputs for each of 3 compiler pairs: where the code says the same, all 8 outputs agree; a different version and a patched copy are refused. The static gates and `hot-paths` on the touched hooks pass.
E2E: N/A — no journey of an app is changed; the proof is the replay and the real compiler comparison.
Real service: N/A — no outside service is called.
Retro: N/A — no failure repeated; a fault found on the base branch is not part of this change.
Not checked: the real gain on a hosted Linux runner (needs one CI run that prints the peak table); the full suite, security and performance gates (left to CI); the judge cases that no run read (see the judge lines below); commands that a gate starts from helper threads are not measured; an install-side-by-side change (not built: the Dart install takes 0.165 s).
Round 1 fix, compiler twin: `gate_runner` import time against the commit before the fix (compiled, 35 runs, 2 rounds, medians): 66.14 against 65.02 ms (-1.12 ms) and 65.94 against 66.03 ms (+0.10 ms), so no added time. Static gates passed, `hot-paths` found 0 and Semgrep performance rules found 0 on `.hooks/compiler_twin.py`, `.hooks/gate_schedule.py` and `.hooks/gate_runner.py`.
Rule text judge runs: `he/references/efficiency.md` (the gate memory booking) was read by delivery-promotion and design-research-established-app with Codex gpt-6-astra (delivery-promotion PASS); no Claude run read it, and no run read the `gates.md` Parallelism row. Not checked: Claude on `efficiency.md`, any run on `gates.md`, and the 18 cases not run (planning-only, builder-target, hosted-greenfield, source-coverage, continue-approved, outside-service, routes-to-plan, routes-to-review, routes-to-ship, routes-to-research, routes-to-security, repeat-failure, escaped-bug, repeated-block, routine-ui-edit-skips-research, doc-audit-sealed-copy, pr-text-first, browser-proof). Six fresh Reader passes covered `efficiency.md` and `gates.md`; every quoted sentence was reworded, except that the `"writes"` place is implied, not stated, because the `gates.md` row is within one character of the 36,000-byte Codex limit.

Review declined: features/next-wave/PLAN.md:114 features/gate-schedule-speed/PLAN.md:76 features/rule-batch/PLAN.md:65 features/design-consistency/PLAN.md:209 features/review-tokens/PLAN.md:64 no judge run read part of the changed rule text :: no judge run read the gates.md Parallelism row, craft.md, new-design.md, the DESIGN.md template or challenge.md, and no case prompt or rubric in tests/agent_checks.py names them (18 of 22 cases not run); review-only, design-research-established-app and delivery-promotion ran with Claude claude-opus-5-5 and Codex gpt-6-astra and read review.md, ux.md, design-research.md, plan-checks.md, checks.md, workflow.md and (Codex) efficiency.md and integrations.md; design-research-established-app now passes with both clients at the head after the label rule fix, where Codex failed three times before it, once on develop; six Reader passes covered the design and gate memory text; the gap is recorded as Not checked in Verification.

Delivery target: Merge
Delivery: Pending — the builder does not push; the coordinator ships it.
