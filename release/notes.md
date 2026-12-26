Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.3

- **Less work for your computer:** the type check, React Doctor and the search for the tests of a change start from what the last run already knows. The scan for secrets starts first.
- **Fewer false alarms in pages:** seven kinds are gone, such as very small initials in a round picture, a choice whose words break over two lines, and classes that only place a part.
- **Pages that jump:** a part of the first screen that moves while the page opens is named, with both places and the width.
- **Frames of other sites:** a page with such a frame, for example a payment form, is measured with the small browser too.
- **One list in one place:** a fixed list of four or more words that stands in a second file of the same package is named. Copied Python code is named only when the lines do real work.
- **Dart and Flutter:** a test file with a wrong name is named, two runs at once keep their own reports, and code that only the phone side of an app starts is no longer called unused. A `retry` that belongs to a class inside a test no longer counts as a retry of that test.
- **Moving to a new version:** a request that moves the program can repair what the new version cannot judge on the old state. A Dart lock file that does not fit on the old state no longer stops such a request.
- **Old findings:** each part of a line counts, so a formatter that splits a line adds no finding. The first counts of your project can rise with this version: run `hard-eng pin --base <commit> --write` once in the request that moves it.
- **Python on your own build machine:** the check on GitHub gets `uv` from Hard Eng with a checksum, so the machine needs no `pipx`.
- **End of a turn:** after a stop the agent gives its whole answer again, not only the repair.
- **README:** it has 95 lines now. Everything else stands in `hard-eng help` and in the messages of the program.

**Do you have an earlier 0.1 version?** The README says how to [take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.3/README.md#a-new-version).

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

The script compares the program with its checksum before it starts it. The [README](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.3/README.md#first-steps) has the steps after that.

**Do you have the older version?** Follow [Move from the old version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.3/README.md#move-from-the-old-version). Projects that stay on the older version keep working as before.

## What it does not do yet

- There is no build for Windows, for a Mac with an Intel processor, or for Linux on ARM.
- It does not run the tests of other languages, such as Go, Rust, Java, Kotlin or Ruby. It says so when a change holds such files.
- It does not build an Xcode project that belongs to no Flutter app.
- It opens web pages only. It does not look at the screens of a phone app.
- It does not check the licences of your packages. The older version could. A move names the commands that you can keep for that.
- GitLab: the parts for it are there, but nobody has tried them on a real GitLab yet. They also do less than those for GitHub.

## Files

- `hard-eng-0.1.3-linux-x64.gz` and `hard-eng-0.1.3-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
