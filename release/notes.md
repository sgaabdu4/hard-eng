Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.32

- **Tests that pass only on a second try:** `verify` names a Bun test that does so, and its result is never stored or reused. When the change edits the file of that test, it counts as a failed test (#2087).
- **Database calls:** when the code before a change cannot be counted, the note names up to three places that the change can have added, and the end of a turn says them once (#2086).
- **Reviews in parts:** the review prints the step that ends a point on a file that left the branch, and the printed commands fit folders that were moved, deleted or locked (#2065, #2066). The first part brings a new version of Hard Eng, no part that is still to be read runs another one, and a part is not cut a second time (#2083, #2084).
- **Tests as proof in a review:** when no commit brings a test with the title of a case, the answer says which form of a JavaScript or TypeScript title counts (#2089). A test that stopped on an error of its own and was corrected later is tried as corrected, while the branch still starts at the same commit of its base (#2090).
- **Issues for Hard Eng:** everybody can read them, so a new issue that holds the name of your project, its owner or its folder is stopped, and the answer says how to write it. Comments, later edits, names of one or two letters and a short list of everyday words such as `app` or `notes` are not judged. When your project has another everyday word as its name, an issue that uses this word is stopped too.

**Do you have an earlier 0.1 version?** Follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.32/text/pages/update.md).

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

- `hard-eng-0.1.32-linux-x64.gz` and `hard-eng-0.1.32-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
