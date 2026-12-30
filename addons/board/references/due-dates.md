# Due dates

- A due date is the date the owner gave, exactly. Never set a later "safe" date. The owner gave none: set none.
- `update <card> --due <ISO>` needs their words: `--from <comment id>` on the card, or `--said` with words copied from their own chat message. Never write words for them. The date must be one that those words name. Give `--due` with the owner's UTC offset, such as `2030-01-15T17:00:00-05:00`: words such as "tomorrow" count in their zone, and `Z` is refused for them.
- A full date is taken, also with its weekday directly beside it. Refused are words that may mean two days, a weekday in one sentence with a word that counts (week, next, after, before, 25th), and words that count from another day ("two days before"), wherever they stand. Ask for the day and month.
- When the refused words are not about the due date, give the sentence that is, with both: `--from <comment id> --said "<sentence>"`. It must stand in that comment, and counts from the time of the comment. Copy it whole: a part can hide the word that moves the day. `--said` alone counts from now, so never use it for a comment.
- When the work will miss the date, tell the owner in the run that finds it, with the cause, once for each blocker. The date stays until the owner gives a new one.
- `move` to testing or done prints `slip` when the date has passed. Report it as it is. `slip` and `overdue` count days in the zone of the offset given, and say `UTC` when none is known.
