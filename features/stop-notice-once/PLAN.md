# Hold the end of a turn once for an unfinished plan, not again while nothing changed

Status: Complete

## Outcome + scope

The end-of-turn check holds a turn when a Draft plan has no valid handoff. In a session that changed plans alone, it now holds one turn for each notice on each base and state of the files. When the next end of turn finds the same notice, the same base and the same files, the notice is shown and the turn ends. Any change to a file holds a turn again, and so does a plan that was valid in between. A session that changed code is held on every turn, as before. Non-goals: which plans are unfinished, the wording of the notice itself, the Ready and Complete checks, and a session that has no record.

## Sources + coverage

Sources: the maintainer's request in session to fix Hard Eng faults that cost time without loosening a rule, read in full, and one report from an installed project: while a Draft plan waited, the end-of-turn check gave "Planning incomplete" on ten turns in a row, and each one forced a reply with no progress.
Reviewer: N/A — one decision with a stated state and two cases that must still hold the turn.
Deliverables: None

- The same notice for the same files holds one turn only: In scope — An unchanged stuck plan holds one turn and then only says so
- A change holds a turn again: In scope — An unchanged stuck plan holds one turn and then only says so
- Changed code is never let go without a check: In scope — A stuck plan beside changed code holds every turn
- A plan that was valid in between starts again: In scope — A plan that was valid in between holds a turn when it is stuck again
- A commit that moves the base is a change: In scope — The same notice on another base holds a turn again
- The later notice still carries the update note: In scope — The repeated notice carries the update note like every other answer that holds no turn
- No record, no memory: In scope — A stuck plan holds every turn of a session that has no record

## Repository context

Owners:
- `.hooks/agent_hooks.py` (`completion`) is the end-of-turn check. It asks `plans.planning_feedback` for the notice and whether a plan is unfinished.
- `.hooks/settings_merge.py` already owns `paused_turn`, which says when the end of a turn is not held. `planning_hold` (new) sits beside it and gives the answer for an unfinished plan.
- The session record under `.hard-eng/` already keeps what a session has seen: the base, the files at its start, the decisions shown and the last passing check.

Same cause: `completion` returned a block whenever a plan was unfinished and kept no memory of it. The host allows one forced reply for each user turn, so a plan that stayed unfinished over ten turns forced ten replies. Nothing new was said after the first. Searched `completion` and `checked_changes` for other blocks: a failing code check is run again and holds every turn on purpose, because the code is still wrong and a new run can find more. The planning block is another kind: it runs no check, and its notice for the same plans is the same text.
Single source: `planning_hold` builds both answers, the block and the plain notice, so the wording of the block lives in one place. `planning_clear` beside it ends the memory.

How it decides:
- The mark is a hash of the notice text, the session base and every changed file with its content hash. It is stored in the session record as `planning_notice`.
- Same mark as stored, and the session changed plans alone: the notice is shown with "Said before, and nothing changed since; the plan is still not ready", with the update note that every such answer carries, and the turn is not held.
- The session changed a file that is no plan: the turn is held every time. No check has run on that file, since the planning block comes before the code check.
- Another mark, or none stored: the turn is held as before, and the mark is stored.
- An end of turn with no unfinished plan removes the mark.
- No session record: the turn is held each time, as before.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for such faults to be fixed without loosening a rule.

## Acceptance + steps

- [x] An unchanged stuck plan holds one turn and then only says so → `tests/test_planning_handoffs.py::test_an_unchanged_stuck_plan_holds_one_turn_and_then_only_says_so`
- [x] A stuck plan beside changed code holds every turn → `tests/test_planning_handoffs.py::test_a_stuck_plan_beside_changed_code_holds_every_turn`
- [x] A plan that was valid in between holds a turn when it is stuck again → `tests/test_planning_handoffs.py::test_a_plan_that_was_valid_in_between_holds_a_turn_when_it_is_stuck_again`
- [x] The same notice on another base holds a turn again → `tests/test_planning_handoffs.py::test_the_same_notice_on_another_base_holds_a_turn_again`
- [x] The repeated notice carries the update note like every other answer that holds no turn → `tests/test_agent_hooks.py::test_reply_end_never_reaches_github_or_blocks_on_freshness`
- [x] A stuck plan holds every turn of a session that has no record → `tests/test_planning_handoffs.py::test_a_stuck_plan_holds_every_turn_of_a_session_that_has_no_record`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`108c22de8`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- An agent can end a turn with a plan that is still unfinished, after it was told once, when the session changed plans alone. It could do that before as well: the host allows one forced reply for each user turn. The Ready and Complete checks, the push check and `ship` still refuse the plan.
- A host that drops a notice which holds no turn shows nothing on the later turns. The first notice of each state still holds the turn there.
- The mark covers the changed files of the session. A change outside the repository, such as an answer from the user in chat, does not change it; the agent then acts on that answer and edits the plan, which does.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the new test failed on the second end of turn, which still held the turn. After the change it passes, and so does the test that a session with no record is held each time. The four test files of the end-of-turn check and the plan handoffs passed, 186 of 186. Review round 1 gave four findings, all taken, with 5 test cases that failed first: the repeat let a session with changed code end its turn although no check had run on that code; the mark left out the session base, so a commit that moved the base looked like no change; the mark stayed after the plan had become valid, so the same notice later held no turn; and the repeated notice dropped the update note. One sentence of this plan was wrong as well, on how a failing code check is remembered, and is corrected above. After the fixes the five test files of the end-of-turn check pass, 295 of 295. CI then failed one test that those five files do not hold: a clean end of turn loaded `hashlib`, because the new code imported it at the top of its module. The import now sits inside `planning_hold`, and the three test files of the hooks pass, 228 of 228.
E2E: N/A — no interactive journey; the tests call the real end-of-turn check on a real Git repository with a real session record.
Real service: N/A — the change calls no outside service.
Retro: The check for failing gates already remembered what it had seen, and the planning block beside it did not. When a hook can hold a turn, ask what new fact the second hold gives; if none, it is noise that trains the agent to answer by rote.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
