# Never send a reviewer more than it reads

Status: Complete
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #937
Follow-up: None — the cause, a silent cut that lets a reviewer answer on part of the prompt, is fixed at its one owner; the same-cause search found no other place; the cutting fake is the prevention. Fitting large looks on agy is a separate improvement, issue #951.

## Outcome + scope

agy 1.5.25 keeps the first 191,586 bytes of a message and drops the rest, so a big closing `look` reached the model without its recheck list and could not finish (#937). Now `look` and `challenge` never send a reviewer more than it reads: such a reviewer counts as one that could not run, with the prompt and limit sizes, and the next reviewer takes the review. Non-goals: making a big look fit agy (issue #951); the "0 removed" count failure (Later).
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #937, read in full; the model run table (raw run results and probe replies), read in full; the task owner's round 2 brief for #937, read in full; the task owner's round 3 decisions, read in full
Reviewer: a second reader (a separate agent) read only the three sources and this plan, in two rounds. Round 1: 7 source items with no row, 3 rows with a wrong status, 10 unsourced or contradicted claims, 0 private names. Fixed: rows for the answer contents, the release, the reviewer order, the file route and the brief items; suggestion 2 as a Proposal; the stdin, argument and file read claims; the margin wording; the tool version and fixture rows in the run table. Round 2: 8, 3, 7 and 0. Fixed: rows for each brief item, the release row as a Proposal, the first-look case, the one-owner proof, the timing line, the probe routes and the argument limit wording. Declined: the long before answer (48,356 characters: an answer length, no effect on the result); claims from this plan's own tests, timings and code reading, which no source can state; a source for each checked number that the tests and logs hold.
Deliverables: None

- #937 a closing look with earlier findings on agy writes no Recheck line, though each answer has the rule lines, an Image line per image and the VERDICT line, and the record's `rechecks` is `[]`: In scope — A prompt over agy's limit is never sent to agy; look moves to the next reviewer, or ends not done with the prompt and limit sizes
- #937 revision, release `ee6cb0de4` on `main`: Proposal — reproduced on develop `eb12abff0` instead (Real agy runs on a 63-image fixture with a 12,000-byte design document and 9 earlier findings); the cut is in agy, not in that release; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #937 while Codex is over its quota, `--host claude` tries Codex, then agy, and nothing can finish the look (look then tries a fresh claude session, `look_reviewer.reviewer_attempts`; agy answered the cut prompt, so that step never came): In scope — A prompt over agy's limit is never sent to agy; look moves to the next reviewer, or ends not done with the prompt and limit sizes
- #937 cause, the answer form only at the start of a long prompt: Proposal — not the cause: agy cuts the message, and under the cut the old prompt wrote all 9 Recheck lines (Verification); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #937 suggestion 1, end the prompt with the exact answer form: Proposal — not built: on the fixture over the cut the end block also wrote 0 Recheck lines, since agy never got it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #937 suggestion 2, prove it with a real agy run on a fixture with a long measured block and earlier findings, no Recheck lines on the old prompt and all of them on the new one: Proposal — the guard changes no prompt, so the proof is: the old code sends the over-limit fixture and gets 0 Recheck lines; the new code does not start agy on it; the new code sends an under-limit fixture whole and gets all 9 (Real agy runs on a 63-image fixture with a 12,000-byte design document and 9 earlier findings); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Run table, agy reads a file in the work folder whole, at most 46,080 bytes per read call: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); one way to fit a big look, in issue #951
- Task owner's brief, an over-limit first look with no earlier findings is sent and can come back clean: In scope — A prompt over agy's limit is never sent to agy; look moves to the next reviewer, or ends not done with the prompt and limit sizes
- Task owner's brief, replace the test that says the whole prompt reaches agy, with a fake that cuts at the real limit: In scope — agy gets a prompt over the argument limit whole, and never one it would cut
- Task owner's brief, fact 2, whether the cut follows the route: In scope — Real agy runs on a 63-image fixture with a 12,000-byte design document and 9 earlier findings
- Task owner's brief, facts 1 and 3, the section sizes and the measured rows the answer needs: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); issue #951 holds them
- Task owner's brief, look and challenge prompt building no slower: In scope — Logic: the size check adds no prompt building time
- Task owner's round 3 decisions, a test for the refusal path through dispute or critique: In scope — A dispute that agy cannot read is never sent to it, and its error gives every reviewer's reason
- Task owner's brief, one owner for reviewer input limits that challenge and look both read: In scope — Challenge never sends a reviewer more than it reads, and moves to the next reviewer
- #937 a big closing look that agy can finish: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); issue #951
- #937 one run ended "No clutter is a Fail, but its own count says 0 removed": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); a separate cause: the count form sits in the opening text of the prompt (the first 9,708 bytes of the 208,544-byte fixture prompt, whose measured values took 196,012), which agy keeps, so the cut does not explain it; not reproduced

## Repository context

Owners: `.hooks/models.py` (`INPUT_BYTES` and `too_long`, beside `cli_flags`, the facts of each reviewer binary); `.hooks/look_reviewer.py` (`run_reviewer`, the one place where look, dispute and critique start a reviewer); `.hooks/challenge.py` (`review` and `unavailable`; the task owner's brief asks that challenge reads the same owner).
Same cause: the places that send a reviewer a long prompt are look, dispute and critique (all through `look_reviewer.run_reviewer`) and challenge; this hotfix guards both. `release_canary.py` sends agy one short fixed task. Fitting a big look on agy is a separate improvement, issue #951.
Single source: The limit is `models.INPUT_BYTES`; `challenge_bundle.PROMPT_LIMIT_BYTES` (118,000) is challenge's own budget under Linux's 131,072-byte limit for one argument, not a reviewer limit, and stays.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] A prompt over agy's limit is never sent to agy; look moves to the next reviewer, or ends not done with the prompt and limit sizes → `tests/test_look_agy.py::test_a_look_prompt_that_agy_would_cut_goes_to_the_next_reviewer_or_none`: 6 images whose measured values (600 long text keys each) make a prompt agy cuts; `[False]` (agy alone, a first look with no earlier findings) came back clean on the cut text before the fix and is "not done: agy reads at most 180,000 bytes of a prompt, and this one is ..." after; `[True]` (agy, then a fresh claude session) gave agy the cut text before and gives claude the whole prompt after, with the agy reason under `skipped`. The fake agy keeps 191,586 bytes, the cut measured on look's route.
- [x] agy gets a prompt over the argument limit whole, and never one it would cut → `tests/test_look_agy.py::test_antigravity_gets_a_prompt_over_the_argument_limit_whole_and_never_one_it_would_cut` replaces the test that said the whole prompt reaches agy; a 191,605-byte prompt started agy before the fix and is refused after, with both sizes.
- [x] Challenge never sends a reviewer more than it reads, and moves to the next reviewer → `tests/test_challenge.py::test_challenge_never_sends_a_reviewer_more_than_it_reads` (limit set to 1,000 bytes): agy ran before the fix; after it, agy does not start and the fresh claude session reviews, with the agy reason in `fresh`. The limit lives only in INPUT_BYTES of the models module: a search of the hooks folder for 180_000 and 191,586 finds only that module, and the test sets the limit there, so challenge reads the same owner as look. The changed files are `.hooks/models.py`, `.hooks/look_reviewer.py`, `.hooks/challenge.py`, `tests/test_look_agy.py` and `tests/test_challenge.py`.
- [x] A dispute that agy cannot read is never sent to it, and its error gives every reviewer's reason → `tests/test_look_agy.py::test_a_dispute_never_sends_antigravity_a_prompt_that_it_would_cut` (limit set to 100 bytes): agy does not start; before the fix in `.hooks/look_dispute.py` the error named only the last reviewer ("codex is not installed"), after it also names agy's limit.
- [x] Logic: the size check adds no prompt building time → N/A — timed, not a test: `prompt_for` and the challenge prompt did not change; `too_long` takes 160.5 µs on a 221,222-byte prompt and 2.6 µs on challenge's 118,000-byte argument; building the challenge command took 201,672 µs before and 132,296 µs after (git reads; noise).
- [x] Real agy runs on a 63-image fixture with a 12,000-byte design document and 9 earlier findings → N/A — real model runs, not a test; the table is under Verification.

## Baseline + execution

Result: Passed
Evidence: Base develop `eb12abff0`. The failing tests came first in their own commit and failed on it for the reasons above (3 look cases and the challenge case).
Execution: one builder; failing tests, then the guard. Fitting a big look on agy is issue #951.

## Risks + recovery

The limit is 180,000 bytes, a margin of 11,586 under the measured cut; the probes found the cut at 191,585 and 191,586. A later agy release with another cut needs a new probe; the fake in `tests/test_look_agy.py` holds the measured number. Codex's limit is not known (over its quota until 2026-12-10 during this work), so codex has no entry. Until #951 lands, a big closing look skips agy, so it needs codex or the host's own fresh session. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests: 54 files (each test file that imports `models`, `challenge`, `look_reviewer` or a look module), 1,192 passed before the dispute change; after it, the 9 files that use `look_dispute` plus `tests/test_plan_hotfix.py`, `tests/test_plans.py`, `tests/test_plan_acceptance.py` and `tests/test_look_dispute.py`, 455 passed. `ruff format` and `ruff check` passed; Semgrep `performance.yaml` and `python.yaml` on the 4 changed hook files passed. Time: `too_long` takes 160.5 µs on a 221,222-byte prompt and 2.6 µs on challenge's 118,000-byte argument; prompt building did not change. Tool against code, agy 1.5.25 repeat-back probes as one stream-json message on stdin (look's route): 191,324 bytes, not cut, refused (over 180,000: the margin is the one stated difference); 192,809 bytes, cut after 191,585, refused; 209,060 and 297,255 bytes, cut after 191,586, refused. The same text as the `--print=` argument (297,238 bytes): cut after 191,586. Plain text on stdin with a bare `--print`: agy exits 2 and prints its help. A file in the work folder: one read call returns at most 46,080 bytes; the model read all 3,000 lines in 8 calls and gave the last line. claude read 297,255 bytes whole on look's route (the prompt on stdin), so claude has no entry.
E2E: N/A — agent tool command with no user journey; the tests drive the real `look` and `challenge` commands with fake reviewer binaries.
Real service: Passed — agy 1.5.25, gemini-4-neon xhigh, the command look builds, 63 generated images, a 12,000-byte design document, 9 earlier findings. Before (develop `eb12abff0`, 221,222 bytes): 543 s, 63 images opened, 0 Recheck lines, "not done: the reviewer skipped Recheck R1". After, same fixture: agy not started, "not done: agy reads at most 180,000 bytes of a prompt, and this one is 221,222 bytes". After, 170,065 bytes (10 rows per image): 376 s, 63 images opened, 9 Recheck lines R1 to R9, outcome clean. Round 1, no design document: 208,544 and 208,801 bytes gave 0 Recheck lines ("skipped Recheck R1"); 178,792 and 179,049 bytes gave all 9.
AI calls: N/A — the change adds no AI call; it only refuses to start one that would get a cut prompt.
Retro: The fake agy took the whole prompt, so `tests/test_look_agy.py` said a prompt over the argument limit reaches agy whole; the real tool cuts at 191,586 bytes. This escaped bug is now caught by `tests/test_look_agy.py::test_antigravity_gets_a_prompt_over_the_argument_limit_whole_and_never_one_it_would_cut`, whose fake keeps only what the real tool keeps. A fake for a reviewer binary starts from what the real binary keeps.

Delivery target: Merge
Delivery: Pending — required remote proof.
