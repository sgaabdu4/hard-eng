# Review rounds: the necessity question from the second round with findings

Status: Complete

## Outcome + scope

`challenge` asks "does the intended outcome need the part that holds the fault?" from the second review with findings on one change, not the third, so a fix loop is cut to a thin slice one fix round earlier. A round whose findings sit on lines that the last fix round added is at least the second round with findings, so it asks too. Non-goals: a new stored record, and a diff of the last two reviewed heads.
Journeys: N/A — no user-facing journey; the text that `challenge` prints after a review with findings changes.

## Sources + coverage

Sources: issue #1234, read in full
Reviewer: N/A — one small source
Deliverables: None

- #1234 Suggestion 1, print the question from the second round with findings, not the third: In scope — The second review with findings on one change asks whether the part is needed
- #1234 Suggestion 2, print it at once when most of a round's findings sit on lines that the last fix round added: In scope — The second review with findings on one change asks whether the part is needed
- #1234 Test, round 2's findings on lines that round 1's fix added print the question in round 2, and a round on the original change does not print it before round 2: In scope — The second review with findings on one change asks whether the part is needed

## Repository context

Owners: `.hooks/challenge.py` (`say_fix`, `ROUNDS`, `ROUNDS_FROM`, `earlier_reviews`); the rule text `.agents/skills/code-review/references/challenge.md` ("Third round").
Same cause: the round count is `say_fix`'s count of completed earlier reviews that ended with findings, plus the new one. A "last fix round" exists only after a round with findings, so any round whose findings sit on its lines has a count of 2 or more. With the count at 1, the earlier reviews of the branch were clean, so the lines since the last reviewed head are new work, which the reviewer is told to focus on; a diff trigger would then ask on nearly every first round of new work. A same-model round that counts for its run only is left out of `earlier_reviews`, so a diff of reviewed heads could not see it either. Searched `.hooks/` for other readers of `ROUNDS_FROM`: none.
Single source: `ROUNDS_FROM` is the one threshold; the rule text names the round, and `say_fix` prints `ROUNDS`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task message: "Keep it small and deterministic, with no new stored state if the review records already hold the heads."

## Acceptance + steps

- [x] Regression: The second review with findings on one change asks whether the part is needed, also when its findings sit on a line that the fix round added; the first review with findings and a clean round do not ask → `tests/test_challenge_rules.py::test_the_second_round_with_findings_asks_whether_the_part_is_needed` (fails before the fix in `.hooks/challenge.py`)
## Baseline + execution

Result: Passed
Evidence: On develop e861c421e, before any edit: `tests/test_challenge_rules.py` round tests (the first review with findings prints no question; the third does), 2 passed.
Execution: One builder, this session. One fix: the threshold and the rule text. Reviews run through `challenge`.
Review declined: tests/test_challenge_rules.py:210 the test passes when the reviewer cites no line the fix added :: the question depends on the round count by design, not on where a finding sits; any round whose findings sit on the last fix round's lines is the second round with findings or later (see Same cause), so the test proves the issue's fixture prints the question and leaves no location rule to prove

## Risks + recovery

The question prints one round earlier on every change. Recovery: it is a question, not a block; the working session answers it per finding, and a needed part is fixed as before.

## ux_reference

N/A — Hard Eng internals; no visible UI.

## Verification

Result: Passed
Evidence: On 93d4c9fe1 (develop e861c421e): the round test failed before the fix ("This change has had 2 review rounds with findings" missing) and passes after it; `tests/test_challenge_rules.py`, `tests/test_skill_links.py`, `tests/test_agent_doc_cases.py` and `tests/test_challenge_carry.py`, the tests that read the changed rule file, 227 passed. Semgrep `performance.yaml` on `.hooks/challenge.py`: 0 findings. The review rounds then changed only the round test, which passed after each change, 1 passed. Reviews through `challenge --local`, all by Codex: round 1, 1 point (fixed); closing round, 1 point (fixed: the first fix adds an uncited file, so round 2 is open); closing round, 1 point (declined above), settled in code. The second of those rounds printed the new question at 2 rounds with findings. The older plan `features/review-converges` names `test_the_third_round_with_findings_asks_whether_the_part_is_needed`, so that test keeps its name and now asserts the question at rounds 2 and 3; both round tests, 2 passed. hook_work against develop on an installed project at 93d4c9fe1, the only commit that changes hook code: pre-push, session and guard "counts head <= base: yes" with CPU inside the control band; stop found nothing to check. Not checked: the full suite (CI runs it).
Retro: (1) the round test needed two review rounds to reach the issue's case, as a fix to cited files only gives a closing round, where new points do not count → None — the test now sets up the open round, and the plan's Same cause records how rounds count.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call is added.

Delivery target: Merge
Delivery: Pending — required remote proof.
