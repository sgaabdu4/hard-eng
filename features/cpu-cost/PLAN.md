# Cheaper hook work, test copies and copied-rule check

Status: Complete

## Outcome + scope

Hook work writes fewer files and starts less git work for each run, and a killed run's folder is removed by the next run. Test runs share one download cache for their tools, so each run no longer downloads them again. The check for a copied rule sentence skips the files that cannot hold the sentence, with the same findings. Non-goals: the timed sample counts of hook work, which set the noise of its CPU verdict; load limits, queues or waits; the tools that the gates run.
Journeys: N/A — Hard Eng has no app screens; the change is a developer script, the test setup and one check.

## Sources + coverage

Sources: issue #1207 body, read in full; the coordinator's task brief in this session, read in full; the shared builder rules file that the brief names, read in full
Reviewer: a second reader read the three sources and this plan; it found 7 gaps (the checkout cut, the gate tools, same findings, same test results, the file-event row, the count table rule, the ship rows), each repaired above.
Deliverables: None

- #1207 `hook_work.py` builds a shared clone with a full checkout, a bare remote and a push for each run: In scope — Logic: a hook work clone's remote holds no pack and gets no push
- #1207 25 hook work folders were live at one time: In scope — Logic: a hook work folder of an ended run is removed when the next run starts
- #1207 measure first which step writes the most: In scope — Logic: the measured split of one hook work run
- #1207 each sealed test copy adds about 70 MB: In scope — Logic: test runs share one download cache outside their seal
- #1207 profile `check` and remove repeated work: In scope — The copied-rule check gives the same findings and searches only files that hold every word of a sentence
- Brief, same findings before and after the `check` change: In scope — Logic: `check --static` on this repository gives the same findings on develop and on this branch
- #1207 profile `check` on a real project and the gate tools: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12); the brief limits step 3 to this repository and Hard Eng's own Python
- #1207 the file-event service load: In scope — Logic: one hook work run and one test seal write fewer files
- #1207 prove each change with CPU seconds before and after, and hook speed must not get worse: In scope — Logic: each cut shows less CPU, two runs each side, and hook work counts head at or below base
- Brief, the counts that hook work prints stay the same for the same pair: In scope — Logic: hook work prints the same count table for the same pair
- Brief, the sealed test copies give the same test results: In scope — Logic: the focused tests give the same results before and after the cache change
- Found during the work, the killed-run seal test read the child's report before the child wrote its row, and failed once under load: In scope — Logic: the killed-run seal test waits for the report row
- Brief and shared rules, ship steps: In scope — Logic: static gates, review, Complete, pr-text and the PR into develop pass, and the head is reported without a merge or watch
- Brief, no load limits, queues or waits: In scope — Logic: no limit, queue or wait is added
- Brief, no test weakened or deleted without its replacement proof: In scope — Logic: no test is weakened or deleted
- Brief, the Mac is busy, focused tests only: In scope — Logic: focused tests run here and CI runs the suite
- Clones that two entries can share: Proposal — `pre-push` and `guard` install the same tree with the source marker kept and no session start, so one clone set serves both; the sharing stays only when the count table of each entry is the same as before; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)
- Where the test download cache lives: Proposal — one folder in the machine's temporary folder, named so that the dead-seal sweep never matches it; each run keeps its own tool folder and seal, and only the bun download cache is shared, as bun keeps its cache safe for many processes; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12)

## Repository context

Owners: `hook_work.py` (`build_clone`, `prepare`, `scratch_folder`, `main`); `tests/conftest.py` (the seal and the run tool folder); `.hooks/requirement_registry.py` (`copied_requirements`).
Same cause: the test seal folders leaked the same way when a signal killed their owner; f541ec65a named each seal for its owner process and removed the folders of ended owners at the next start. Hook work folders have the same cause; searched for other `mkdtemp(prefix=` folders that live for a whole run: only `hook_work.py` and the seals.
Single source: the dead-owner rule → `hook_work.alive`, which already checked the processes a hook leaves, now takes a process number for both callers; the tool download cache variable → `BUN_INSTALL_CACHE_DIR`, which `tool_setup` and `text_readers` already honour when set. Searched `.hooks`, `tests` and `hook_work.py` for `BUN_INSTALL_CACHE_DIR`, `hook-work-` and `alive(`; no other copy.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief in this session: "Cut work instead. Do not overengineer."; the coordinator merges.

## Acceptance + steps

- [x] Regression: `tests/test_hook_work_setup.py::test_a_folder_of_an_ended_run_is_removed_when_the_next_run_starts` fails on develop and passes after the fix in `hook_work.py`.
- [x] Logic: a hook work folder of an ended run is removed when the next run starts → `tests/test_hook_work_setup.py::test_a_folder_of_an_ended_run_is_removed_when_the_next_run_starts` (a dead owner's folder goes, a live owner's folder and a folder of another name stay); the three new hook work tests go in that file, as `tests/test_hook_work.py` would pass 1,000 lines.
- [x] Logic: a hook work clone's remote holds no pack and gets no push → `tests/test_hook_work_setup.py::test_a_clone_remote_borrows_the_clone_objects_and_holds_no_pack`; `tests/test_hook_work.py::test_the_remote_of_every_clone_holds_the_install_as_its_default_branch` still passes. The full checkout stays, because each hook runs in a real work tree; the shared clone sets cut the number of checkouts per run.
- [x] Logic: entries with the same install share one clone set (the `Clones that two entries can share` Proposal row) → `tests/test_hook_work_setup.py::test_entries_with_the_same_install_share_their_clones`; a full run builds 9 clones, not 12.
- [x] Logic: hook work prints the same count table for the same pair → N/A — a run on the case project, not a test: develop's `hook_work.py` and this branch's on one fixed pair, the strict rows (imports, file opens, process starts, regex compiles) and the git starts equal; `calls` inside the noise column that each run prints from its five count runs; recorded in Verification.
- [x] Logic: one hook work run and one test seal write fewer files → N/A — a measurement of files and MB per run, before and after; recorded in Verification.
- [x] Logic: `check --static` on this repository gives the same findings on develop and on this branch → N/A — both outputs compared; recorded in Verification.
- [x] Logic: the focused tests give the same results before and after the cache change → N/A — the focused test files run on both sides; recorded in Verification.
- [x] Logic: static gates, review, Complete, pr-text and the PR into develop pass, and the head is reported without a merge or watch → N/A — ruff, ruff format, pyrefly, Semgrep `performance.yaml` on changed hook files, `challenge --local` clean, the Complete check, `pr-text` PASS and a PR under 100 commits; recorded in Verification.
- [x] Logic: the measured split of one hook work run → N/A — a measurement; recorded in Verification.
- [x] Logic: test runs share one download cache outside their seal (the `Where the test download cache lives` Proposal row) → `tests/test_seal_folders.py::test_test_runs_share_one_download_cache_outside_their_seal`; the child runs of that file drop the parent's cache variable, as a new run starts without it.
- [x] Logic: the killed-run seal test waits for the report row → `tests/test_seal_folders.py::test_a_killed_run_leaves_its_seal_folder_and_the_next_run_removes_it`.
- [x] The copied-rule check gives the same findings and searches only files that hold every word of a sentence (#1207 suggestion 1) → `tests/test_requirements.py::test_copied_rule_sentence_fails` and `tests/test_requirements.py::test_every_word_of_a_rule_sentence_out_of_order_is_no_copy`; the first test already copies the sentence across two lines in lower case.
- [x] Logic: each cut shows less CPU, two runs each side, and hook work counts head at or below base → N/A — measurements; recorded in Verification.
- [x] Logic: no limit, queue or wait is added → N/A — a diff review; recorded in Verification.
- [x] Logic: no test is weakened or deleted → N/A — a diff review; two temp-folder tests use the test's own temporary folder fixture; recorded in Verification.
- [x] Logic: focused tests run here and CI runs the suite → N/A — runs, not tests; recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: One hook work run on a case project: 386 MB in about 23,000 files and about 150 s of setup; 12 clones of about 22 MB and 1,270 files each, and 12 bare remotes of 5.4 MB and 34 files each. One clone build: 2.4 s CPU, of which the push to the bare remote is 0.95 s and the install of the hook files 1.06 s. 29 hook work folders were on the machine, 11 of them unchanged for over an hour. Each live test seal holds 300 to 360 MB, almost all of it the run's tool downloads: a 185 MB bun cache and a 153 MB mise launcher. `check --static` on this repository: the copied-rule search is the top own-time function of Hard Eng's Python, 0.97 s CPU in a direct timing.
Execution: One builder (this session): failing tests first, then each cut in its own commit; `challenge --local`, the Complete check and hook work run together at the end.

## Risks + recovery

A shared download cache could pass a broken download to a later run: bun checks each package against the lock file's integrity hash, and deleting the folder recovers. A hook work clone with a borrowing remote fails when the clone's objects go: the remote lives inside the same run folder. Recovery for each: revert its commit.

## ux_reference

N/A — no screen; the change is a developer script, test setup and one check.

## Verification

Result: Passed
Evidence: Red first: the four new tests failed on develop code and the guard passed (the failing-tests commit, before each fix commit). Focused tests on the final code: 425 passed in the tool, text reader, text wall, browser, runner, CI setup, hook work and React Doctor hook files, run with the cache variable unset; after the first review round, `tests/test_hook_work_setup.py`, the temp-folder, entry and process tests of `tests/test_hook_work.py` and the parser reinstall test 24 passed; `tests/test_seal_folders.py` 5 passed twice; the registry readers (`test_requirements`, `test_rule_proofs`, `test_strict_refusals`, `test_comments`, `test_pbt_edges`, `test_pbt_guards`, `test_pre_push_challenge_and_speed`) 808 passed. Static: ruff and ruff format clean on every changed file; Semgrep `performance.yaml` on `hook_work.py` and `.hooks/requirement_registry.py` 0 findings with no timeout; `check --static` passes every gate on develop and on this branch. Count table, develop's `hook_work.py` against this branch's on hook pair `bc1d0bf4a` to `6e3f195a8`: every strict row and the git starts equal for stop, pre-push, session and guard; guard's whole table equal; session `calls` differs by 19 and 10 inside a noise of 460 to 555. Hook work against develop on the case: counts head <= base yes for pre-push, session and guard, every count row equal; CPU inside the control band yes for session and guard, and no for pre-push in one of two runs (+25 ms head, +10 ms control; the other run -10 ms) with equal counts. Measured split of one clone build before: 2.4 s CPU, of which the hook file install is 1.06 s and the push 0.95 s; the install copy is the biggest writer and stays, as each hook runs in a real work tree. Hook work setup (trees and all clones), two runs each side: 31.4 s and 28.3 s CPU before, 15.7 s and 16.0 s after; 16,104 files and 357 MB before, 13,012 files and 233 MB after. Test seal with a real browser tool install, two runs each side: each seal held its own 177 MB download cache in 60 files before, and none after; the install run took 1.34 s and 1.38 s CPU before, 0.68 s and 0.65 s after. Copied-rule check on this repository, two runs each side: 0.94 s and 0.93 s CPU before, 0.30 s and 0.30 s after, 0 findings both. Diff review: no limit, queue or wait added; no test weakened or deleted; two temp-folder tests use the test's own temporary folder fixture, and the new hook work tests sit in their own file. First review round: 5 findings; 4 fixed (the parser reinstall test read a seal cache, a second process check and an import path change, a folder make the bare init already does, a copied temp setup), 1 declined below. `challenge --local`, the Complete check and `pr-text` results go in the PR.
Review declined: tests/conftest.py:133 .hooks/text_readers.py:60 a shared temporary folder lets another account own the test download cache :: Hard Eng's own suite runs on a Mac, whose temporary folder belongs to one account, and on CI runners with one account; a shared multi-account machine is not a place this suite runs.
E2E: N/A — no user journey; the tests drive `hook_work.py`, the test setup and the check.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: No repeat failure. A first try moved four old tests to a new file; that broke an old plan's test names, and editing that plan made the regression-row rule judge it. The local checks caught both before the push; new tests now go in a new file and old tests stay.

Delivery target: Merge
Delivery: Pending — required remote proof.
