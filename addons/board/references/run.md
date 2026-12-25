# One coordinator run

## Order

1. Do the schedule check of this host in [hosts](hosts.md). Run `probe` when it has not passed in this session, or the skill or `trello.json` changed since. A wrong account or a missing list: stop and report.
2. Run `check`. When it prints `heldElsewhere`, [stop this host](state.md#another-machine-holds-the-claim) and end. Any other `skipped`: end. Read `handover.md` in the state folder. Act on every item of every [list](lists.md) before anything else. Only `idle` cards wait for step 4.
3. Check project health, below.
4. Start, follow up and review [workers](workers.md).
5. Update `handover.md`, [report](posts.md#report-to-the-owner), then run `finish <runId>`.

`check` refuses a worktree and an old copy of this skill. It never switches or pulls a branch, and you do not either. See [why check stops](state.md#why-check-stops).

## Project health

- The error tracker is the one in `trello.json`, or the project's own error tool. Either counts. With `errorTracker`, `check` lists the issues in `unresolvedErrors`. Else read the list in that tool. With neither, say "no error tracker" in the report. With an error tool, the `notChecked` line about a missing tracker is no gap.
- Each listed issue needs one line in `handover.md` until it is resolved: `<issue id> card <N>: <state>`. The line starts with the issue ID and names an open card. Its owner is a card with a started worker, or with proof that waits for the resolve. A card that waits for a free worker is not an owner yet.
- An issue without an owner: triage it now and make its card. A real bug gets a worker that fixes it. Noise gets a worker that stops it at its source. A security fault also gets a security review. For an unclear issue, a worker reads code and logs. When it cannot tell, ask on the card for the details.
- `reopen` is true when an owned issue came back, or was seen again while it waited for the resolve. Move its card back to `doing`, write `seen <lastSeen>` on its line, and tell or start its worker.
- Write `waits for resolve` as the state when the proof waits. Resolve only with proof: the fix is live in each environment that reports the issue, and no event came since. When your tools cannot resolve it, ask the owner once, with the proof, and record the ask.
- `unresolved` above the number of listed issues: tell the owner the count.
- A failed CI run: read the first failure and hand the fix to a worker.
- Finished branches that are not released yet: start one release worker. See [release](release.md).
- A background job that stopped, paused or fell behind: tell the affected people at once, and make a card.
