Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.1

- **Flutter web pages:** the screen check no longer blocks for the engine, the fonts and the unseen names that Flutter itself puts on a page.
- **End of a turn:** tests that passed for the whole branch are no longer named as owed. An agent hears at once when its commit has words that the push would refuse, not only at the push.
- **Moving from the older version:** the first push is judged for your own work, against the base branch that your older settings name, and not for all work since the default branch.
- **Your own build machine:** it no longer needs a Chrome for the screen checks. The workflow installs the pinned browser where there is none.
- **Fewer tests on your computer:** `verify` starts only the JavaScript and TypeScript test files that the change can reach. GitHub and GitLab still start every test of a package with a change.
- **Large Flutter apps:** most test files now share one process, which takes much less time. A file that does not pass there runs again by itself, and only that result counts.
- **Faster on GitHub:** `check` runs no second time after a merge that it already passed, each job loads only what it needs, and a new machine starts more test workers. A build machine of your own can keep the tools and the Dart or Flutter SDK. Run `.he/hard-eng install` once more to get this workflow and the step above.
- **Fewer wrong findings:** four rules leave out forms that cost nothing, such as a text pattern outside of a loop, the time stamp of a made-up record in a test, or a text for screen readers.
- **Old styling in pages:** it stays as it is until you change that line. A small change no longer has to repair a tenth of it. New styling in a page still stops.
- **Removed tests:** a test that runs no code of your project, such as one for a script that is gone, can go.
- **Plans:** a push names a missing plan also when the default branch still has the older version.
- **Pull requests that count their old findings again** are accepted by `decide`.
- **Keys:** the push hook compares the whole key with the base.
- **Test helpers:** a test helper that is a link keeps the file that it leads to.
- **Python projects:** packages lent to the check of an earlier commit are never written to through a link in `.gitignore`.

**Do you have 0.1.0?** The README says how to [take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.1/README.md#a-new-version-of-the-program).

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

The script compares the program with its checksum before it starts it. The [README](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.1/README.md#first-steps) has the steps after that.

**Do you have the older version?** Follow [Move from the old version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.1/README.md#move-from-the-old-version). Projects that stay on the older version keep working as before.

## What it does not do yet

- There is no build for Windows, for a Mac with an Intel processor, or for Linux on ARM.
- It does not run the tests of other languages, such as Go, Rust, Java, Kotlin or Ruby. It says so when a change holds such files.
- It does not build an Xcode project that belongs to no Flutter app.
- It opens web pages only. It does not look at the screens of a phone app.
- It does not check the licences of your packages. The older version could. A move names the commands that you can keep for that.
- GitLab: the parts for it are there, but nobody has tried them on a real GitLab yet. They also do less than those for GitHub.

All known limits are in [limits.md](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.1/limits.md).

## Files

- `hard-eng-0.1.1-linux-x64.gz` and `hard-eng-0.1.1-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
