# Board coordinator add-on

It runs a project's Trello board: an agent answers card comments, hands work to worker agents, moves cards with proof and reports only what needs a person. It is not part of the `hard-eng` program, and the program does not use it. Only a project with a `trello.json` needs it.

It needs Python 3.12 or newer (standard library only), `git` and the `gh` program, on Linux or macOS.

## Use it

`hard-eng setup` links the add-on of its own version as a skill of the user (`~/.claude/skills/trello-coordinator` and `~/.agents/skills/trello-coordinator`), so every project on the machine finds it and each new version brings its repairs. Do not copy it into a project: an agent that reads the project's skills first would run the old copy, and the session start names it until it is removed.

Then add `trello.json` to the project (see [commands](references/commands.md#trellojson)) and put the lines of your project into `.agents/trello-coordinator.md`: each run reads that file first, and no update touches it. Start a run with "Run the trello-coordinator skill."

## Tests

```sh
cd addons/board/tests && python3 -I -B run.py
```

The tests use a fake board on this machine and call no network. The repository's gate runs them through `tests/board.rs`.
