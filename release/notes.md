Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.2

- **Fewer tests on your computer:** a change starts only the JavaScript and TypeScript tests that can reach it, and a document starts only the tests that can read it. When the program cannot know that, it starts all of them and says why. GitHub still starts every test of a package with a change of code.
- **New shared design parts:** the agent proves in the comment of a new part why the parts that are there cannot do the work. You are not asked for a yes any more.
- **Commands that write to GitHub or GitLab:** the daily work passes, and what changes or removes a whole repository waits for you.
- **Python tests:** a change with a `lambda`, or with one side of an `if ... else` on a line of its own, is judged also in a project that does not install pytest and coverage itself.
- **Commands:** a flag is never read as the value of the flag before it.
- **Workflows on GitHub:** a workflow that calls itself, and a condition with many brackets, are read to an end.
- **Tables:** columns named `key` or `index` are known to the access rules, and a renamed column keeps what is known of it.
- **Answers:** a run with findings no longer says that it found nothing. A question to you holds no sign that you cannot see.

**Do you have an earlier 0.1 version?** The README says how to [take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.2/README.md#a-new-version-of-the-program).

## What it does

- It checks each change: format, lint, types, unused and copied code, secrets, known holes in packages, and risky code.
- It runs the tests that a change can break, and names new lines that no test reaches.
- It runs when the agent ends its turn, when you push, and on GitHub for each pull request. An agent hears at once what to repair.
- It opens the changed pages of a web app in a browser and looks for faults, when the project names that app in its settings.
- It stops commands of an agent that go around the checks.
- It counts the findings that a project already has, so that only new ones stop you. The old ones go away step by step.

It judges JavaScript, TypeScript, React, Python, Dart, Flutter, shell scripts, stylesheets and workflow files. Swift code of a Flutter app, and a Swift package with tests, are built and tested on a Mac at GitHub.

## Install

You need Git, `curl` and a project on GitHub. In the top folder of the project, on a new branch:

```sh
from=https://github.com/sgaabdu4/hard-eng/releases/latest/download
mkdir -p .he && curl -fsSL "$from/hard-eng.lock" -o .he/hard-eng.lock && curl -fsSL "$from/fetch.sh" -o /tmp/fetch.sh
sh /tmp/fetch.sh .he/hard-eng.lock /tmp/hard-eng-first/hard-eng
/tmp/hard-eng-first/hard-eng install
```

The script compares the program with its checksum before it starts it. The [README](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.2/README.md#first-steps) has the steps after that.

**Do you have the older version?** Follow [Move from the old version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.2/README.md#move-from-the-old-version). Projects that stay on the older version keep working as before.

## What it does not do yet

- There is no build for Windows, for a Mac with an Intel processor, or for Linux on ARM.
- It does not run the tests of other languages, such as Go, Rust, Java, Kotlin or Ruby. It says so when a change holds such files.
- It does not build an Xcode project that belongs to no Flutter app.
- It opens web pages only. It does not look at the screens of a phone app.
- It does not check the licences of your packages. The older version could. A move names the commands that you can keep for that.
- GitLab: the parts for it are there, but nobody has tried them on a real GitLab yet. They also do less than those for GitHub.

All known limits are in [limits.md](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.2/limits.md).

## Files

- `hard-eng-0.1.2-linux-x64.gz` and `hard-eng-0.1.2-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
