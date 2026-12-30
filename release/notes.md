Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.35

- **Reviews end:** after four rounds with a must-fix point, and while one is open, only a smaller change is read: the part with that point leaves the branch, so the rest can land. No person is asked. This counts for branches that are past four rounds already (#2057).
- **Rules that nobody stated:** they stand in the plan as `Assumed: <the rule>`. The reviewer looks for them, and `hard-eng request write` shows them to the person (#2056).
- **Two bases:** a check of one commit against a second base no longer takes the pass against the first one away, so the review finds it (#2096).
- **Settings files:** a project that deploys already, with one backend and no error tracker, can write its settings files. The answer says what each file holds (#2015).
- **Dart packages:** a change of versions only may bring or drop a package that only another one needs (#2018).
- **Screens:** when the view changes and the page takes no tap, a menu of buttons is judged as one of links. When a measured page asks for a user name or an e-mail address and a password, and no `--sign-in` is given, `screen` and `verify` say that the pages behind it were not measured, with the words that a sign-in needs in `hard-eng.json`.
- **Long branches:** the refusal of a push with more than 100 commits names `base_branch`, when a branch such as `develop` holds a part of the work.
- **Guides:** `hard-eng read motion` finds the guide on motion. The guide `learn` also says what to do when local jobs missed a fault or Hard Eng was wrong (a part of #2048).

**Do you have an earlier 0.1 version?** Read [the notes of each version between](https://github.com/sgaabdu4/hard-eng/releases) first: one from before 0.1.34 can need a step before the update. Then follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.35/text/pages/update.md).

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

- `hard-eng-0.1.35-linux-x64.gz` and `hard-eng-0.1.35-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
