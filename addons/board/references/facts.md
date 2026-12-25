# Facts and due dates

## A post holds only known values

`comment`, the testing comment and `--shows`, a `new` card and `update --name` are refused when a number, date or clock time in them is in no fact of this run. Nothing is posted then. A fact is the output of a command that the script ran:

- `fact --run <id> -- <command>` runs `git log`, `show`, `rev-list` or `rev-parse`, `gh pr view`, `list` or `checks`, `gh run`, `issue` or `release` `view` or `list`, `date`, or a command that `factCommands` names in the committed `trello.json`. `git log` and `show` run with `--no-textconv --no-ext-diff --no-show-signature`, so no diff or signature program that Git is set to run starts.
- `card <card> --run <id>` records the card without our own comments.
- `check` records its own report, without quoted comment text.

A value that you typed into the command is no fact of it: `date -d 2030-05-05` or `git log --since=2026-12-01` cannot make those dates postable.

These need no fact: links, tags, the markers of a list that counts from 1, names such as iOS 18, mp4, OAuth2, release 2.4, 1.2.3, 24/7 or ABC-12, the number of a card on the board, and a quote of three or more words that another person wrote on that card.

## When a post is refused

- Read the value from its source with a command above, then post. With no source, leave the value out.
- Never spell out, split or quote a value to get past the refusal.
- One to four capitals before three or more digits, as in US500, are an amount.
- `120,45` in an output is one amount. For two values, print them with `@csv` of `--jq`, or as a list such as `[120,45]`.
- A number that is part of a name on the screen, such as a three dots button, may be written in words.
- The check shows that a value stands in a fact, not that your sentence is true. You check that the fact means what you say.
- A worker's report is no source. Say "worker reported", or read the value yourself.
- A new promised time is your own promise, not a fact. Write it in words, such as "tonight" or "on Friday". For a date, record it with `fact --run <id> -- date -d 'next friday' +%F`, on macOS `date -v+fri +%F`.
- Never take a value from memory, an earlier run or `handover.md`. Read it again.
- Times from `check`, `card` and most commands are UTC. Convert one with `date -d '<time>Z' +%H:%M` before you post it, or write `UTC` after it.

## Due dates

- A due date is the date the owner gave, exactly. Never set a later "safe" date. The owner gave none: set none.
- `update <card> --due <ISO>` needs their words: `--from <comment id>` on the card, or `--said` with words copied from their own chat message. Never write words for them. The date must be one that those words name. Give `--due` with the owner's UTC offset, such as `2030-01-15T17:00:00-05:00`: words such as "tomorrow" count in their zone, and `Z` is refused for them.
- A full date is taken, also with its weekday directly beside it. Refused are words that may mean two days, a weekday in one sentence with a word that counts (week, next, after, before, 25th), and words that count from another day ("two days before"), wherever they stand. Ask for the day and month.
- When the refused words are not about the due date, give the sentence that is, with both: `--from <comment id> --said "<sentence>"`. It must stand in that comment, and counts from the time of the comment. Copy it whole: a part can hide the word that moves the day. `--said` alone counts from now, so never use it for a comment.
- When the work will miss the date, tell the owner in the run that finds it, with the cause, once for each blocker. The date stays until the owner gives a new one.
- `move` to testing or done prints `slip` when the date has passed. Report it as it is. `slip` and `overdue` count days in the zone of the offset given, and say `UTC` when none is known.
