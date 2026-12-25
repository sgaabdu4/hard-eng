# Commands and trello.json

Run `python3 -I -B <this skill>/scripts/trello.py <command>`. `<card>` is the card number (the `#N` in its name) or its shortLink.

Board writes (`comment` to `archive` and `detach` below) run only in the main checkout with `--run <id>` from the live `check`, on the machine that holds the claim. `--dry-run` prints the planned requests, sends nothing and needs neither. Workers may use `probe`, `card` and `download`. A card number that two cards share is refused: use the shortLink.

## Commands

| Command | Result |
| --- | --- |
| `probe` | Account, board, lists, labels, schedule and trigger. Exit 1 for a wrong account or a missing list. |
| `check` | Starts the run lease, takes a free claim and prints the report with `runId`. Writes nothing to Trello. |
| `finish <runId>` | Ends the run lease and saves the memory to the claim. Run it last. |
| `takeover` | Moves the claim to this machine. Owner's order only. |
| `save-secret <name> <file>` | Saves `TRELLO_KEY`, `TRELLO_TOKEN` or `SENTRY_ACCESS_TOKEN` to the ignored env file. |
| `card <card> [--run ID]` | Prints the card with comments and attachments. With `--run`, also records a fact. |
| `download <card> [--since ISO] [--dir DIR]` | Saves its attachments. |
| `fact --run ID -- <command>` | Runs a command that reads a source and records its output. |
| `facts <file>` | Lists the values in the file that no fact holds, and card numbers that the board lacks. |
| `comment <card> <text-file> [--image PATH ...]` | Posts a new comment with pictures. Refuses keys, tokens, emails, phone numbers, `privacy` matches, walls of text and links to other boards. A tagged question adds the person and their label. After an [error](state.md#secrets-and-state), run it again. |
| `move <card> <role> [--proof PATH ...] [--shows TEXT] [--check TEXT] [--comment FILE]` | Moves it to the top of a list. See [testing move](release.md#testing-move). `done` removes need labels. |
| `new <role> <title> [--description-file PATH] [--comment FILE] [--not-duplicate-of CARD] [--reason TEXT]` | Makes `#N <title>`. Refuses a likely duplicate without `--not-duplicate-of` and `--reason`, and a question in the description without `--comment`. |
| `member <card> add\|remove <username>` | Adds or removes a board member. |
| `tick <card> <item> [--undo]` | Marks a checklist item. |
| `label <card> add\|remove <label>` | Adds or removes a label. |
| `update <card> [--name TEXT] [--due ISO-with-offset] [--from ID] [--said WORDS] [--renumber]` | Renames or numbers it, or sets the owner's [due date](facts.md#due-dates). |
| `upload <card> PATH ...` | Attaches files and prints their Markdown. |
| `archive <card> --into CARD` | Notes the original on the copy and closes it. |
| `detach <card> <attachment-id> ...` | Deletes attachments, such as an old mockup. |

## trello.json

It sits at the repository root, is tracked and holds no secrets.

| Field | Meaning |
| --- | --- |
| `board` | Required. Board link or shortLink. |
| `account` | The username the token must belong to. |
| `allowed` | Only these usernames make requests. Left out: every board member. |
| `lists` | `todo`, `doing`, `testing`, `done`, and `urgent`, `discuss` to list names. Left out: found by name. |
| `needsLabels` | Username to label, such as `"Needs Sam"`. |
| `schedule` | `"timer"` (default) or `"manual"`. |
| `timing` | `everyMinutes` (15), `chaseHours` (24), `promiseHours` (6), `doneGraceHours` (72). |
| `roles` | `coordinator`, `builder`, `planner`, `reviewer`, `lookup`, `computerUse`: each `model`, `why` and optional `provider`. |
| `privacy` | More patterns that block a post. |
| `clientPattern` | A pattern with one group for the client number in card names. |
| `checkedLabel` | The label that marks a second card of a client as checked. |
| `errorTracker` | `url` (https), `organization` and `project` of a Sentry. |
| `keyFiles` | Local key files that workers need. `check` lists missing or empty ones. |
| `base` | The base branch. Left out: the branch that `origin/HEAD` names. |
| `factCommands` | Starts of commands that `fact` may also run, each a list of words. |
