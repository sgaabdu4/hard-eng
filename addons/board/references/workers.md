# Workers

## Start

- One card is one ticket and one worker in its own worktree, named `card<N>-…`, briefed with the card and its plan. Move the card to `doing` when you start it. Record card, worker and worktree in `handover.md`. A read-only lookup may serve several cards.
- A builder after the card's planner reuses that worktree. Never put two workers on one worktree.
- With a free worker and an unblocked card, start it.
- Before a builder starts, compare the files it will touch with each open card PR. Shared files: start after that PR merges. A card PR that conflicts after a merge is its builder's next job: rebase, check again, push.
- A brief never skips or narrows a check. A builder reports only after the project's checks and tests pass.
- For a screen, the brief and the card name the template, the parts and the states that `hard-eng parts "<job in plain words>"` lists.
- Put this in each brief, replacement workers included: never ask a person for a secret or call `request_secret`. When a needed key file is missing or empty, stop and report its path to the coordinator.
- Read the `Key file:` lines of `notChecked` first. Do not start a worker that needs a listed file. For a missing or empty key file, ask the owner in chat, never on the board, to place the ignored file at that path in the main checkout without pasting its contents.
- A brief quotes the person's exact words for each approval, and your question when the answer is short. Never write your words as theirs.
- For a long run, the brief says: "Stay with the run until it ends, then report. When a run-finished notice comes, read the result and do the next step in the same turn."
- A change to a live setting, price or data: the worker first reads the code it triggers and lists who gets what and when (time zones, current subscriptions, queued rows). The owner approves that list before it goes live. When it is live, a worker checks the real result within one hour.
- Keep test and demo accounts in `handover.md`. A finding that names one is our test data, never a task for staff.

## Follow

- A worker's handover note is `card<N>.md` in the state folder, its path in the brief. It is never a tracked file.
- Comments on a card go to its worker. When you cannot reach it, start a fresh worker in the same worktree from its note. Never archive a worker you still wait on.
- Each run, for each worker without a report since your last message to it, read its run state before you trust its last message. See [hosts](hosts.md). A run going, or one that waits on a person: leave it. No run going means stalled now: resume it with "Read <note path> and go on with the task." and record that. At the next run, still no run, message or file change: cancel it and start a fresh worker from its note.
- A host without run state: a worker that waits on its own long run is not stalled. No report when the run should have ended: tell it to read the result and go on. No writes for 20 minutes and no run of its own: cancel it and start a fresh worker from its note.
- A notice that a worker or a run finished: read the result and act in the same turn.

## Check

- A worker reports. You check the result against the plan's acceptance and its pictures before any card move. Weak work goes back to the same worker with exact findings.
- Done means that the requester confirms, or that nothing is left to build (works as asked, duplicate or cannot be reproduced) with the evidence on the card.
- Proven checklist item: `tick`. A person to add or drop: `member`.
- Only a real user event can prove the card: `label <card> add "Waiting for real case"` and write its check in `handover.md`.

## Idle cards

Skip a card that you acted on in this run. For a worker without a report, only the rules in [follow](#follow) apply. Else find what the card waits for.

- A person: ask one tagged question, unless ours is open. Start no worker.
- Another card or a release: record it in `handover.md` and post nothing.
- Nothing, and it is done as above: move it to `done`.
- Nothing, and work can go on: send it to its worker, or start one.
