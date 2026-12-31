# Keys and state

## Secrets and state

- `.env.trello.local` in the main checkout holds the key and token. Git must ignore it. `save-secret` makes it so. Worktrees read it from the main checkout; never copy it. The token reaches every board of its account.
- State, the posted-comment log, the run lease and `handover.md` are in `<git common dir>/trello-coordinator/`, never tracked. `handover.md` holds card to worker and worktree, what each card waits for, open promises and test accounts.
- To change machines, stop the schedule on the old one first, then copy its whole `trello-coordinator` folder. A second machine that still runs would read the comments of the first as the owner's orders.
- A comment whose answer was lost stays in `posting.json` until a later step finds it on its card, so it never reads as the owner's words. After an error of `comment` or `move`, run the same step again with the same words and pictures: it looks on the card first. When the comment is there, it posts none and prints `alreadyPosted`. The same words with other pictures are refused.
- A picture can be on the card twice after an error of `comment`, `move` or `upload`: each try may have uploaded its own copy. When the repeated step went well, read `card <card>`. Of the copies of these tries, `detach` each one that no comment shows; where no comment shows any, keep the newest of each picture.
- Once a repeated step has printed `alreadyPosted`, the same words are a new post. In a later run they are one too when the card has a newer comment or a day has passed, so read the card before you repeat a step of an earlier run.
- A `move` or `new` whose answer was lost can be listed under `owner`, also by a later run. It is ours and no order: write the loss in `handover.md` at once, read the card, then go on.

## Why check stops

Tell the owner each `error` text once and record it in `handover.md`. A `check` without `error` clears that record.

- A worktree: the owner starts the coordinator in the main checkout.
- This skill is older than on the base branch: the owner switches the main checkout there and pulls. Never do it for them.
- No base branch is known: the owner names it as `base` in `trello.json`.
- `state.json` or `posted.log` cannot be read: repair or restore that file. With no copy, delete `state.json`, and the next check starts as a first one. Never delete `posted.log`: without it old comments of ours would read as the owner's orders.
- `posting.json` or `settled.json` cannot be read: delete that file. It held our comments with a lost answer, so read the cards of the last steps before you repeat one, and take no such comment under `owner` as an order.
- `errorTracker` without `SENTRY_ACCESS_TOKEN`: ask for a token that can read the project's issues, also after a `notChecked` line with `401` or `403`. Ask once, as below, with your own label and reason. Save it with `save-secret SENTRY_ACCESS_TOKEN <file>`. Ask again only after a new token fails too.

## Missing key or token

On T3 Code, ask with `request_secret`, `delivery: "file"`, the key first. Then `save-secret <name> <file>` and `probe`. Fill `<account>` from `trello.json`.

- Key: label `Trello API key`, placeholder `32 letters and numbers`, reason:
  > The Trello coordinator needs your Trello API key. It is saved only on this computer, in a file git never uploads.
  > 1. Open https://trello.com/apps/admin and sign in as <account>. Accept the Joint Development Agreement if asked.
  > 2. Click your app, or New, "My app doesn't use Power-Up capabilities", fill the fields, then Create.
  > 3. Click the Trello Auth tab. With no key shown, click Generate a new API Key.
  > 4. Copy the API key and paste it here.
- Token: label `Trello token`, placeholder `Long code from the Allow page`, reason:
  > With this token the coordinator can read and write your Trello boards, so keep it secret.
  > 1. On the Trello Auth tab, click Token next to the API key.
  > 2. Check that the page shows <account>, then click Allow.
  > 3. Copy the long code on the next page and paste it here.
- `tokenRefused` with `firstReport: true`: ask the person only for what `error` names: a new token, the key, or the right to the board. With `false`, say nothing.
- A refused paste: ask again with one line on what was wrong. A wrong account: stop and name it.

Other hosts have no popup: give the person both lists, key first. They save each value alone in a file outside the repository, never in chat, and give its path. They delete the files after `probe` passes.
