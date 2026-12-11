# A Trello move refuses a picture caption over Trello's name limit before any call

Status: Complete

## Outcome + scope

`trello.py move` sends each `--shows` text as the name of its picture attachment, and Trello refuses a name over 256 characters with a 400 error. The move checks now refuse such a text first, so a dry run finds it and a real run stops before any Trello write. Non-goals: shortening the text for the agent, and other Trello limits.

## Sources + coverage

Sources: a consumer project's coordinator message of 11 Dec 2026, read in full.
Reviewer: N/A — one source; its one point is the acceptance line below.
Deliverables: None

- A dry run checks the attachment name length: In scope — A move refuses a shows text over 256 characters before any Trello call

## Repository context

Owners: `trello_board.commands.check_move_args` checks the move arguments before any call; `attach` sends each caption as the attachment name.
Same cause: N/A — no other command sends a caption that the agent writes; other uploads use the file name.
Single source: the limit is Trello's documented one, "The name of the attachment. Max length 256." (its REST API spec, POST /cards/{id}/attachments).

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults; client threads first.

Review declined: .agents/skills/trello-coordinator/scripts/trello_board/commands.py:415 tests/test_trello_board.py:438 check the captions before the first Trello request :: a dry run reads the card from Trello in any case, so with Trello down it fails either way; the check comes before every write, and the order changes no outcome.

## Acceptance + steps

- [x] A move refuses a shows text over 256 characters before any Trello call → `tests/test_trello_board.py::test_a_move_refuses_a_shows_text_over_the_trello_name_limit`: failed before the fix (the dry run passed 257 characters), passes after it; after review round 2 the refusal names the caption by its place, not its words, since the privacy check has not read it yet.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, this branch with the new test and no fix: the 257-character case passed the dry run.
Execution: The task owner, this session.

## Risks + recovery

N/A — one more argument check before any call; a text that Trello takes is never refused. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a command refuses one argument.

## Verification

Result: Passed
Evidence: `tests/test_trello_board.py` passes.
E2E: N/A — an argument check, proved by a test of the real `move` entry with a fake Trello.
Real service: N/A — the check runs before any call; the limit comes from Trello's API spec.
AI calls: N/A — no AI call.
Retro: no repeat failure; a dry run planned the call without the limit that Trello applies.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
