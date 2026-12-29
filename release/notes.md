Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.28

- **No old findings:** a project with no finding owes no file for old ones, also when the findings of the base are not known.
- **Flutter and Dart:** `versions` lists the exact Flutter or Dart version that hard-eng.json names. `versions move flutter` moves it there, in .fvmrc and .tool-versions, in workflows and in pubspec.yaml. It names each other YAML file and Dockerfile that still holds the old one, and .fvm/fvm_config.json with its usual key. The named Dart judges before the Dart of a Flutter when it is on PATH and no package needs Flutter, and else a line says which Dart judged. If hard-eng.json names a version by mistake, `check` can now say so, and `versions` names one that is overdue.
- **Overrides:** an override goes over a step outside `^` only where each package that gets it takes the new version, or where the project names that package itself. One that does nothing is named, and so is a known fault that stays because of this.
- **Releases:** a push of a release branch goes with its passes against the default branch too, when Git's setting for that branch names it as the target. A push that is refused although these passes are there names the setting.
- **Fewer false stops:** a password in an address at example.com, example.net or example.org is no finding, a Flutter test with variants proves a row by its title, and a made Dart file that does not fit the old code is made again there.
- **Clearer answers:** a file that changed during a run is named, and a pure move of Hard Eng asks for no look at screens.
- **Old findings:** a branch can lower a first count, down to 0, but not below what its files have. So it can be released into a branch that held fewer. Each branch that takes such a file needs this version or a newer one.
- **Screens:** a changed screen of a phone app says what to try in the real app.
- **A correction:** the notes of 0.1.26 say that a gap in the Python versions of a lock is no fault. The right sentence is: a `uv.lock` may lack a gap that `requires-python` in pyproject.toml has. A lock that keeps out a version which pyproject.toml takes is still named.

**Do you have an earlier 0.1 version?** Follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.28/text/pages/update.md).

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

- `hard-eng-0.1.28-linux-x64.gz` and `hard-eng-0.1.28-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
