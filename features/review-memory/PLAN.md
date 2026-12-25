# Review rounds by the same agent remember the earlier ones (#1923)

Status: Complete
Delivery target: Merge

## Outcome + scope

When only a session of the working agent can review, the first review of a big change reads all of it, and each later round checks the earlier points and the changed lines. Another agent still starts with a full read. A same-agent result still carries over no code. A round that reads the whole change again says why.
Non-goals: a second full read by the same agent, a smaller round after a new branch name or on a detached HEAD, a join review with other rules.
Journeys: N/A — no person uses a screen here.

## Sources + coverage

Sources: issue #1923 with its comment, read in full
Reviewer: Findings repaired — a separate session read the issue, its comment and the finished change; it found that a new working agent went on from the reviews of the one before, which is repaired and tested.
Deliverables: None

- #1923 "Memory works": In scope — Regression: a later round by the same agent counts earlier points and changed lines
- #1923 "Another agent starts fresh": In scope — Regression: a later round by the same agent counts earlier points and changed lines
- #1923 "An unchanged point keeps its rank": In scope — Regression: a later round by the same agent counts earlier points and changed lines
- #1923 "Evidence stays strict": In scope — Logic: a same-agent review is no evidence for another agent
- #1923 "If one full same-model read is too weak": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). One full read is the fixed number.
- #1923 "Say it": In scope — Regression: an open round after a review says why
- #1923 comment "prints the count and names the file": In scope — Regression: the second round with findings names the count and the file
- #1923 comment "The guide promises something else": In scope — Logic: the guide and the code agree
- #1923 comment "one printed line that says why the round is open": In scope — Regression: an open round after a review says why
- #1923 comment "The first two can also be split into their own issue": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `earlier_reviews` in `.hooks/challenge.py` finds the reviews; `.hooks/challenge_memory.py` holds the history of a change and the reason of an open round; `same_agent` in `.hooks/challenge_host.py` knows the agent of a separate session.
Same cause: the mark `once` of a same-agent review meant two things: no evidence for a later commit, and no memory.
Single source: `include_once` of `earlier_reviews` decides for the prompt, the counted places and the history. Paths searched: `.hooks`, `tests`, `.agents`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner asked for this repair on 25 Dec 2026.
Decision (which reviews a round knows), table. Facts: the reviewer is a session of the working agent, or another agent; an earlier review is marked `once`, or not. Working agent: those with no mark and its own marked ones, so a branch that moves from one working agent to another starts with a full read. Another agent: only those with no mark. The count of rounds and the origin of a fault: all of them, for each reviewer.
Decision (a separate session): the agent is known when the session takes the task, so the size of the round is set there. A request file for another clone holds the task for both cases.

## Acceptance + steps

- [x] Regression: a later round by the same agent counts earlier points and changed lines → `tests/test_challenge_memory.py::test_a_later_round_by_the_same_agent_counts_earlier_points_and_changed_lines`; fixed files `.hooks/challenge.py` and `.hooks/challenge_bundle.py`
- [x] Regression: the second round with findings names the count and the file → `tests/test_challenge_memory.py::test_the_second_round_with_findings_names_the_count_and_the_file`; fixed files `.hooks/challenge.py` and `.hooks/challenge_memory.py`
- [x] Regression: an open round after a review says why → `tests/test_challenge_memory.py::test_an_open_round_after_a_review_says_why`; fixed files `.hooks/challenge.py` and `.hooks/challenge_memory.py`
- [x] Regression: a separate session gets the round of its agent → `tests/test_challenge_memory.py::test_a_separate_session_gets_the_round_of_its_agent`; fixed files `.hooks/challenge_host.py` and `.hooks/challenge_away.py`
- [x] Logic: a same-agent review is no evidence for another agent → `tests/test_challenge_same_model.py::test_a_same_model_review_of_a_big_change_is_no_evidence_for_another_agent`
- [x] Logic: the guide and the code agree → `tests/test_challenge_memory.py::test_a_file_name_that_no_finding_can_cite_opens_the_round`
- [x] Logic: a new working agent does not go on from the reviews of the one before → `tests/test_challenge_memory.py::test_a_new_working_agent_does_not_go_on_from_the_reviews_of_the_one_before`

## Baseline + execution

Result: Passed
Evidence: before the fix the second same-agent round printed `Earlier reviews passed: 0` and blocked on an old line.
Execution: One builder. This plan first, then the failing tests, then the fix.

## Risks + recovery

- A later same-agent round refuses less: a new `must fix` on an unchanged line is printed as not counted. Near misses, each a row of the test: a changed line, an earlier point that is still there, an earlier point with no place, another agent.
- No result carries further than before: the tests of `tests/test_challenge_same_model.py` stay as they were.
- One commit holds the fix; revert it to take it out.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: the new test file and the challenge, carry, join and ship test files passed.
E2E: N/A — no user journey; the tests run `challenge` with stand-in reviewers on temporary repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI or paid call is added.
Retro: None — no check of this repository was missing for a fault found here.

Delivery target: Merge
Delivery: Pending — required remote proof.
