# Board coordinator add-on

It runs a project's Trello board: an agent answers card comments, hands work to worker agents, moves cards with proof and reports only what needs a person. It is not part of the `hard-eng` program, and the program does not use it. Only a project with a `trello.json` needs it.

It needs Python 3.12 or newer (standard library only), `git` and the `gh` program, on Linux or macOS.

## Put it into a project

From a checkout of this repository, with `<project>` as the root of the project:

```sh
mkdir -p <project>/.agents/skills/trello-coordinator
cp -R addons/board/SKILL.md addons/board/references addons/board/scripts <project>/.agents/skills/trello-coordinator/
```

For Claude Code, also link it:

```sh
mkdir -p <project>/.claude/skills
ln -s ../../.agents/skills/trello-coordinator <project>/.claude/skills/trello-coordinator
```

Then add `trello.json` (see [commands](references/commands.md#trellojson)), commit both and push them to the base branch. `check` refuses to run while the copy in the main checkout is older than the copy on the base branch. To update, delete `references` and `scripts`, copy the files again and commit them. That replaces them, so put the lines of your project into `.agents/trello-coordinator.md`: each run reads that file first, and no update touches it. Start a run with "Run the trello-coordinator skill."

## Tests

```sh
cd addons/board/tests && python3 -I -B run.py
```

The tests use a fake board on this machine and call no network. The repository's gate runs them through `tests/board.rs`.
