# Same-part check: name every drifted part at once

Status: Complete
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #1034
Follow-up: None — the cause, an early return after the first drifted part, is fixed at its one owner; the failing tests are the prevention.

## Outcome + scope

`ui_drift.drift_problem` returned only the first part that two captures at one width draw with different lengths, so `look prepare`, the local UI proof and ship stopped on one clash per round (#1034). Now it gives one line for each drifted part at each width, in a stable order, and the line names every drifted length of that part; each caller prints every line and stops once. Matching and the 1 px tolerance stay the same. Non-goals: how parts match; a third screen with a third value for the same part, and two drifted lengths of one part split across different screen pairs (each shows in the next round; task owner rulings, see Stated limits).
Journeys: N/A — no product user journey; this is an agent tool command.

## Sources + coverage

Sources: hard-eng issue #1034, read in full; the task owner's brief for #1034, read in full; the task owner's start message for #1034, read in full; the task owner's rulings A to G for #1034 and the ruling D addition, read in full.
Reviewer: a second reader (a separate agent that the task owner started) read the sources and this plan once; the task owner ruled on its findings, and each ruling is fixed here: A, the timing line uses the lowest of 30 calls and records the brief against the issue, where the issue wins; B, the plan records the real results of `challenge`, the Complete check and the Semgrep rescan; C, the local proof line names the needs path it runs, a `look prepare` case is added, and ship gets no case of its own; D, one line names every drifted length of its part; E, the brief's no real-project run, no push and no PR is a stated limit, not a proposal; F, a case with drift at two widths is added; G, rows for the run order and for no new module or option, and the start message as source 3. A round 2 reader on `b5e299790` confirmed the code: a line with one drifted length is develop's line word for word, and `look prepare` prints all 6 lines with one stop. Its plan findings and the task owner's round 2 rulings are fixed here: the final `challenge` and Complete results, the stated limit for lengths split across screen pairs, the rulings as source 4, a row for each brief scope item and ruling, and two stale sentences.
Deliverables: None

- #1034 two drifted parts at one width give one line, for part A only: In scope — Two drifted parts at one width give two lines, in a stable order
- #1034 suggestion 1, every drifted part, one line each, stable order, same matching and tolerance: In scope — Two drifted parts at one width give two lines, in a stable order
- #1034 suggestion 1, at each width: In scope — A part that drifts at two widths gives one line for each width
- #1034 suggestion 2, `look prepare` prints all the lines, then stops once: In scope — `look prepare` prints every drifted part at every width and stops once
- #1034 suggestion 3, keep the work the same size: In scope — Logic: no drift takes the same time; a drift run does the same work as a passing run
- Brief, hooks no slower: time `drift_problem` with no drift and with one drift, both sides, two runs each: In scope — Logic: no drift takes the same time; a drift run does the same work as a passing run
- #1034 suggestion 4, two drifted parts give two lines, one gives one, none gives none: In scope — One drifted part gives one line, and no drift gives none
- Ruling D (source 4): N clashes cost N rounds (#1034), so padding plus gap drifting in one part is two clashes: In scope — A part whose padding and gap both drift gives one line that names both lengths
- Ruling D addition (source 4), search for code that reads the line, keep it working, and record the form change: In scope — A part whose padding and gap both drift gives one line that names both lengths
- #1034 a third screen that draws the same part with a third value, and three screens that split two drifted lengths across different pairs: In scope — Stated limits, not built in this hotfix
- Brief, `.hooks/look_prepare.py:110` prints every line and stops once: In scope — `look prepare` prints every drifted part at every width and stops once
- Brief, `.hooks/ui_needs.py:259` prints every line and stops once: In scope — The local UI proof gives every line and stops once
- Brief, `.hooks/ui_proof.py:288-290` prints every line and stops once: In scope — The look record's measured verdict names every drifted part on one line
- Brief, same message form for each line (ruling D in source 4 changes it only for a part with more than one drifted length): In scope — A part whose padding and gap both drift gives one line that names both lengths
- Brief, change the return type only as far as the callers need: In scope — The return type changes only as far as the callers need
- Brief, red test first, in its own commit, in the existing drift test file: In scope — Red tests first, in the existing drift test file
- Brief, a rule sentence that says the check names "the first" part: In scope — Rule text: no sentence to change
- Brief, no real-project run, no push, no PR: In scope — The builder runs no real-project run, push or PR
- Brief, run order: focused tests, the quick and static checks, Semgrep `performance.yaml`, then `challenge`, then the Complete check in the background: In scope — Run order: long runs in the background, `challenge` on the candidate commit, then the Complete check
- Brief, no new module, no new option, no change to how parts match: In scope — No new module, no new option and no change to how parts match
- Start message, read the brief and the two rule files, then build #1034: In scope — Two drifted parts at one width give two lines, in a stable order
- Start message, never end the turn while a test or check runs, keep the handover note current, report as the brief says: In scope — Run order: long runs in the background, `challenge` on the candidate commit, then the Complete check
- Ruling A (source 4), timing as the lowest of 30 calls, and the issue wins over "no slower": In scope — Logic: no drift takes the same time; a drift run does the same work as a passing run
- Ruling B (source 4), the real results of `challenge`, the Complete check and the rescan: In scope — Run order: long runs in the background, `challenge` on the candidate commit, then the Complete check
- Ruling C (source 4), a `look prepare` case with two drifted parts: In scope — `look prepare` prints every drifted part at every width and stops once
- Ruling C (source 4), ship uses the same joined text and gets no case of its own: In scope — The local UI proof gives every line and stops once
- Ruling E (source 4), the brief's limits are a stated limit, not a proposal: In scope — The builder runs no real-project run, push or PR
- Ruling F (source 4), one unit case with drift at two widths: In scope — A part that drifts at two widths gives one line for each width
- Ruling G (source 4), rows for the run order and for no new module or option: In scope — No new module, no new option and no change to how parts match

## Repository context

Owners: `.hooks/ui_drift.py` (`drift_problem` and `screens_problem`); `.hooks/ui_proof.py` (`measure_verdict`, one rule line in the look record). `look prepare` (`.hooks/look_prepare.py`), `needs_problem` (`.hooks/ui_needs.py`) and ship (`.hooks/ui_proof.py` `evidence_problem`) read the text of `screens_problem` and need no change.
Same cause: `drift_problem` is the one place that compares parts across captures; `screens_problem` and `measure_verdict` are its only callers.
Single source: the loops, `slot_drift`, `part_at` and the line text are reused; nothing is copied.

## Decisions + authorization

Blockers: None
Decision: one line for each part at each width, from the first two images that differ; three screens where one differs give one line, not one for each pair.
Decision: the line names every drifted length of its part, joined with "and" ("padding 13 against 30 and gap 4 against 12"); a part with one drifted length keeps the old line word for word. The brief asked for the same message form; the task owner ruled that two drifted lengths in one part are two clashes, so the form changes only there (round 1 rulings, ruling D). A search of `.hooks`, `tests`, `.agents/skills` and `docs` for "same part", "against <number>" and the fix words found no code that parses the line: only tests read it (`tests/test_ui_drift.py`, and now the `look prepare` case of `tests/test_look_prepare.py`, which matches "draw the same part"), and a look record splits a Fail line only at `; image-N.png:`, which this line never holds.
Decision: the brief says hooks get no slower; the issue says only the early return goes, so the loops visit every pair. With drift these conflict: naming every clash means reading every part group, so a run with drift takes the time of a passing run (about 10 ms, where develop stopped at the first clash after about 1 ms). The task owner ruled that the issue wins (round 1 rulings, ruling A): a passing run is no slower, and each extra clash found in one run saves one capture round.
Decision: `measure_verdict` joins the lines with "; ", because a look record holds one line for each rule; the other callers join them with new lines.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] Two drifted parts at one width give two lines, in a stable order → `tests/test_ui_drift.py::test_two_drifted_parts_at_one_width_give_two_lines`: part A (padding 8 against 16) and part B (gap 4 against 12), with B first in each record; before the fix one string for part A only, after it the two lines with A first. The fix is in `.hooks/ui_drift.py`.
- [x] A part whose padding and gap both drift gives one line that names both lengths → `tests/test_ui_drift.py::test_a_part_whose_padding_and_gap_both_drift_gives_one_line_naming_both`: padding 8 against 16 on all four sides and gap 4 against 12; before the fix (`1172cef64`) the line named the padding only, after it "padding 8 against 16 and gap 4 against 12", with the four padding sides named once. The fix is in `slot_drift` and `drift_problem` of `.hooks/ui_drift.py`.
- [x] A part that drifts at two widths gives one line for each width → `tests/test_ui_drift.py::test_a_part_that_drifts_at_two_widths_gives_one_line_for_each_width`: padding 8 against 16 at 390 and 1280; develop `38e253f67` gives one line, at 1280 only; the fix gives the 1280 line, then the 390 line.
- [x] Three screens where one draws a part differently give one line for that part → `tests/test_ui_drift.py::test_three_screens_where_one_differs_give_one_line_for_the_part`: one line for the pair of the first two screens that differ, not one for each pair.
- [x] One drifted part gives one line, and no drift gives none → `tests/test_ui_drift.py::test_a_part_with_padding_16_on_one_screen_and_24_on_the_other_fails` (one line) and `tests/test_ui_drift.py::test_the_same_screen_twice_passes` (no line); the other existing cases of the file now take the list form.
- [x] `look prepare` prints every drifted part at every width and stops once → `tests/test_look_prepare.py::test_look_prepare_prints_every_drifted_part_at_every_width_and_stops_once`: two route groups, captured by the fake browser with two drifted parts each; `look prepare` exits 1 with one `look prepare:` error that holds the Name and Total lines at each of the 3 widths, 6 lines. With develop's `.hooks/ui_drift.py` put back for one run, the same case found 1 line (Name at 1280); `.hooks/look_prepare.py` needs no change.
- [x] The local UI proof gives every line and stops once → `tests/test_ui_drift.py::test_ship_refuses_drift_between_two_captured_screens`: it runs the needs path (`local_ui_proof_problem` to `needs_problem`, through `screens_problem`), not ship, with two drifted parts; before the fix it named only part A. Ship's `evidence_problem` (`.hooks/ui_proof.py:677`) returns the same `screens_problem` text, so it has no case of its own.
- [x] The look record's measured verdict names every drifted part on one line → `tests/test_ui_drift.py::test_the_measured_verdict_fails_on_drift_and_names_both_images` (`.hooks/ui_proof.py`), with two drifted parts and no line break; before the fix it named only part A. It is one line because a look record holds one line for each rule (the `measure_verdict` Decision above).
- [x] The return type changes only as far as the callers need → N/A — read, not a test: `drift_problem` returns a list of lines, because its two callers join them in different ways: `screens_problem` with new lines and `measure_verdict` with "; ". `screens_problem` still returns one text or None, so `look prepare`, `needs_problem` and ship need no change.
- [x] Red tests first, in the existing drift test file → N/A — process, not a test: each failing case came first in its own commit in `tests/test_ui_drift.py` (`9fb5990e8`, and `1172cef64` for ruling D) and failed on the code before it (Baseline + execution).
- [x] Stated limits, not built in this hotfix → N/A — task owner rulings, not a test. A third screen with a third value for the same part (ruling D): the line names the first two screens that differ, so the third value shows after that clash is fixed; one line for each pair would print up to 121 lines for one part at one width when 22 screens split 11 against 11. Three screens that split two drifted lengths across different pairs, such as padding between screens one and two and gap between screens two and three (round 2 ruling): the gap clash shows only in the next round. It costs one more round only in that case, and a fix would change the line form and pass the 200-line hotfix limit.
- [x] Rule text: no sentence to change → N/A — a search of `.agents/skills` and `docs` for "first part", "same part" and "drift" found no sentence that says the check names the first part; `part-drift` in craft.md is the in-page rule.
- [x] No new module, no new option and no change to how parts match → N/A — read, not a test: the change adds no file, module, function or command option; `drift_problem` keeps its loops and collects one line for each part, and `slot_drift` keeps its loop and collects each drifted length; `slot_values`, the part key, `lone_value` and the 1 px tolerance are unchanged.
- [x] Run order: long runs in the background, `challenge` on the candidate commit, then the Complete check → N/A — process, not a test: each test, check and review ran in the background under `nice -n 15` and was waited on, with the handover note kept current; round 1 ran `challenge` on `922b75b5c`, then the Complete check on the same commit; the final round ran `challenge` on `b5e299790` (clean), then the Complete check on the same commit (passed). Only plan text changed after them.
- [x] The builder runs no real-project run, push or PR → N/A — a stated limit of the brief ("No real-project run. No push, no PR: the task owner ships it."); the builder ran none of them.
- [x] Logic: no drift takes the same time; a drift run does the same work as a passing run → N/A — timed, not a test: `drift_problem` on 18 records (6 screens at 3 widths, 40 parts each, 120 part groups), the lowest of 30 calls, two runs for each side, sides in turns under `nice -n 15`. Final code (`.hooks/ui_drift.py` of `1ab56d55b`): no drift, develop 10.1 and 10.1 ms, head 10.2 and 10.3 ms; one drifted part in the first group, develop 1.1 and 1.1 ms, head 10.2 and 10.3 ms. The two earlier shapes of the code (`922b75b5c` and `f6ab57c1c`) gave the same pattern. A passing run takes the same time on both sides. A run with drift now reads every part group, so it takes about 10 ms, the time of a passing run, where develop stopped at the first clash after about 1 ms. `hot-paths` on `.hooks/ui_drift.py` and `.hooks/ui_proof.py`: 0 findings.

## Baseline + execution

Result: Passed
Evidence: Base develop `38e253f67`. The failing tests came first in their own commit and failed on it: 4 failed, 16 passed in `tests/test_ui_drift.py`; each failing case named only part A. Round 2: the ruling D case failed on `922b75b5c` in its own commit (`1172cef64`): the line named the padding only.
Execution: one builder; plan, then the failing tests, then the fix.

## Risks + recovery

A page with many drifted parts now prints many lines at once, and the look record writes them on each of its 6 measured rule lines; code skips those lines when it builds the next reviewer prompt. A third screen with a third value for the same part, or two drifted lengths split across different screen pairs, still shows only in the next round (Stated limits). Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; the check changes only what it reports.

## Verification

Result: Passed
Evidence: Round 1, on `922b75b5c`: the 29 files of `tests/` that read `ui_drift` or `ui_proof`, 625 passed in one run. `ruff format` and `ruff check` on the 3 changed files passed; Semgrep `performance.yaml` and `python.yaml` on `.hooks/ui_drift.py` and `.hooks/ui_proof.py` passed. With the `Reviewer:` line set aside on disk (the reader had not run), `check --quick` passed and `check --static` passed complexity, duplicates, declarations and dead code; its security scan found nothing in the changed files but ran out of time on the unchanged `.hooks/fallow_report.py` in all 3 scans (1,653 s, a loaded Mac). The gate's Semgrep command (`p/python` and `p/javascript`) on that file alone took 6.3 s, with 0 findings and 0 errors. `challenge --local` on `922b75b5c`: clean, by a fresh claude session, because codex and agy were over their usage limits. Then `check --plan-stage Complete` on the same commit: 19 gates passed; it left the tests, security and performance gates to CI. Round 2, after the rulings: the same 29 files, 628 passed in one run (`tests/test_look_prepare.py` and `tests/test_ui_drift.py` are among them); `ruff format` and `ruff check` on the changed files passed; Semgrep `performance.yaml` and `python.yaml` on `.hooks/ui_drift.py` passed. `check --quick` first failed on types (a `dict` of lists passed as `dict[str, object]` in the fake capture of `tests/test_look_prepare.py`); with that type fixed it passed, and the 8 cases of that file passed again. `check --static` passed complexity, duplicates, declarations, dead code and security (1,554 s). `challenge --local` on `ada8c3085`: clean, by a fresh claude session. Then `check --plan-stage Complete` on `ada8c3085` failed the hotfix cap: 236 changed lines in 4 files, more than 200. A helper function for the pair loops and the list form of `slot_drift` had re-indented lines that git counts two times. So the loops went back into `drift_problem` at their old place, `slot_drift` kept its loop, and the shared fake browser of `tests/test_look_prepare.py` went back to develop's form; `fake_capture` keeps a `parts` parameter with an empty default, so its old calls are unchanged. The behavior is the same. The change is now 196 lines in 4 files (`git diff --numstat` from `38e253f67`, without plan files). On that code the same 29 files gave 628 passed in one run; Semgrep `performance.yaml` and `python.yaml` on `.hooks/ui_drift.py` passed; `check --quick` passed its 7 gates, and `check --static` passed complexity, duplicates, declarations, dead code and security (1,113 s). `challenge --local` on `b5e299790`: clean, by a fresh claude session, because codex and agy were over their usage limits. Then `check --plan-stage Complete` on `b5e299790`: 19 gates passed, with the hotfix cap; it left the tests, security and performance gates to CI. After that, only plan text changed. Not checked here: the real-project run and CI (the task owner runs them).
E2E: N/A — agent tool command with no user journey; the tests drive the real check functions.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: N/A — a one-off early return, fixed at its one owner; no repeat failure or lasting decision.

Delivery target: Merge
Delivery: Pending — required remote proof.
