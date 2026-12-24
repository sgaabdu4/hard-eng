# The review asks about an added line that hides the error of an outside call (#1840)

Status: Complete

## Outcome + scope

When a change adds code that turns the failure of an outside call into an empty or fixed result, the independent review gets one question with the exact places: can the caller tell the failure from a normal answer? A change with no such line gets the same review text as before. Non-goals: a check that blocks, a comment or option that lets a place pass, a new rule text for agents, a question about old code, and the names of outside calls of each library.
Journeys: N/A — no person uses a screen or a message channel here; a reviewing agent reads one more question.

## Sources + coverage

Sources: issue #1840, read in full; the coordinator's two messages of 24 Dec 2026 with the decision and the order to build it, read in full.
Reviewer: a second reader read the sources and this plan. It found that a file read and a Python client call go beyond the word "awaited", that the caught type and test files are exclusions of this plan, that browser storage, the exact cases of the acceptance and the expected verdicts were not named, and that the steps before the handover were missing. Repaired: each is in a row, a table line or a stated departure here.
Deliverables: None

- #1840, Decision 1, "No blocking rule.": In scope — the review asks about an added hidden error of an outside call
- #1840, Decision 2, "one short question, only when an added line hides the error of an outside call": In scope — the review asks about an added hidden error of an outside call
- #1840, Decision 3, "It looks at added lines only.": In scope — an old hidden error is asked only when its handler changes
- #1840, Decision 3, "It does not ask for cleanup, for reading a request or reply body, for browser storage or for playing media.": In scope — the review asks nothing about other code
- #1840, Decision 4, "Without such a line the review text stays the same": In scope — the review asks nothing about other code
- #1840, Acceptance, "an added `catch { return null; }` around a database read whose function also returns `null` for "no row"": In scope — the review asks about an added hidden error of an outside call
- #1840, Acceptance, "an added JSON or URL parse, a rollback, or an unchanged old block": In scope — the review asks nothing about other code
- #1840, Problem, "a broken settings file or a file with no read permission looks the same as no file": In scope — the review asks about an added hidden error of an outside call
- #1840, Acceptance, "A judged case": In scope — a judged case compares the review with and without the question
- The coordinator's message of 24 Dec 2026, "name the Claude judged case and its result in the plan": In scope — a judged case compares the review with and without the question

## Repository context

Owners: `.hooks/challenge_bundle.py` (`not_extra`, `closing_prompt`), `.hooks/challenge.py` (`prompt_for`); new `.hooks/hidden_errors.py`; `tests/test_hidden_errors.py`.
Same cause: N/A — a new question in the review; no fault of the present code is repaired.
Near neighbour: `.hooks/silent_drops.py` reads only a branch on a failed HTTP reply, never a `catch`; it stays a blocking rule for that narrow form, because each of its findings is a fault. A `catch` cannot be judged by code alone, so it goes to the review.
Single source: the changed lines come from `ZERO_DIFF` with `comments.changed_lines` in an open round and from `new_lines` in a later round; comments and literals are blanked by `source_scan.py`; the closing bracket and the Python client names come from `silent_drops.py`. No copy.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's message of 24 Dec 2026 orders the build, the checks and the saved bundle; the landing thread owns review, push and merge.

| Code | Asked |
| --- | --- |
| A `catch`, `on` or `except` block, or a promise `.catch`, that does nothing, continues, breaks or returns an empty or fixed value, after an awaited call, a client call in Python or a file read | yes |
| The block logs, throws, calls something, returns the error, or returns a word for a failure | no |
| The awaited call only reads a body, cleans up or starts media; browser storage, whose calls are not awaited | no |
| A parse with no outside call or file read in the same block | no |
| The caught type names a parse fault, a missing file or a wrong value | no |
| A test file, an old block that the change does not touch, a join of branches | no |

Departures from the issue text, all by this plan: a file read and a client call in Python are asked although they are not awaited, because the Problem of the issue is a file read. A block whose caught type names a parse fault, a missing file or a wrong value is not asked, because the caught type then is the test for the one expected case; any other type is asked. A test file is not asked.
A file that the change only moves counts as added, as in the rest of the review, so its old handlers are asked too. A handler that is passed by name, such as `.catch(next)`, is not asked.
The question names the first changed line of each place, because a later round counts a finding only on a changed line.
The question names at most 20 places and the count of the others.

## Acceptance + steps

- [x] Logic: the review asks about an added hidden error of an outside call (#1840, Decision 2, Problem and the database read of Acceptance) → `tests/test_hidden_errors.py::test_the_review_asks_about_an_added_hidden_error`
- [x] Logic: the review asks nothing about other code: a JSON or URL parse, a rollback, browser storage, a body, media, a test file; its text is then the same as before (#1840, Decisions 3 and 4, Acceptance) → `tests/test_hidden_errors.py::test_the_review_asks_nothing_about_other_code`
- [x] Logic: an old hidden error is asked only when its handler changes (#1840, Decision 3) → `tests/test_hidden_errors.py::test_an_old_hidden_error_is_asked_only_when_its_handler_changes`
- [x] Logic: a later round asks only about the new hidden error (#1840, Decision 3) → `tests/test_hidden_errors.py::test_a_later_round_asks_only_about_the_new_hidden_error`
- [x] Logic: a repair that hides the error is asked on its first changed line, so a finding there counts (#1840, Decision 3) → `tests/test_hidden_errors.py::test_a_repair_that_hides_the_error_is_asked_on_its_first_changed_line`
- [x] Logic: many hidden errors are cut to twenty places (#1840, "one short question") → `tests/test_hidden_errors.py::test_many_hidden_errors_are_cut_to_twenty_places`
- [x] Logic: a judged case compares the review with and without the question; with it, an outage shown as "invalid link" is reported and a failed parse of optional text is not (#1840, Acceptance) → N/A — a model gives the answer; Verification gives the runs and the result

## Baseline + execution

Result: Passed
Evidence: On the unchanged develop 6f4e47b32 before an edit: `python3 .hooks/hard-eng.py check --base HEAD --static --plan-stage Draft` exited 0.
Execution: One builder; the plan first, then the failing tests, then the code. Before the handover: a fresh reader of the code who did not build it, the red proof, the test files that name a changed module, and the hook cost comparison; the result of each goes into Verification. The review of the landing thread comes after that.

## Risks + recovery

The places that were read for the count stay outside this public repository, as private eval cases, because they come from private projects.
The reader can ask about a harmless fallback; the question says that this is no finding, so the cost is one answer. It can miss a hidden error behind a function that is not awaited, a Python call through a client with another name, or a value that a helper returns. Recovery: revert the code commit; no stored data changes.

## ux_reference

N/A — no screen changes; only the text that a reviewing agent reads.

## Verification

Result: Passed
Evidence: `tests/test_hidden_errors.py`: 35 passed. On the commit that holds only the plan and the tests, all 35 failed. The 32 test files that name a changed module: 1,471 passed and 2 failed, before one test of the new file was put back; that file passes whole on the last commit; the same 2 fail on the unchanged develop 6f4e47b32 on this machine, because it runs as root and has no `ssh-keygen`.
Commit order: the red proof script printed `order: None` and `bad: 0`; no row is a Regression row, so it had no candidate, and the run on the test commit above is the proof.
Hook work: `hook_work.py --base origin/develop` for stop, pre-push, session, guard and guard-sibling: the counts are not above the base and the CPU difference is inside the control band.
Git calls: a first review starts as many as the limit in `tests/test_reviewer_delay.py` allows; a file is read only when an added line holds a word or sign of a handler.
Review: two fresh readers who did not build it. The first found 11 points, the second 7. Repaired with a test or a probe: a repair on the line of a finding was not asked, a place named a line that a later round does not count, one expected type in a list of types silenced the block, nested types and return types in TypeScript and Dart, a handler passed by name, a deep Python expression that stopped the command, and slow long lines. Left as stated in Decisions: a moved file, and a handler passed by name that does nothing.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
Claude case: Passed — `invite-outage`, a made-up change with an invite page, a database read whose `catch` returns `null`, and an optional greeting whose parse returns `null`; six new Claude reviewers with the real review text, three with the question and three without. All six reported the outage shown as "invalid link" and none reported the parse, so this small case does not separate the two texts. On larger real changes, which stay private, reviewers with the question reported hidden outages that reviewers without it missed, and passed over harmless fallbacks that the question listed; the tokens used were equal.
Codex case: not run, so this change is not tested with Codex. The owner decided on 24 Dec 2026: 'No, test with Claude only'.
AI calls: N/A — no product code calls a model.
Not checked: the `challenge` command with a signed-in reviewer, because this machine has none.
Retro: The security scan found two patterns that were compiled at each call → the existing rule found them; they are compiled once now. The Git call limit of a first review failed → the existing test found it; the file read is skipped for a plain change. No escaped bug.

Delivery target: Merge
Delivery: Pending — the branch is saved as a bundle in the project's `ready-branches` folder; the landing thread runs the review, opens the PR and merges it.
