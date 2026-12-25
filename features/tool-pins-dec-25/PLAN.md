# Tool pins: move Biome, Deno and Supabase CLI, and repair four tests that fail on macOS

Status: Complete

## Outcome + scope

The daily `tool-pins` check passes again: Biome moves to 2.6.12, Deno to 2.9.10 and Supabase CLI to 3.8.0. The env-config reference names the new Supabase version that setup writes. The focused tests of the move found four tests that fail on macOS and pass in CI on Linux; all four now pass on macOS. One is a real fault: the capture check refused a carry on a Mac when about 1,000 or more changed names went into one search pattern. The other three made file names that a macOS disk cannot hold. Non-goals: the `mcp-server-appwrite` and Semgrep holds, which are unchanged; a macOS test job in CI.
Journeys: N/A — no user-facing journey; tool versions in a check, one reference line, one search form in the capture check and three test setups.

## Sources + coverage

Sources: N/A — the failing scheduled `tool-pins` job on `main` is the only source (run 51730960461 of 25 Dec, read in full; five rows); no issue and no brief. The four macOS test faults came from this task's own focused test run; Baseline holds that evidence.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`); `.hooks/tool_pins.py` (`TOOL_HOLDS`); `.agents/skills/he/references/env-config.md` (the Supabase version that setup writes); `.hooks/capture_fresh.py` (`matching_lines`, `named_in`: which files app code names); `tests/test_capture_carry.py`, `tests/test_guarded_retry.py` and `tests/test_plan_order_repairs.py` (the three test setups).
Same cause: the macOS regex library refuses an extended pattern line over 65,536 bytes (measured with git 2.56.1 and Apple Git-157: 65,536 passes, 65,537 fails; the length counts, not the number of words). `named_in` put every changed name into one pattern, so the search failed and the capture check refused the carry. Earlier fix of this cause: 084e4cf2db (#1517) sent the pattern through standard input "so a long one fits"; that helped with the command line limit and had no effect on the pattern limit. Other places: `.hooks` holds 12 `git grep` calls; only `named_in` builds a pattern from a list with no size limit, and the others use fixed patterns.
Single source: each version has one owner, `TOOL_VERSIONS`. A search for `2.6.11`, `2.9.9` and `3.7.0` found no workflow line. The env-config line is prose that names the version; it moves by hand, as in the Supabase 3.7.0 move. Old plans and recorded test inputs keep the old text, because they are past records. The 65,536-byte limit appears only in the regression test's git shim, as the measured fact about git on macOS; the code holds no copy, because plain-text words have no limit.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a failed scheduled job on `main` is repaired on the day it is seen.
Decision: the three pins move by Edit in `TOOL_VERSIONS`, one commit each, because no workflow line holds them.
Decision: Biome 2.6.12 needs no config change. Its notes list 48 changes: new nursery rules, which stay off because Hard Eng turns on one nursery rule by name (`--only=nursery/noUnsafeTypeAssertion`), and fixes of false reports and formatting, mostly in Svelte, Astro, Vue and SCSS files. The check prepared Biome 2.6.12, and its two Biome gates (`shipped-format`, `shipped-focused-tests`) passed on this repository.
Decision: Deno 2.9.10 needs no caller change. Its nine notes change `deno publish`, `deno pack` and runtime faults; Hard Eng runs `deno install`, `fmt`, `lint`, `check` and `audit`.
Decision: Supabase CLI 3.8.0 needs no caller change. The local stack script that setup writes runs `supabase stop --project-id … --no-backup`, `supabase start -x …`, `supabase migration up` and `supabase status -o json`. The 3.8.0 help still lists each of those flags, the release notes change none of them, and `-o` warnings now go to stderr, so the JSON on stdout stays clean.
Decision: `named_in` sends its words to `git grep -F` as plain text, one on each line, and keeps its own check of each word's edges in Python, so the found files stay the same. `matching_lines` keeps the extended form for the short Markdown glob pattern. Timed on this repository: 2,500 words took 0.44 s as plain text, 53.0 s as three packed patterns and 96.5 s as one pattern per word; 20 words took 0.19 s, 0.29 s and 0.61 s.
Decision: the three test setups hold the names in Git only. A non-UTF-8 name goes into a commit or the index with `update-index --cacheinfo` and `--skip-worktree`, as `tests/test_dated_proof.py` already does. The base commit holds both letter cases of a commit-ID name through the index. The tests run the same steps on every system.
Decision: the regression test puts a git shim first on PATH that refuses a pattern line over 65,536 bytes, as git on macOS does, so the Linux CI run fails without the fix. The test shards run on Linux, which is why all four faults passed CI on 23 Dec. A macOS test job is extra infrastructure and is not built.

## Acceptance + steps

- [x] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` prints `No pinned tool or action trails its newest stable release without a hold (36 checked)` and exits 0.
- [x] Logic: the local stack script that setup writes names the pinned Supabase version → `tests/test_local_stack_pins.py::test_a_new_start_script_runs_the_mise_pin_of_the_backend_cli` and `tests/test_local_stack_setup.py::test_setup_writes_a_supabase_start_script_that_the_check_accepts` pass with `supabase@3.8.0`.
- [x] Regression: a word list past the 64 KiB pattern limit of git on macOS keeps a capture carry → `tests/test_capture_search_limit.py::test_a_word_list_past_the_macos_pattern_limit_keeps_the_carry` fails on develop 17995035a4 and passes after the fix in `.hooks/capture_fresh.py`.
- [x] Logic: a non-UTF-8 file name breaks no carry on a disk that refuses such names → `tests/test_capture_carry.py::test_a_file_name_that_is_no_utf8_text_breaks_no_carry` passes on macOS and fails when `commit_hashes` reads without `surrogateescape`.
- [x] Logic: a non-UTF-8 plan path refuses a production run on a disk that refuses such names → `tests/test_guarded_retry.py::test_a_plan_path_that_is_not_utf8_refuses_a_production_run` passes on macOS and fails when `production_refusal` drops its UnicodeDecodeError branch.
- [x] Logic: a commit ID on a Regression row is no file on a disk that folds letter case → `tests/test_plan_order_repairs.py::test_a_commit_id_on_a_regression_row_is_no_file` passes in all three forms on macOS, and its on-disk and deleted forms fail when `full_ordered_rows` skips the `repo_file` lookup.

## Baseline + execution

Result: Passed
Evidence: develop 17995035a4 passed CI (Hard Eng run 51734646295, Canary run 51734646323). On that commit `python3 .hooks/hard-eng.py tool-pins` exits 1 with the three rows; the scheduled job on `main` failed the same way (run 51730960461). The focused test run of the pin move on this Mac (150 files that read the pins) gave 7,092 passed and 4 failed. The same four fail on develop 17995035a4: the 2,500-name carry test, two tests that write a non-UTF-8 name (`Illegal byte sequence`), and the deleted form of the commit-ID test (`pathspec '3A9B1C2' did not match`). Probes: this disk refuses a non-UTF-8 name and folds letter case.
Execution: one session, branch `fix/tool-pins-20261225` from `origin/develop`; one commit per pin, this plan, the failing regression test, the capture fix, then one commit per test setup.

## Risks + recovery

- A moved tool may change results in installed projects. All three are patch or minor releases; Biome 2.6.12 changes some lint and format results in Svelte, Astro, Vue and SCSS files. Recovery: for a broken release, a dated hold in `TOOL_HOLDS`, or a revert of the pin commit.
- The plain-text search returns every line that holds a word, also inside a longer word. `named_in` checks each word's edges again, as before, so the found files stay the same. Recovery: revert the fix commit.

## ux_reference

N/A — no screen; the change is tool versions, one reference line, one search form and three test setups.

## Verification

Result: Passed
Evidence: macOS, Python 3.15, git 2.56.1. `tool-pins` on the branch (with a GitHub token) exits 0, 36 checked, Semgrep and `mcp-server-appwrite` held. The new tools run here: `bun x supabase@3.8.0 --version` printed 3.8.0, `bun x @biomejs/biome@2.6.12 --version` printed 2.6.12, and mise installed Deno 2.9.10, which printed its version. The 150 test files that read the pins: 7,092 passed and the 4 macOS faults failed; the same 4 fail on develop 17995035a4. Capture fix: old and new `named_in` gave the same result on 36 inputs from this repository's file names (1 to 400 words each, 1,054 named files), each input under the old size limit. The regression test fails on the commit before the fix and passes after it. Each of the three test setups fails when the code it guards is taken out (`surrogateescape` in `commit_hashes`, the UnicodeDecodeError branch of `production_refusal`, the `repo_file` lookup of `full_ordered_rows`) and passes with it back. The 44 test files of the capture check, the guarded checks, the plan order checks, the local stack pins and the pin table: 2,086 passed; the regression test file: 1 passed. `hot-paths .hooks/capture_fresh.py`: 0 findings. Hook measure (`hook_work.py` against develop 17995035a4, on heads with the final hook code): on an installed project, session, guard and guard-sibling read counts head <= base: yes, and stop and pre-push gave no verdict, because that project's head equals its base branch; on the standard case, stop and pre-push read counts head <= base: yes. `check --base origin/develop` before the fixes: 20 gates passed, and the plan was the only fault. Independent review: clean in both rounds (agy, on the pin move and then on the macOS repairs); the Codex reviewer stopped after 5 to 8 s in each round.
E2E: N/A — no user journey; the real tool runs of the full check cover the change.
Real service: N/A — no outside service called but the public release lists that the pin check reads.
AI calls: N/A — no AI call.
Retro: (1) Three tool pins trailed their newest releases → None — an upstream release; the daily job moves pins. (2) The first check and two review starts stopped on the plan: no plan for the reference line, then an acceptance line without test names → None — `check` caught both locally, before any push. (3) Four tests failed on macOS and passed CI, because the test shards run on Linux → `tests/test_capture_search_limit.py::test_a_word_list_past_the_macos_pattern_limit_keeps_the_carry` gives the macOS pattern limit to every system; the three setups now hold their names in Git only, so they run the same steps everywhere. (4) The types gate refused the new test's argument type → None — the static check caught it before push. (5) The plan named the test run as a second source, so the check asked for a second reader → None — the run is this task's own evidence and now sits in Baseline.

Delivery target: Merge
Delivery: Pending — required remote proof.
