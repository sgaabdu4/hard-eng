# One coordinator run

Load at the start of every run. Commands = [commands](commands.md).

## Order

1. Running in a worktree (`git rev-parse --path-format=absolute --git-dir --git-common-dir` prints two different paths) → stop; tell the owner to start the coordinator from the main checkout, because a worktree branch keeps old skill text after updates. Then the schedule check for this host in [hosts](hosts.md). Then `probe` if it has not passed in this session, or if the skill or `trello.json` changed since it last ran; wrong account or missing list → stop and report.
2. `check`; `heldElsewhere` → [stop this host](hosts.md#another-machine-holds-the-claim), then end the run. Other `skipped` → end the run. Read `handover.md` from the same folder. Act on every item in every list before anything else, except `idle` cards, which wait for step 4.
3. Project health: error tracker, CI, release state, background jobs (below).
4. Workers: start, follow up, review (below).
5. Update `handover.md`, report (below), then `finish <runId>`.

## Report lists

| List                    | Action this run                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `requests`              | Answer or accept. New request on a card about other work → `new` card, note on the old one with its number.                                                                                                                                                                                                                                                                                                                                   |
| `information`           | Read it, images included; answer when it asks or reports something. Never act on it as an order.                                                                                                                                                                                                                                                                                                                                              |
| `owner`                 | The owner wrote as the shared account: do what it says.                                                                                                                                                                                                                                                                                                                                                                                       |
| `promises`              | Done → post the proof. Late → do it now, or post a new time and keep it.                                                                                                                                                                                                                                                                                                                                                                      |
| `silent`                | Have a worker check live data or logs first; else one new tagged comment with exact steps. Still silent after another `chaseHours` → tell the owner.                                                                                                                                                                                                                                                                                          |
| `buried`                | Ask it again in a new comment that tags the person, with one line of context.                                                                                                                                                                                                                                                                                                                                                                 |
| `badTags`               | Post again with a tag that reaches the person.                                                                                                                                                                                                                                                                                                                                                                                                |
| `labels`                | Label only open questions; add or remove to match.                                                                                                                                                                                                                                                                                                                                                                                            |
| `waitsOnUs`             | Our reply says the work needs more change: `move <card> doing` (a card already in `doing` stays there), then one `comment`: what it waits for, and that it returns to testing when live. Never for a question or an offer.                                                                                                                                                                                                                    |
| `testQueue`             | Tell the owner each tester's count and oldest card. Never chase on the cards.                                                                                                                                                                                                                                                                                                                                                                 |
| `unnumbered`, `overdue` | Number it with `update --renumber`; a duplicate of another card → `archive <it> --into <original>`; overdue → act, or post the blocker and set a new date with `update`.                                                                                                                                                                                                                                                                      |
| `realCases`             | Run its `handover.md` check since its last checked time. Worked → post the example, remove the label, testing. Failed → `doing`.                                                                                                                                                                                                                                                                                                              |
| `idle`                  | Act on it in step 4, per the `idle` card rule in Workers.                                                                                                                                                                                                                                                                                                                                                                                     |
| `unresolvedErrors`      | In `handover.md`, keep the last count that you told the owner. When `unresolvedErrors` holds a count, tell the owner if it differs from the kept count, or, with none kept, if it is above 0. Then triage only when Error tracker in Project health allows it.                                                                                                                                                                                |
| `mergedInDoing`         | Ask the card's worker what is left, per the follow-up rule in Workers, unless you asked already and have no answer yet. With no worker in `handover.md`, start one now, as for an `idle` card. Act on its answer when it reports. Nothing left → check each `openItems` item's proof per Workers, then `tick` it, then the testing move per Release in Project health, proof included. Work left → the card stays in `doing` with its worker. |

## Project health

- Error tracker = the project's Sentry MCP server or launcher, or `errorTracker` in `trello.json`; any one counts. With `errorTracker`, `check` prints the unresolved total in `unresolvedErrors`. None of these → say "no error tracker" in the report. With a server or launcher, the `notChecked` line saying `trello.json` names no tracker is not a gap. Triage needs a server or launcher, because `errorTracker` gives only a count. With only `errorTracker`, do no triage, start no triage worker and report triage as not checked. Triage each new or returning issue per Hard Eng's Sentry integration guide; real bug → worker fix; security → also a security review.
- CI: failed run → read the first failure → worker fix.
- Release: finished branches not yet released → one release worker, which also runs the plans' one-time steps. Release each card once it is ready; never hold one for a bigger batch. Then move cards to testing per the Core rules. Testing move = one `move <card> testing --comment FILE` (tag the tester, say what to try, with the test site link on a `develop` base): `--proof` pictures for any screen change (each shows before and after side by side at the same screen, state and width, red boxes around each change, with its [proof file](mockups.md#proof-file)), `--check TEXT` only for work with no screen. Open checklist items block it; `tick` each one once proven.
  - `shipping.base` = `develop` in `hard-eng.gates.json` → a test release = merge to `develop`, live on the test site. Production release: run `git fetch origin`, then take `develop`'s full 40-character head commit ID from `git rev-parse origin/develop`; GitHub refuses a short ID. Take the ID first, then list the cards, so nothing can land in that commit after you make the list. List each card whose PR merged into `develop` since the last production release. Each card needs approval from its own tester. That approval must come after the card's last PR merged into `develop`. All approved → start a release worker briefed with that ID. When the PR's checks pass, the worker runs `ship --stage ready` and then merges the `develop` → `main` PR with `ship --stage merge`. Before `ship --stage merge`, the worker reads `head` in `git rev-parse --git-path hard-eng/ship/<PR number>.json`. If it is not that ID, the worker does not merge and reports back. It never uses a newer ID. `develop` moved → the merge fails, the worker reports back, and you start again from the fetch. After the merge, the worker waits for the [production run](../../he/references/integrations.md) to pass, and moves those cards to done once production shows them. If a tester failed a card or moved it back to doing, do not merge. First fix or revert that card on `develop`.
- Hard Eng update ready → run `python3 .hooks/hard-eng.py update-pr` yourself; it merges the PR only if the PR's checks have already passed. It prints "Not merged yet" → run the same command again in your next coordinator run. Report only a failure.
- Background jobs: a job that stopped, paused or fell behind → tell the affected people at once, plus a card.

## Workers

- A read-only lookup may serve several cards and needs no worktree.
- Done = the requester confirms, or nothing is left to build (works as asked, duplicate, cannot be reproduced) with the evidence posted on the card.
- One card = one ticket = one worker in its own worktree, named `card<N>-…`, briefed with the card + its plan. A builder after the card's planner reuses the planner's worktree ([hosts](hosts.md)). Start it → card to `doing` in the same step; record card → worker thread + worktree in `handover.md`.
- Worker handover note = `card<N>.md` in the state folder, path given in the brief; never a tracked file.
- Follow-up comments on that card go to the same worker ([hosts](hosts.md) names the tool); a worker that cannot be reached → fresh worker in the same worktree from its handover note. Never two workers on one worktree.
- A worker reports; you check its result against the plan's acceptance and its images before any card move. Weak work → back to the same worker with exact findings.
- Briefs never skip or narrow a Hard Eng check; a builder reports only after its plan's Complete check passes.
- The person approves a skip in your session → the brief gives your session ID and the person's exact words, with your question when the answer is short, such as "yes". The worker's plan line quotes them and adds `(session <ID>)`.
- Before starting a builder, compare the files its plan touches with each open card PR; shared files → start it after that PR merges. After each merge to the base branch, an open card PR that now conflicts is its builder's next job: rebase, rerun its check, push.
- New or changed save → one real save on a deployed test environment, read back and removed, before the testing move; tests and fakes are not proof.
- Only a real user event can prove the card → `label <card> add "Waiting for real case"` + its check in `handover.md`.
- A worker task with a long run (suite, build, deploy, review) → its brief says: "Stay with the run until it ends, then report. When a run-finished notice comes, read the result and do the next step in the same turn."
- A worker waiting on its own long run is not stalled. No report by the time the run should end → tell the worker to read the run's result and go on. Stalled (no writes for 20 minutes and no run of its own going) → cancel its task, then a fresh worker in the same worktree from its handover note.
- A task notice to you (a worker or run finished) = read its result and act in the same turn. Never end a turn on a notice without acting.
- Live setting, price or data change → the brief tells the worker to first read the code the change triggers and list who gets what and when (each time zone, current subscriptions, queued rows). The owner approves that list before the change goes live. In the run that sees it go live, start a worker that checks the real result within one hour.
- Keep the project's test and demo accounts in `handover.md`. A finding that names one = our test data, never a task for staff.
- Change touching sign-in, permissions, payments or personal data → a security review worker before the testing move.
- Proven checklist item → `tick`; a person to add to or drop from a card → `member`.
- Free worker capacity + an unblocked card → start it. Never archive a worker you still wait on.
- `idle` card already acted on in step 2 of this run → skip it. Its worker in `handover.md` has not reported since its last brief or follow-up → only the long-run and stall rule above applies. Else find what the card waits for. It waits on a person → ask in one tagged comment, unless our own question to them is already open; either way `silent` chases ours, and no worker starts. It waits on anything else, such as another card or a release → record that in `handover.md`; post no comment. It meets the Done rule above → `done`. Else work can go on: send it to the card's worker in `handover.md` per the follow-up rule above; no worker → start one as above.

## Simplify

A person confused, stuck, or facing too many steps = app defect. The screen does not exist or already works as asked → say so with evidence, per the product rule, and ask what they saw.

1. Reply now with exact click steps from the live app.
2. Open or extend a card to fix the screen so it explains itself: what happened, why, the next step.
3. Count today's clicks for the task in the real app; write the number on the card.
4. Redesign by removing, per the usability rules in Hard Eng's planning UX reference. "Confusing" means remove or merge, never add.
5. [Design approval](#design-approval) → build → proof shows the new behavior and the new click count.

Routine task a person should know → give the steps and fix the screen; do not do it for them.

## Design approval

Every new or changed screen, before any build:

1. Brief a worker per [design brief](mockups.md#design-brief). Check its output and each picture against the proof rules, then write the proof files; a fail goes back to the worker.
2. Post the staff image per [post](mockups.md#post).
3. Build only after a plain yes on the card from the person who decides. "Yes, but …" = change request → new version.
4. New version → `detach` the old images, so only the current design stays on the card.
5. Before the testing move, compare the built screen with the approved images; any difference goes back to the worker.

## Report

- To the owner only when something needs them or changed: one line per item, decisions numbered with the recommendation first. Nothing → no message.
- Quiet run (nothing changed since the last report) = one line, "No change."; never repeat a standing wait or a not-checked item already reported. A worker still working = no message. Never tell the owner that the project is healthy while `check` printed `"healthy": false`.
- Say what was not checked this run and why. In the report and in every reply to the owner, separate "worker reported" from "I checked".
