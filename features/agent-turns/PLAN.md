# Agents keep the work: a Stop check on hand-backs, look before challenge, one Decision reader, and measured steps left

Status: Complete

## Outcome + scope

Issues #905 and #901 are fixed on one branch. A Stop check holds a last message that hands work back. It asks the person to click, merge or reply. It asks more than one question, or asks leave for an accepted step. Or it offers a skip the person did not name first. A plan skip or source exclusion must quote the person's own words. `challenge` waits for a clean `look` at HEAD on a branch with screen changes (superseded by #995 in `features/speed-995-996/PLAN.md`: the review starts at once, and `look` runs beside it). `look` and `challenge` read a `Decision:` line through one reader. `ship --status` lists the steps left with the last measured time of each. The challenge skill reference states the wait for `look` (superseded by #995, as above) and the shared Decision reader. Non-goals: `look` on the Before screenshots at Ready (#901 fix 2).
Journeys: N/A — Hard Eng has no app screens; the change is a Stop hook rule, plan checks and CLI output.

## Sources + coverage

Sources: issue #905 body, read in full; issue #901 body, read in full
Reviewer: A second reader read only the two issues and this plan. It found 4 source items with no row, 7 rows whose line did not fully prove the item, and 3 acceptance lines that carried a plan rule. Repaired: rows for the AGENTS.md approval rule, the user exclusion quote and "a look fix cannot reopen challenge"; Proposal rows for the forms the Stop check does not hold, old plans that keep unquoted skips, the clean look carried over a commit with no screen change, undated Decision lines and status replies; the hand-back line now names "Should I" and the approval rows, and the look line quotes the refusal. Declined: "the agent", "the person" and the coordinator thread, which ask for no outcome; the refusal of a line neither reader can read and the PR-free status, which follow from the source rules.
Deliverables: None

- #905 rule 1: asks for a UI click, a merge or a "reply X", unless it names a secret, a sign-in, a payment or an unapproved hard-to-undo step: In scope — A message that hands work back fails
- #905 rule 2: more than one question: In scope — A message that hands work back fails
- #905 rule 3: "Want me to" or "Should I" about a step inside an accepted request: In scope — A message that hands work back fails
- #905 rule 4: offers a skip the person did not use first in the session: In scope — A skip that the person did not name first fails
- #905 the prose rule in AGENTS.md to reuse settled approvals gets a machine check: In scope — A message that hands work back fails
- #905 forms the Stop check does not hold: Proposal — a reply drafted for someone else, a merge request after Hard Eng refused the agent's merge, a short check-in question, a skip in quotes, and a skip with no transcript are not held; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #905 the plan check needs a user skip to quote words the person wrote: In scope — A user skip that quotes no words of the person fails
- #905 the plan check needs a user exclusion to quote words the person wrote: In scope — A source exclusion that quotes none of the person's words fails
- #905 plans from before the rule: Proposal — an unchanged Complete plan from before the rule keeps its unquoted skip; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #905 the same messages naming a secret or a payment pass: In scope — A message that does the work or names a kept step passes
- #905 the hook adds no time beyond noise: In scope — The Stop hook adds no time beyond noise
- #901 one order: `challenge` refuses on a branch with screen changes until `look` is clean at HEAD, and names `look`: In scope — A branch that changes screens waits for a clean look
- #901 a `look` fix then cannot reopen `challenge`: In scope — A branch that changes screens waits for a clean look
- #901 a clean record for HEAD: Proposal — a later commit that changes no screen keeps the clean look of the head before it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #901 old items first: `look` runs on the Before screenshots when the plan goes Ready: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR
- #901 one answer rule for `Decision:` lines in `look` and `challenge`: In scope — Look and challenge answer with the same Decision lines
- #901 the shared rule for undated lines: Proposal — an undated `Decision:` line answers nothing in `challenge`, as it already answered nothing in `look`; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #901 a fixture plan with Decision lines gets the same verdict from both checks: In scope — Look and challenge answer with the same Decision lines
- #901 `ship --status` prints each step left with its last recorded time: In scope — Each step left shows its last measured time
- #901 status replies quote `ship --status` instead of guessing: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR

## Repository context

Owners: `.hooks/turn_text.py` (the text scan, wrapped in `agent_hooks.handle_event` so it runs on every Stop path), `.hooks/turn_rules.py` and `.hooks/person_words.py` (the rules and the person's own words from the Claude and Codex transcripts, loaded only on a trigger), `.hooks/decision_lines.py` (`read_line`, `plan_decisions`), `.hooks/challenge.py` and `challenge_host` (the look refusal, through `local_ui_proof.local_visible_context`), `.hooks/ship_status.py` (steps left), `.hooks/plan_runs.py` and `.hooks/plan_coverage.py` (the quote rule in plans).
Same cause: #901 (b): `decision_lines.py` was already the shared parser; `look_ends` and `look_dispute` kept their own copies. Those copies are removed, and both now call `decision_lines.read_line` / `plan_decisions`.
Single source: the Decision reader → `decision_lines`; the person's words → `person_words`; the step times → the step-time store that `challenge`, `look` and the full check write and `ship --status` reads.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] A message that hands work back fails: a click, merge or reply request, more than one question, or "Want me to" or "Should I" about an accepted step; "Do you approve the merge of PR 12?" passes and "Reply go to approve the merge of PR 12." is held (red on base hooks: 2 integration tests failed; green 24/24) → `tests/test_turn_text.py::test_a_message_that_hands_work_back_fails` + `tests/test_turn_text.py::test_an_unchanged_turn_that_asks_for_a_click_is_held`
- [x] A message that does the work or names a kept step passes: sign-in, payment, API key, delete a database, past tense, click handlers, quoted text, block quotes, URLs, fenced code, one question, numbered plan steps → `tests/test_turn_text.py::test_a_message_that_does_the_work_or_names_a_kept_step_passes`
- [x] A failed check keeps its reason and gets the turn problems; a second Stop after a hold is not held again → `tests/test_turn_text.py::test_a_failed_check_keeps_its_reason_and_gets_the_turn_problems` + `tests/test_turn_text.py::test_a_second_stop_after_a_hold_is_not_held_again`
- [x] A reviewer that Hard Eng starts is not judged as a turn for the person → `tests/test_turn_text.py::test_a_reviewer_that_hard_eng_starts_is_not_judged_as_a_turn_for_the_person`
- [x] A reply draft for someone else is not a request; a fixed reply word or a click beside a draft still hands back → `tests/test_turn_text.py::test_a_reply_draft_for_someone_else_is_not_a_request` + `tests/test_turn_text.py::test_a_fixed_reply_word_or_a_click_beside_a_draft_still_hands_back`
- [x] Asking for a merge is allowed after Hard Eng refused the agent's merge → `tests/test_turn_text.py::test_asking_for_a_merge_is_allowed_after_hard_eng_refused_the_agents_merge`
- [x] A short check-in question is not counted; a question that needs a decision or a fact still counts → `tests/test_turn_text.py::test_a_question_about_how_the_person_is_is_not_counted` + `tests/test_turn_text.py::test_a_question_that_needs_a_decision_or_a_fact_still_counts`
- [x] A skip that the person did not name first fails (red with the code cut out: 7 held rows failed, near misses passed; green 46/46) → `tests/test_turn_text.py::test_a_skip_that_the_person_did_not_name_first_fails`
- [x] A skip the message quotes, or names outside the verb, is not an offer; with no transcript it is not judged → `tests/test_turn_text.py::test_a_skip_that_the_message_quotes_is_not_offered` + `tests/test_turn_text.py::test_a_skip_is_offered_only_by_the_verb_outside_quotes` + `tests/test_turn_text.py::test_a_skip_with_no_transcript_is_not_judged`
- [x] Codex counts only the messages that the person typed → `tests/test_turn_text.py::test_codex_counts_only_the_messages_that_the_person_typed`
- [x] A user skip that this session adds quotes the person, and a held user skip shows the form of its own line → `tests/test_turn_text.py::test_a_user_skip_that_this_session_adds_quotes_the_person` + `tests/test_turn_text.py::test_a_held_user_skip_shows_the_form_of_its_own_line`
- [x] A user skip that quotes no words of the person fails, for the real-service run and for the journey; an unchanged Complete plan with an unquoted skip stays valid → `tests/test_plan_runs.py::test_a_user_skip_that_quotes_no_words_of_the_person_fails` + `tests/test_plan_runs.py::test_a_user_skip_of_the_journey_quotes_the_person_too` + `tests/test_plan_runs.py::test_an_unchanged_complete_plan_with_an_unquoted_user_skip_stays_valid`
- [x] A source exclusion that quotes none of the person's words fails → `tests/test_plan_coverage.py::test_a_ready_plan_fails_on_a_gap_in_its_coverage_part` (the `excluded-with-no-quote-of-the-person` row)
- [x] The Stop hook adds no time beyond noise → N/A — a timing, not a test; measured in Verification
- [x] A branch that changes screens waits for a clean look: `challenge` does not start and says "`look` has no clean record"; the asking session is sent to `look` first (red on HEAD code: 3 failed and 1 function missing; green 6/6) → replaced by #995 (features/speed-995-996/PLAN.md): the review now starts at once and prints that `look` must still pass, and `ship` and the push still need a clean look record; `tests/test_challenge_look_order.py::test_a_branch_that_changes_screens_starts_its_review_and_says_look_must_still_pass` + `tests/test_challenge_look_order.py::test_the_asking_session_gets_the_review_line_and_the_look_notice`
- [x] Near misses: a clean look or no screen change lets the review start; a later commit with no screen change keeps the clean look of the head before → `tests/test_challenge_look_order.py::test_a_clean_look_or_no_screen_change_lets_the_review_start` + `tests/test_challenge_look_order.py::test_a_commit_that_changes_no_screen_keeps_the_clean_look_of_the_head_before`
- [x] Look and challenge answer with the same Decision lines, and refuse the same line they cannot read (red 3, green after `decision_lines.plan_decisions`) → `tests/test_decision_lines.py::test_look_and_challenge_answer_with_the_same_decision_lines` + `tests/test_decision_lines.py::test_look_and_challenge_both_refuse_a_decision_line_they_cannot_read` + `tests/test_decision_lines.py::test_look_and_challenge_refuse_the_same_line_when_it_is_cited_alone`
- [x] Look refuses a Decision line whose approval is still to come → `tests/test_decision_lines.py::test_look_refuses_a_decision_line_whose_approval_is_still_to_come`
- [x] Each step left shows its last measured time; status needs no PR (red with the old code: 2 failed; green 6/6) → `tests/test_ship_status.py::test_each_step_left_shows_its_last_measured_time` + `tests/test_ship_status.py::test_status_needs_no_pr_and_a_ship_step_still_needs_one`
- [x] The full check time comes from its pass record; a finished `ship ready` of this head is no step left → `tests/test_ship_status.py::test_the_full_check_time_comes_from_its_pass_record` + `tests/test_ship_status.py::test_a_finished_ship_ready_of_this_head_is_no_step_left`
- [x] A finished `challenge` and a finished `look` record how long they took; a refused rerun does not → `tests/test_ship_status.py::test_a_finished_challenge_records_how_long_it_took` + `tests/test_ship_status.py::test_a_finished_look_records_how_long_it_took_and_a_refused_rerun_does_not`

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). The notes record no separate starting run. The new tests failed first on the base hooks, as each row says. The base used for the Complete check was the shared base of this wave, not `origin/develop`, because it held unpushed lead work.
Execution: one builder; 905 rules 1 to 4 and the plan quote first, then the Decision reader, then look before challenge, then `ship --status`.

## Risks + recovery

- Real last messages: 77 held of 4,317. Judged false: a reply drafted for a third party, a merge request where the goal forbids touching main, a two-question wellbeing check. The first and third are now near misses; the second stays held when no guard refusal is in that session.
- A project with undated Decision lines loses those answers in `challenge` (one project has 68 of 77 undated); `look` already ignored them.
- Recovery: revert the commits; the Stop rule has no stored state.

Rule text checks before review (review round 1, all rule text that this branch changes): five Writing Great Skills Readers read the 25 changed rule-text files of 10 skills and found 57 points. Four were code faults, fixed with a failing test first. Each text fix went back to the same Reader; the later reads found 5 more points, all fixed, and each group ended with a read that found nothing new (he 13, he-plan with he-learn and he-ship 16 + 1, supabase-backend 8 + 1, e2e with trello-coordinator and client-report 11 + 3, code-review with codebase-design 9). The size limits then moved two he-ship cleanup paragraphs word for word to the new `he-ship/references/cleanup.md` (26 files), which the Reader also read. `tests/agent_checks.py --client claude --judge`, all PASS: `hosted-greenfield` loaded `he-plan` and read `he/references/plan-checks.md`, `he/references/integrations.md` and `he-plan/references/new-design.md`; `failed-baseline` read `he-learn/SKILL.md` and `he/references/plan-checks.md` (`coverage/agent-checks/claude-claude-opus-5-5-v5l9ui21`, on a commit whose rule text differs from the final one only in table padding); `delivery-promotion` read `he-ship/references/checks.md` and `he/references/requirements.md` (`coverage/agent-checks/claude-claude-opus-5-5-ytw6d247`). No case that ran read the changed text of client-report, code-review, codebase-design, e2e, supabase-backend, trello-coordinator or `he-ship/references/cleanup.md`: not checked. The Codex case did not run: the Codex account is over its usage limit until 2026-12-10 (BLOCKED, `coverage/agent-checks/codex-gpt-6-astra-ovj1gg93/results.json`); not checked.
Review declined: features/agent-turns/PLAN.md:92 no Codex `agent_checks.py --judge` case for the changed rule text :: the task owner chose to go on without it: the Codex account cannot run until 2026-12-10 (BLOCKED result above), and the Claude cases that read the changed text passed; the Codex case runs on the next PR that touches this rule text after the limit resets.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Full focused run (45 files that name a changed module), first try: 2 failed, 1,315 passed. Fixed: the carry path crashed on a refused Decision line; `ship --status` asked Git for the common folder again (git count 46 over 45). Final tree: 2,415 focused tests passed in 10 batches; static gates 16 of 16; hot-paths 0 on the 10 changed hook files. Real counts: last messages (Claude, 150 newest sessions, 4,317 unique) 77 held (14 click, merge or reply; 29 multi-question; 43 offers); Codex finals held only in reviewer sessions, which the reviewer mark skips; skip rule on real transcripts 8 held of 4,311. Person-words reader on 40 Claude sessions: 382 typed messages kept (24 sampled, all typed), 565 agent messages kept, 29,105 dropped, no typed text among the dropped kinds. Plan skip lines in 7 projects (288 plans): 15 lines, 10 quoted, 5 unquoted (old lines, not judged). Look before challenge on 4 real project copies: 1 refused (164 screen files changed since its last clean look: real), 1 passed, 2 have no screen change. `ship --status` on a real copy: 0.81 s, no network. Transcript read on the largest local log (959 MB): 8.0 s before the fix, 0.75 s after; median log 2.8 MB: 8.0 to 1.8 ms. Text scan on 4,317 real last messages: median 8 µs, p95 0.38 ms; the rules module loads only on a trigger word (35% of messages), load 1.7 ms. Stop hook timing, 40 x 2 interleaved, compiled, final tree, load 15 to 77: settled copies report -2.2 / -8.2 ms, offer -0.7 / +3.1 ms; with the build order swapped the gap moved to base, so it is a fresh-copy effect. Readers: 31 rounds in round 2; round 31 quoted nothing. The Complete check passed 18 local gates against the shared base in round 1; in round 2 its only refusal was another plan's source entry with no quote. Not checked: a live Codex Stop payload; how Codex records a Stop block reason; Antigravity (no `transcript_path`, so rule 4 and plan quotes skip there); the reviewer mark reaching the hook of a live `codex exec`; the host-session reviewer (`challenge --task`), whose last message is judged; the Codex merge refusal text live.
E2E: N/A — Stop hook, plan check and CLI behavior. Focused tests run the real hook entry and commands.
Real service: N/A — the rules read local transcripts, plan files and records; no outside service is called.
AI calls: N/A — no AI or paid-media call.
Retro: A carry-path crash on a refused Decision line → `tests/test_decision_lines.py` (both readers checked). Git count over its limit in the reviewer delay test → `challenge` passes its own common folder. The first Complete check named two tests that were renamed → restored the old names. Fixtures copied 4 words of a real message (privacy correction) → invented check-ins; publication privacy step. The skip refusal showed real-service words for an E2E skip (advisor correction) → `tests/test_turn_text.py::test_a_held_user_skip_shows_the_form_of_its_own_line`. Hot-paths flagged a `cached_property` → removed the cache.

Delivery target: Merge
Delivery: Pending — required remote proof.
