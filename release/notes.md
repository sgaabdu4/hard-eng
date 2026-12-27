Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.17

- **uv 0.14.0:** the program brings this version, and its `uvx` runs too. It reads the `uv.lock` of older versions and leaves it as it is. It no longer takes `--native-tls`: remove that word from a `prepare` command.
- **Fallow 4:** the search for dead code and copies uses the new version. The findings stay the same, but each optional access such as `a?.b` counts as a branch now.
- **Updates of Python packages:** a `uv.lock` that a newer uv wrote with a higher `revision` still counts as an update of versions only.
- **Pages of decisions:** a place counts from each folder above the page, and more ways to say that a decision is replaced are read.
- **Plans:** a row that names a test made from a list, as `test.each`, is told what to write.

**Do you have an earlier 0.1 version?** Follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.17/text/pages/update.md).

## What it does

- It checks each change: format, lint, types, unused and copied code, secrets, known holes in packages, and risky code.
- It runs the tests that a change can break, and names new lines that no test reaches.
- It runs when the agent ends its turn, when you push, and on GitHub or GitLab for each pull request. An agent hears at once what to repair.
- It opens the changed pages of a web app in a browser and looks for faults, when the project names that app in its settings.
- It stops commands of an agent that go around the checks.
- It counts the findings that a project already has, so that only new ones stop you. The old ones go away step by step.

It judges JavaScript, TypeScript, React, Python, Dart, Flutter, shell scripts, stylesheets and workflow files. Swift code of a Flutter app, and a Swift package with tests, are built and tested on a Mac at GitHub.

## Install

You need Git, `curl` and a project on GitHub or GitLab. In the top folder of the project, on a new branch:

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
- GitLab: `install` writes the jobs, and `decide`, `merge` and `branch-rules` work there with `--gitlab <address>`. Still for GitHub alone: `delivered`, `request closes`, `batch` and the check of an iPhone app.

## Files

- `hard-eng-0.1.17-linux-x64.gz` and `hard-eng-0.1.17-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
