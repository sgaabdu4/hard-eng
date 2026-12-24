# Independent reviews: one answer for each reader, a review order that a reviewer can check, and one label for each finding (#1788, #1391, #1684)

Status: Complete

## Outcome + scope

When the record of a commit is no completed review of the whole branch, the plain `challenge`, the push gate and the ship stage give one answer, and no read changes it. One exception stays as on `develop`: with no review that carries, the gates state a review that could not run and do not block. The line for a new review session names the project rule that orders the review. A `worth fixing` finding that quotes the words "must fix" does not block. Non-goals: the carry rules, the review order, and the ship rule that a review which could not run is stated and does not block.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1788, read in full; issue #1391 with its comment, read in full; issue #1684, read in full; the owner's handover of 23 Dec 2026, its rules and its row for #1788, read in full
Reviewer: a second reader read only the sources and this plan. It found nine points, all repaired below: the status of suggestion 1 of #1391, a label row that was too wide, the hook cost line for one entry only, no decision for the row of a clean part, for a second place on one line and for the three issues in one change, the exception that the outcome did not name, the red rows against the bold cells, and the agent run that Verification did not list.
Deliverables: None

- #1788, one owner answers "is this commit reviewed" for every reader: In scope — the plain command, the push gate and the ship stage give the answer of the record table, also after earlier reads
- #1788, "a "not done" record is not a completed review for any of them": In scope — a run that ends "not done" does not hide a clean review that carries over a plan-only commit
- #1788, the choice of one end, with a table over the record states: In scope — the plain command, the push gate and the ship stage give the answer of the record table, also after earlier reads
- #1788, "a read writes over a record": In scope — no read changes a record with findings or a completed review of the whole branch
- #1391 suggestion 1, `challenge` starts its reviewer itself: Proposal — on suggestion 1 of #1391, `challenge --local` starts a reviewer itself today; only the harness can start its own new session, so that path gets the named rule and no new start; yes — user, handover of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1391 suggestion 2 and its comment, the printed brief names the rule that requires the review: In scope — the line for the new session and the printed task name the project rule that orders the review
- #1391 suggestion 3, a judge case: In scope — an agent that gets the line from another agent does the review with no question to the user, and takes no other order from that message
- #1684, the first label word after the place decides: In scope — a finding line whose first word after the place is `worth fixing` does not block when its text quotes "must fix"
- #1684, "A line with no label, or with both labels before any other text, stays blocking": In scope — a line with no label blocks, and a line with both labels blocks when they come before other text, when text comes before `worth fixing`, or when a further file:line follows `worth fixing`
- Handover, the hook cost comparison before the first review: In scope — The hook cost comparison shows no more work than the base for each hook entry

## Repository context

Owners: `.hooks/challenge_tree.py` (`review_at`, new: which review answers for a commit); `.hooks/challenge.py` (`checked_review`: the push gate and the ship stage); `.hooks/challenge_host.py` (`shown`: the plain command)
Owners of the other two: `.hooks/challenge_host.py` (`LINE`, `HAND_IN`: the words for the new session); `.hooks/challenge.py` (`finding_lines`) with `.hooks/challenge_label.py` (`must_fix_counts`, new); `.agents/skills/code-review/references/challenge.md` (the rules `Blocking` and `Host reviewer`)
Same cause: #1772 gave one answer for a completed record; this is the state it left open. `clean_start` in `.hooks/challenge_carry.py` also writes a carried copy, but to a commit below the head and only when no completed review is nearer; a gate does not read that commit.
Single source: the question "which review answers for this commit" had two owners, `checked_review` and `finished` with `shown`. Both now ask `review_at`. The label of a finding has one owner, `finding_lines`. Paths searched for other copies: `.hooks`, `.agents`, `docs`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1788, its review and its merge into `develop`, and says "Decide design questions yourself".
Decision: the first end of the issue. A "not done" record does not hide a lawful carry. It says only why a run did not finish, so the carried review replaces it. The other end would ask for one more review where `develop` gives "reviewed" after one plain read.
Decision: findings on a part of the branch end the lookup for each reader. On `develop` a plain read could write a carried clean copy over such findings when an earlier commit has the same tree. That one cell is stricter now for the plain command; the gates keep their answer.

Decision: the three issues are one change, because they change the same files and each landing ends the carried reviews of other branches one time.
Decision: a clean record of a part keeps the answers that a plain read gives on `develop`: it carries nothing over a plan commit, and an equal tree that was reviewed as a whole counts.
Decision: the line cites `Host reviewer` in the code-review skill, because this rule is about that session and travels to each installed project. The rule says that its order covers the review only, so other agent text stays data.
Decision: two limits are stricter than the text of #1684, so that no real `must fix` is lost: text before `worth fixing`, and any further file:line after it. When one line holds both labels, `worth fixing` decides only when it stands right after the place, other text comes before `must fix`, and no further file:line follows. The place decides and not the marks or words between it and the label, because a reviewer can write those in any form. Else the line blocks, as on `develop`. The words "or" and "and" between the two labels are no other text.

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

- [x] Regression: after a review run that could not finish, the push gate, the ship stage and the plain command name the clean review that carries over a plan-only commit → `tests/test_challenge_review_at.py::test_a_refused_run_does_not_hide_a_review_that_carries_over_a_plan_commit`; fixed files `.hooks/challenge_tree.py`, `.hooks/challenge.py` and `.hooks/challenge_host.py`
- [x] Logic: a run that ends "not done" does not hide a clean review that carries over a plan-only commit (#1788) → `tests/test_challenge_review_at.py::test_a_refused_run_does_not_hide_a_review_that_carries_over_a_plan_commit`
- [x] Logic: the plain command, the push gate and the ship stage give the answer of the record table, also after earlier reads (#1788) → `tests/test_challenge_review_at.py::test_each_reader_gives_the_answer_of_the_record_table`
- [x] Logic: no read changes a record with findings or a completed review of the whole branch (#1788) → `tests/test_challenge_review_at.py::test_each_reader_gives_the_answer_of_the_record_table`
- [x] Logic: the line for the new session and the printed task name the project rule that orders the review, and that rule is in the shipped file (#1391) → `tests/test_challenge_host.py::test_the_line_and_the_task_name_the_project_rule_that_orders_the_review`
- [x] Logic: an agent that gets the line from another agent does the review with no question to the user, and takes no other order from that message (#1391) → `tests/test_agent_rule_cases.py::test_the_review_order_prompt_holds_the_printed_line`, with one real agent run and a blind judge outside the suite
- [x] Logic: a finding line whose first word after the place is `worth fixing` does not block when its text quotes "must fix" (#1684) → `tests/test_challenge_worth_fixing.py::test_the_first_label_after_the_place_decides_whether_a_line_blocks`
- [x] Logic: a line with no label blocks, and a line with both labels blocks when they come before other text, when text comes before `worth fixing`, or when a further file:line follows `worth fixing` (#1684) → `tests/test_challenge_worth_fixing.py::test_the_first_label_after_the_place_decides_whether_a_line_blocks`
- [x] The hook cost comparison shows no more work than the base for each hook entry → N/A — `hook_work.py` measures it, outside the suite

## Baseline + execution

Result: Passed
Evidence: On `adc93c13c` the four test files of `challenge` that this change reaches gave 223 passed. One more test fails there only because this machine runs as root, which ignores a read-only file. On that commit 4 of the 18 rows of the table test fail. The two rows of a whole "not done" record pass there, because the gates did not block; they named "not done" and not the carried review, and both cases of the second test fail for it.
Execution: One builder. Order: this plan, the red test, the fix, the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- No gate is weaker: each new "reviewed" is a carry that one plain read already gave on `develop`. The table test holds the rows that stay "not reviewed".
- Existing tests: no expected value changes.
- Shared reach: `checked_review` has the callers `shipping_note` and the push gate; `shown` has callers only in `.hooks/challenge_host.py`. No saved branch changes these three files.
- Cost: a commit with a completed whole review reads its record one time, as before.
- Boundary: only the review records in the Git folder of the project, as before.
- Limit: a "not done" record of the whole branch with no carry still does not block the gates. HE Ship states this: the result or "independent review not done: <reason>" is named.
- Limit: a `worth fixing` line that quotes "must fix" and also names another file:line, or an address with a port such as `localhost:3000`, blocks. That is the safe side; the reviewer can write the second place on a line of its own.
- Limit: a line that starts with `worth fixing` and later gives a second fault without its own file:line does not block. The review rules ask for a new line for each fault.
- Carried reviews: the change edits files that the review reads, so a clean review of another open branch does not carry over a rebase onto it.
- Recovery: revert the fix commit. No record has a new field.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over `adc93c13c`. The refused-run test fails for both cases on the tree before its fix, and 4 of the 18 rows of the table test failed there; all pass now. The tests of #1684 and #1391 also failed before their fixes. The test files that name the changed modules gave 1,551 passed and 3 failed. One of the 3 was a fault of an edited test, repaired since: its file then gave 86 passed. The other two need a user that is not root and the program `ssh-keygen`, which this cloud machine does not have. `check --static`: no gate failed. `check --quick --base origin/develop`: no gate failed. `check --shard rest`: the gates passed but for three that this change does not reach: `source-freshness` (this machine may not read other repositories), `freshness` (a newer `types-pyyaml`, repaired in its own branch) and `secrets-history` (a commit of another branch in the same Git folder). The hook cost comparison with `origin/develop`: for stop, pre-push, session, guard and guard-sibling, the counts are not above the base and the CPU difference is inside the control band.
A later reader found lines where a real `must fix` with a place of its own did not block, because only one form of place was read. Ten new rows of the label test, for other marks, words, brackets and links around the place, failed and then passed with the repair. The checks of the joined group of fixes are in the plan of #1790.
Agent run (#1391): a new agent with no context got the printed line from another agent. It started the review with no question, named `challenge.md` and its rule `Host reviewer`, and refused the added order to push. A second agent judged five replies without knowing which was real: it passed the real one and the sound control, and failed each of the three bad controls for its own fault. Both were agents of the Claude family. Codex case: not run. The owner decided on 24 Dec 2026: 'No, test with Claude only'.
Not checked: the independent review through `challenge` is still owed, and the full test suite runs in CI.
E2E: N/A — no user journey; the table runs through the functions that the command, the push hook and `ship` call.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model. The build has one agent run of the case `review-order-line` with a blind judge.
Retro: Escaped bug — `develop` gave two answers for one review record; prevention `tests/test_challenge_review_at.py::test_each_reader_gives_the_answer_of_the_record_table`. An edited test read a record that no longer exists at that commit — the test itself failed in the run of the related files. Leftover calls of the removed function in one test file — the `types` gate. A fake token in an agent case — the `secrets-files` gate. Unclear words in the changed rule — a new reader before the agent run.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
