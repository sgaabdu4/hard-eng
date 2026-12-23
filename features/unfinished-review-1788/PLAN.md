# A review record that is not done gives each reader one answer (#1788)

Status: Ready

## Outcome + scope

When the record of a commit is no completed review of the whole branch, the plain `challenge`, the push gate and the ship stage give one answer, and no read changes it. Non-goals: the carry rules, the review order, and the ship rule that a review which could not run is stated and does not block.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1788, read in full; the owner's handover of 23 Dec 2026, its rules and its row for #1788, read in full
Reviewer: N/A — the issue is one short text, and each of its points has a row here.
Deliverables: None

- #1788, one owner answers "is this commit reviewed" for every reader: In scope — the plain command, the push gate and the ship stage give the answer of the record table, also after earlier reads
- #1788, "a "not done" record is not a completed review for any of them": In scope — a run that ends "not done" does not hide a clean review that carries over a plan-only commit
- #1788, the choice of one end, with a table over the record states: In scope — the plain command, the push gate and the ship stage give the answer of the record table, also after earlier reads
- #1788, "a read writes over a record": In scope — no read changes a record with findings or a completed review of the whole branch
- Handover, the hook cost comparison before the first review: In scope — the hook cost comparison shows no more work than the base for the push gate

## Repository context

Owners: `.hooks/challenge_tree.py` (`review_at`, new: which review answers for a commit); `.hooks/challenge.py` (`checked_review`: the push gate and the ship stage); `.hooks/challenge_host.py` (`shown`: the plain command)
Same cause: #1772 gave one answer for a completed record; this is the state it left open. `clean_start` in `.hooks/challenge_carry.py` also writes a carried copy, but to a commit below the head and only when no completed review is nearer; a gate does not read that commit.
Single source: the question "which review answers for this commit" had two owners, `checked_review` and `finished` with `shown`. Both now ask `review_at`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1788, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the first end of the issue. A "not done" record does not hide a lawful carry. It says only why a run did not finish, so the carried review replaces it. The other end would ask for one more review where `develop` gives "reviewed" after one plain read.
Decision: findings on a part of the branch end the lookup for each reader. On `develop` a plain read could write a carried clean copy over such findings when an earlier commit has the same tree. That one cell is stricter now for the plain command; the gates keep their answer.

### Record table

The branch has a clean review of an earlier commit. "Part" is a record that does not cover the whole branch. **Bold** marks a cell where `develop` gives different answers before and after a plain read.

| Record of this commit | Earlier review carries: plan commit | Earlier review carries: equal tree | It does not carry |
| --- | --- | --- | --- |
| none | reviewed | reviewed | not reviewed |
| not done, whole | **reviewed** | **reviewed** | plain: not reviewed; gates: state "not done" and do not block, as on `develop` |
| not done, part | **reviewed** | **reviewed** | not reviewed |
| findings, part | not reviewed | **not reviewed** | not reviewed |
| findings, whole | blocks until each point is answered | the same | the same |
| clean, part | not reviewed | **reviewed** | not reviewed |
| clean, whole | reviewed | reviewed | reviewed |

## Acceptance + steps

- [ ] Regression: after a review run that could not finish, the push gate, the ship stage and the plain command name the clean review that carries over a plan-only commit → `tests/test_challenge_review_at.py::test_a_refused_run_does_not_hide_a_review_that_carries_over_a_plan_commit`; fixed files `.hooks/challenge_tree.py`, `.hooks/challenge.py` and `.hooks/challenge_host.py`
- [ ] Logic: a run that ends "not done" does not hide a clean review that carries over a plan-only commit (#1788) → `tests/test_challenge_review_at.py::test_a_refused_run_does_not_hide_a_review_that_carries_over_a_plan_commit`
- [ ] Logic: the plain command, the push gate and the ship stage give the answer of the record table, also after earlier reads (#1788) → `tests/test_challenge_review_at.py::test_each_reader_gives_the_answer_of_the_record_table`
- [ ] Logic: no read changes a record with findings or a completed review of the whole branch (#1788) → `tests/test_challenge_review_at.py::test_each_reader_gives_the_answer_of_the_record_table`
- [ ] The hook cost comparison shows no more work than the base for the push gate → N/A — `hook_work.py` measures it, outside the suite

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c` the four test files of `challenge` that this change reaches gave 223 passed. One more test fails there only because this machine runs as root, which ignores a read-only file. The new table test gives 4 failed rows of 18 on that commit.
Execution: One builder. Order: this plan, the red test, the fix, the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- No gate is weaker: each new "reviewed" is a carry that one plain read already gave on `develop`. The table test holds the rows that stay "not reviewed".
- Existing tests: no expected value changes.
- Shared reach: `checked_review` has the callers `shipping_note` and the push gate; `shown` has callers only in `.hooks/challenge_host.py`. No saved branch changes these three files.
- Cost: a commit with a completed whole review reads its record one time, as before.
- Boundary: only the review records in the Git folder of the project, as before.
- Limit: a "not done" record of the whole branch with no carry still does not block the gates. HE Ship states this: the result or "independent review not done: <reason>" is named.
- Recovery: revert the fix commit. No record has a new field.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the build has not run.
E2E: N/A — no user journey; the table runs through the functions that the command, the push hook and `ship` call.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
