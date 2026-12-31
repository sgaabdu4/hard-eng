Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.41

- **Review round one:** the first round works through four fixed questions on the whole change: rights, every way out, twice and at once, and the rules of the business.
- **Repair at the cause:** a must-fix point is repaired at the place that causes it, with a test of each way there.
- **Next reader:** the reader after a repair asks what other way reaches the same fault.
- **Fresh branch:** a branch that starts again after the last round is told the open must-fix points of the old one on the same files.
- **Faults of Hard Eng:** a turn end whose last message says Hard Eng was wrong, with no issue linked, asks once for the issue.
- **Older branch:** a branch or helper on an older Hard Eng than its base branch is told to merge the base first, a helper through the main session.
- **Pictures in requests:** `request write` shows each changed screen before and after. A new plan draws how the way changes, and the request shows it under "How it works". Pictures that cannot be read leave the screens out and keep the body.
- **Time limit of verify:** the time limit of the hosted job verify is a setting, and a hand edit of it names the setting.
- **Questions:** with two questions open, the words of an option that only one of them offers answer it.
- **Push:** a pushed branch of the most commits takes up to ten more, so it can repair its own checks.
- **Turn end:** a check that runs out of time holds the turn end once for those files. A second time-out of the same files only tells.
- **Add-ons:** the board, security review and diagrams add-ons are linked as skills of the user and kept in step with the program. The session start names a project's own copy of an add-on that is not this version's.
- **Verify:** a file that changed during the run is named, with both ways out.
- **Programs no job judges:** a changed program in a language that no job builds or tests, such as Rust or Go, is no pass in `check`, `verify` and the push until `hard-eng.json` names what judges it under `not_judged`.

**Do you have an earlier 0.1 version?** Read [the notes of each version between](https://github.com/sgaabdu4/hard-eng/releases) first: one from before 0.1.34 can need a step before the update. Then follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.41/text/pages/update.md).

## What it does

- It checks each change: format, lint, types, unused and copied code, secrets, known holes in packages, and risky code.
- It runs the tests that a change can break, and names new lines that no test reaches.
- It runs when the agent ends its turn, when you push, and on GitHub or GitLab for each pull request. An agent hears at once what to repair.
- It opens the changed pages of a web app in a browser and looks for faults, when the project names that app in its settings.
- It stops commands of an agent that go around the checks.
- It counts the findings that a project already has, so that only new ones stop you. The old ones go away step by step.

It judges JavaScript, TypeScript, React, Python, Dart, Flutter, shell scripts, stylesheets and workflow files. Swift code of a Flutter app, and a Swift package with tests, are built and tested on a Mac at GitHub.

## Install

You need Git and `curl`. For a project on GitHub or GitLab, run this in its top folder, on a new branch. For a new project, run it in an empty folder and put `new` in place of `install` in the last line; that needs the GitHub program `gh`, signed in:

```sh
from=https://github.com/sgaabdu4/hard-eng/releases/latest/download
mkdir -p .he && curl -fsSL "$from/hard-eng.lock" -o .he/hard-eng.lock && curl -fsSL "$from/fetch.sh" -o /tmp/fetch.sh
sh /tmp/fetch.sh .he/hard-eng.lock /tmp/hard-eng-first/hard-eng
/tmp/hard-eng-first/hard-eng install
```

The script compares the program with its checksum before it starts it. `/tmp/hard-eng-first/hard-eng read start` shows the steps after that.

**Do you have the older version?** Leave out the last line above, and run `/tmp/hard-eng-first/hard-eng read move`: it shows the steps. Projects that stay on the older version keep working as before.

## What it does not do yet

- There is no build for Windows, for a Mac with an Intel processor, or for Linux on ARM.
- It does not run the tests of other languages, such as Go, Rust, Java, Kotlin or Ruby. It says so when a change holds such files.
- It does not build an Xcode project that belongs to no Flutter app.
- It opens web pages only. It does not look at the screens of a phone app.
- It does not check the licences of your packages. The older version could. A move names the commands that you can keep for that.
- GitLab: `install` writes the jobs, and `decide`, `merge` and `branch-rules` work there with `--gitlab <address>`. Still for GitHub alone: `delivered`, `request closes` and the check of an iPhone app.

## Files

- `hard-eng-0.1.41-linux-x64.gz` and `hard-eng-0.1.41-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
