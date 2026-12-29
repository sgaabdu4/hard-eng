Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.29

- **Old findings:** old Python type faults stay old when a change adds a link to a skill or a picture.
- **Bun:** an update of the lock file is told less: no install script of a package that the project trusts, and no lower version when only a higher one went that nobody asks for any more.
- **Large reviews:** the printed steps for the parts of a large change work.
- **Looks at screens:** a clean look holds when the picture differs and the only files that changed in Git are tests, files of tools, or styles and components of other pages. Any other changed file can ask again, and so does each look at an app that reads files of `--data`. The brief of a look names a part that fades out.
- **Deno tests:** the raw cover of a run no longer stays in the records, and what earlier versions left there goes by itself, in the background.
- **Flutter and Dart versions:** `versions move` leaves an image with a digest as it is, and names it when the old version stands beside the digest. It names each .sh and .bash script, Dockerfile, Makefile and TOML file with a line that still names the SDK and its old version, and it moves `flutterSdkVersion`.
- **Apps:** an app that `hard-eng apps` starts keeps its program while other runs of Bun begin and end, unless the project asks for `--bun` itself or has a package named bun or node.
- **Fewer lines in vain:** a refused push names the setting for a release only when the passes against the default branch are there, and `versions move` does not name a known fault that goes with the same move.
- **Old findings:** the step for a refused release says that the request into its branch also clears its own share and is counted.
- **Dart repairs:** a generated file of a package in a folder is made again for the old code too.

**Do you have an earlier 0.1 version?** Follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.29/text/pages/update.md).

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

- `hard-eng-0.1.29-linux-x64.gz` and `hard-eng-0.1.29-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
