# Review and look side by side; look records with findings and Markdown commits keep their captures

Status: Draft
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #995 and #996
Follow-up: None — each cause is fixed at its one owner (`challenge_host.not_ready` and the local start of `host_review`, `look_records.carried_record`, `capture_fresh.screen_neutral`); the failing tests are the prevention.

## Outcome + scope

The user said on 8 Dec that a PR "takes so long". `challenge` waited on a screen-changing branch until `look` had a clean record, so two slow model steps ran one after the other (#995). A look record with findings, and its settled disputes, was lost on any new commit, and a README commit made every capture stale (#996). Now `challenge` starts at once and prints one line that `look` still has to pass for this head; `ship` and the pre-push check still need a clean look record. A record with findings carries to a new head with its disputes when each image has the same key and its captures count at the new head, and `look --dispute` at the new head reads that record. A Markdown file outside every `ui_paths` root folder, other than `DESIGN.md` and `UI-LIBRARY.md`, no longer makes a capture stale. Non-goals: other files outside `ui_paths` that no UI file imports (#996 suggestion 2, second half); `TAKING_FILES` (#989 owns it).
Journeys: N/A — no product user journey; these are agent tool commands and check rules.

## Sources + coverage

Sources: hard-eng issue #995, read in full; hard-eng issue #996, read in full; the task owner's brief for this batch (speed-995-996), read in full; hard-eng issue #1032 and its correction comment, read in full; the task owner's three #1032 messages (speed-995-996-SOURCES.md), read in full; the task owner's ruling on the 66-picture carry cost (speed-995-996-SOURCES.md, message 4), read in full
Reviewer: Pending
Deliverables: None

- #995 `challenge` starts no review on a branch that changes screens until `look` has a clean record for HEAD: In scope — A screen-changing branch with no clean look record starts its review and prints that look must still pass
- #995 suggestion 1, start `challenge` at once, at the same time as `look`: In scope — A screen-changing branch with no clean look record starts its review and prints that look must still pass
- #995 suggestion 2, ship still needs a clean look record and a clean review for the final head: In scope — Ship and the pre-push check still refuse a head with no clean look record
- #995 suggestion 3, a look fix commit gets only a delta review round, as today: Proposal — no change; the delta round exists (1c41caf37, daf893e0a) and this change does not touch it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #995 suggestion 4, print that look still has to pass: In scope — A screen-changing branch with no clean look record starts its review and prints that look must still pass
- #995 suggestion 5, no hook gets slower: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change
- #995 the code-review rule line says the command starts no review until look is clean: In scope — The challenge and he-ship rule lines state the new order and carry rules
- #996 problem 1, `carried_record` carries only a clean record: In scope — A look record with findings and a settled dispute carries across a README-only commit
- #996 reproduction, `look --dispute` after a README-only commit says "no findings record at this head": In scope — `look --dispute` at the new head reads the carried record
- #996 problem 2, a README or other neutral file voids every capture: In scope — A Markdown file outside every ui_paths root keeps the capture current
- #996 problem 3, `capture_current` needs the same commit or a neutral diff: In scope — A Markdown file outside every ui_paths root keeps the capture current
- #996 suggestion 2, files outside every `ui_paths` root that no UI file imports are neutral: Proposal — only the Markdown half is built (task owner's brief); an import scan would add work to every capture check; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #996 suggestion 3, the same digest compare runs, so no hook gets slower: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change
- Brief, a Markdown file inside a `ui_paths` root still voids the capture: In scope — A Markdown file inside a ui_paths root, DESIGN.md and UI-LIBRARY.md still make the capture stale
- Brief, carry a findings record only when the captures are current: In scope — A findings record does not carry when its capture does not count at the new head
- Brief, keep edits inside the three named functions and their tests: Proposal — two more places change: the notice in `ask` and the local start of `host_review` (#995 cannot be met inside `look_first`, which `ship_status` also reads), and the record read of `look_dispute.dispute` (the issue's reproduction step 4); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Task owner's message 1 (8 Dec), #1032 count a look pass by its content key from any commit not on the base at or before the branch point: Proposal — not built; the task owner's message 2 withdrew it after the failing test showed that amend, autosquash and soft reset folds already keep the reads through the branch reflog (`branch_heads`); yes — task owner, message 2 (8 Dec): "Do not build the content-key pass count."
- Task owner's message 1, a fold between two runs holds back the unchanged pictures: In scope — A fold keeps the reads of unchanged pictures and a branch reset keeps none
- Task owner's message 2 row 1, a pass made before a `branch: Reset to` reflog entry still counts: Proposal — dropped; the stop at `branch: Reset to` came on purpose in 496bf88c8, since a reset branch holds other work; kept as a guard that such a pass stays refused; yes — task owner, message 3 (8 Dec): "Drop row 1 (branch reset)."
- Task owner's message 2 row 2 and message 3 item 2, a `not done` run keeps a pass for each picture that no problem names, only when validation runs to the end: Proposal — stopped, not clean in this batch: a `not done` run skips the code stages (`with_code_decisions`, `without_uncounted`, `with_earlier_fails`, which can turn a Pass line into a Fail), so "named in no Fail item of the answer" is weaker than "no counted Fail"; a `not done` record cannot hold a picture back today (`with_passes` gives passes only for a verdict, `judge` returns no rule lines, `covering_record` reads only clean and findings records); a rerun at the same head gains nothing, since a record of the same head never covers; the change spans `look_answer.py`, `look.py`, `look_passes.py`, `look_records.py` and the record shape, which fix/challenge-look also rewrites; proposed as its own batch after group B joins; yes — task owner, message 3 (8 Dec): "If it cannot be done cleanly, stop row 2 and report why."
- #1032 suggestion 3, print how many pictures were held back and how many were sent: Proposal — not built; outside the task owner's corrected scope (message 2 replaced the whole #1032 scope); yes — task owner, message 2 (8 Dec): "New #1032 scope, replacing the old one"
- Task owner's message 3, a base pass stays refused: In scope — A pass from the base at or before the branch point still holds nothing back
- Brief, hooks no slower, both sides, two runs each, compiled modules: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change
- Task owner's ruling (message 4), read each capture file once in `look.image_inputs`, with the same output: In scope — The reviewer inputs read each capture file once
- Task owner's ruling (message 4), time pre-push at 66 pictures for a findings record at a test-file head and at a UI-change head and a clean record at a test-file head, each no slower than develop: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change

## Repository context

Owners: `.hooks/challenge_host.py` (`not_ready`, `ask`, `host_review`, `look_first`); `.hooks/look_records.py` (`carried_record`, `record_files`); `.hooks/look_dispute.py` (`dispute`); `.hooks/capture_fresh.py` (`screen_neutral`, one owner for every reader of a capture's commit).
Same cause: `look_first` is read by `not_ready`, the local start of `host_review` and `ship_status.steps_left` (the look step stays open until look is clean). Every reader of carried look records (`ui_proof.look_problem`, `local_ui_proof._local_look_problem`, `native_ui.backing_record_is_web`, `ship_evidence`) passes only a `clean` record, so a carried findings record never backs a head. Every capture reader goes through `capture_current`, `not_current_reason` or `screen_dirty`, which all ask `screen_neutral`.
Single source: `DESIGN.md` feeds the capture measures (`ui_tokens.design_scale`), so it stays a capture input; `UI-LIBRARY.md` stays one too, as the he-ship rule line states.

## Decisions + authorization

Blockers: The second reader has not run: under the builder rules the task owner starts it (`Reviewer: Pending`).
Decision: the `[findings]` case of `tests/test_look_carry.py::test_a_look_record_does_not_carry_when_one_reviewer_input_changed` asserts the opposite of #996 and is replaced. What it protected, that a findings record never backs a head as clean, is held by the ship and pre-push refusal tests.
Decision: a dispute that a carried record holds stays this head's decision for its element: `look --dispute` refuses a second dispute of an item whose dispute stood, as at the earlier head; a new dispute needs a new `look` run, as on develop. So a commit that changes no screen buys no new reviewer ask.
Decision: the README cases of `tests/test_capture_freshness.py` (dirty flag and build input) assert the opposite of #996 and move to the new Markdown tests; a Markdown file inside a `ui_paths` root takes their place.
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [x] A Markdown file outside every ui_paths root keeps the capture current → `tests/test_capture_freshness.py::test_a_markdown_file_outside_every_ui_paths_root_keeps_the_capture_current`: README.md, docs/guide.md and packages/api/README.md with `ui_paths` `src/**/*.tsx` and `packages/web/*`; and `::test_only_a_file_that_can_change_the_screen_marks_a_capture_dirty`, whose README.md case is now not dirty.
- [x] A Markdown file inside a ui_paths root, DESIGN.md and UI-LIBRARY.md still make the capture stale → `tests/test_capture_freshness.py::test_a_markdown_file_inside_a_ui_paths_root_or_a_design_document_makes_the_capture_stale` (src/notes.md under the root of `src/**/*.tsx`, a nested library file, an MDX page and a nested DESIGN.md) and `::test_a_design_file_change_refuses_the_carried_capture` (DESIGN.md and UI-LIBRARY.md at the top, outside the `src/**` root).
- [x] A look record with findings and a settled dispute carries across a README-only commit → `tests/test_look_carry.py::test_a_findings_record_and_its_settled_dispute_carry_across_a_readme_commit`: the issue's reproduction; the carried record keeps its rules and disputes, and ship and the pre-push check still refuse it as findings.
- [x] `look --dispute` at the new head reads the carried record → `tests/test_look_carry.py::test_a_dispute_at_the_new_head_reads_the_carried_findings_record` and `::test_an_item_whose_dispute_stood_is_not_disputed_again_after_a_readme_commit`.
- [x] A findings record does not carry when its capture does not count at the new head → `tests/test_look_carry.py::test_a_findings_record_carries_only_while_its_capture_counts_at_the_new_head`: a measured capture carries across README.md and not across a `ui_paths` file.
- [x] A screen-changing branch with no clean look record starts its review and prints that look must still pass → `tests/test_challenge_look_order.py::test_a_branch_that_changes_screens_starts_its_review_and_says_look_must_still_pass` (the local start, with no record and with a findings record) and `::test_the_asking_session_gets_the_review_line_and_the_look_notice` (the host session start).
- [x] Ship and the pre-push check still refuse a head with no clean look record → `tests/test_challenge_look_order.py::test_ship_still_refuses_the_head_whose_review_started_before_a_clean_look`: after the review starts, `ui_proof.look_problem` and `local_ui_proof._local_look_problem` refuse with no record and with a findings record, and the look step stays open in `ship status`.
- [x] The challenge and he-ship rule lines state the new order and carry rules → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_needs_its_changed_rule_sentence_and_no_edit` and `::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge` (the `challenge-look-order` and `readme-look-carry` cases of `tests/agent_checks.py`, with old-rule controls that must fail); the Writing Great Skills Reader read both changed lines in 6 rounds (rounds 4 and 6 found nothing), and read the challenge line again after review round 1: round 7 found 3 points, all fixed; round 8 found 2, both declined, since line 17 already says a host wait leaves the checkout as it is, and captures go to the ignored `.hard-eng/` folder. Both cases passed with `--judge` on Claude (Opus 5.5, high effort) at `7dd19e359`, and `challenge-look-order` passed again at `6faf829bb` on the final line, a fallback: Codex has no quota until 10 Dec, and the user's model rule of 8 Dec is to fall back to the next model, never to wait for a reset.
- [x] A fold keeps the reads of unchanged pictures and a branch reset keeps none → `tests/test_look_full_read.py::test_a_fold_keeps_the_reads_of_unchanged_pictures_and_a_branch_reset_does_not`: retaken captures; after an amend, a fixup with autosquash and a soft reset fold only the changed picture goes to the reviewer; after a branch reset all three go. A guard: it passes on develop.
- [x] A pass from the base at or before the branch point still holds nothing back → `tests/test_look_full_read.py::test_a_pass_at_the_branch_point_does_not_hold_an_image_back` (unchanged guard).
- [x] The reviewer inputs read each capture file once → `tests/test_look_carry.py::test_the_reviewer_inputs_read_each_capture_file_once`: 3 pictures with their capture records; each capture file is read once (9 times each before the fix), and the ring boxes, measured values and notes stay the same as before the fix.
- [x] Logic: the Stop hook and the pre-push carry take the same time on paths that did not change → N/A — timed, not a test. Pre-push carry at real size: `record_files` after the capture check, as `ui_needs` runs them in pre-push, develop `38e253f67` against `3efd8281e`, compiled modules, a fresh process for each run with no kept state, medians of 15 runs a side in turns, two rounds, a busy Mac (load 66 to 165). Fixtures: a 66-picture findings record (with a 3-picture clean record), and a 66-picture clean record, each with 51 changed files at the UI-change head. Work after imports, develop then head: findings record at a test-file head 184.0 and 157.9 ms, 160.6 and 150.4 ms; findings record at a UI-change head 313.3 and 255.6 ms, 151.5 and 140.3 ms; clean record at a test-file head 1102.0 and 122.7 ms, 1043.1 and 104.8 ms; findings record at a README head 182.8 and 175.5 ms, 302.6 and 244.6 ms. Before the one-read fix, the findings record at a test-file head cost 1.19 to 1.31 s more than develop: `look.image_inputs` read every capture file 3 times for each picture. Stop hook, unchanged turn: +3.6, +73.5, +5.6 and -10.3 ms with the same output; it loads none of the changed modules (`capture_fresh`, `look_records`, `look_dispute`, `challenge_host`, `look`).

## Baseline + execution

Result: Passed
Evidence: Base develop `38e253f67`. Each fix has its failing test in an earlier commit: the Markdown tests failed 4 of 63 on the old `screen_neutral` (README dirty, and README.md, docs/guide.md and packages/api/README.md refused); the carry and challenge tests failed 8 of 51 on the old code (no carried findings record, "no findings record at this head", and `host_review` returned "not started"); the capture-count case fails with README.md and passes with `src/form.ts`, its guard. The fold guards passed on the old code, as guards.
Execution: one builder; plan, then for each fix a failing test commit and the fix commit: `screen_neutral`, then `carried_record` and the dispute read, then the challenge start; then the rule text, its Reader and its agent case. Review round 1 (`challenge --local` at `1a25a95ac`): a fresh Claude session of the host reviewed, a fallback because Codex and agy had no quota, so it is not an independent review. It found 3 points: the look notice and the challenge rule line said to commit look fixes while the review runs (fixed, failing test first); the agent-turns plan Outcome still stated the old order (fixed); two are declined below.

## Risks + recovery

Markdown that a site renders from a folder outside every `ui_paths` root (a blog's `posts/` folder) now keeps a capture current, so a picture of an older post text can back the PR. `plans.is_documentation` owns the docs-versus-site-content rule, but it needs the owner language from the gate packages, which `screen_neutral` does not have. Recovery: revert the commits; there is no non-Git step.
Review declined: features/speed-995-996/PLAN.md:66 no Codex `agent_checks.py --judge` case for the changed rule text :: the user's model rule of 2026-12-08 is to fall back to the next model and never wait for a quota reset; Codex has no quota until 2026-12-10, so both question cases ran on Claude as the fallback and passed. `features/agent-turns/PLAN.md:92` asks for the Codex run after the limit resets, and the limit resets after this branch.
Review declined: features/agent-turns/PLAN.md:27 features/agent-turns/PLAN.md:28 features/agent-turns/PLAN.md:65 the source rows and the row still state the old #901 order :: the two source rows record what issue #901 asked, which stays true of that source, and HE-SOURCE-COVERAGE makes them copy the lead words of row 65; row 65 now says that #995 replaced that order and names the tests of the new order, and the Outcome now marks both sentences as superseded by #995.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — agent tool commands and check rules with no user journey; the tests drive the real commands and refusal paths.
Real service: N/A — the change calls no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
