Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.4

- **Faster tests at a push:** the changed pages are compared while the Bun tests run, a first run uses each processor, and a copied or restored machine reads the project once and not at each step.
- **Workflow on GitHub:** the list of known faults is fetched once a day, and a machine of your own can keep it.
- **Large reviews:** a change that is too large for one review is read in parts that count together. A point that must be repaired needs a test that shows it, or a reason. The rounds go on when the branch gets a new name.
- **Documents and skills:** a file, a command or a link that leads nowhere is named, and texts for agents have a length that they can read whole.
- **Guides:** seven short ones are left. What `check` says itself stands in no guide any more.
- **Checks that are back:** real clocks in Python tests, keys of an error service in the code, Flutter apps that turn the Impeller renderer off, and browser tests that no job starts.
- **Pages:** a start page that is blank until its script runs, a block that covers the line of its card, and rows whose ends stand far apart on a wide screen are named. `hard-eng screen --drag` tries a drag.
- **Less to look at:** a page that looks and reads as before asks for no look. The browser that measures your pages calls nothing outside your machine.
- **Old pages:** pages without a shared frame are old findings now, and a change to one pays a part of them. The first counts of your project can rise: run `hard-eng pin --base <commit> --write` once in the request that moves it.
- **Dart and Flutter:** the tests of a package count for an exact copy of it, and the workflow gets the packages of each package below an app.
- **Plans:** good rows are proved also when another row has a fault, and a plan with many rows says what can stand alone.
- **Database calls:** `verify` counts the calls that your tests make. A change that asks the same thing twice, or asks row by row, stops.
- **Safari:** the changed pages open in the engine of Safari too. A script that breaks there, a missing part or a page that is too wide is named. The first time, GitHub fetches it (152 MB) and keeps it.
- **Python tests with your own names:** a test file that `python_files` names runs and counts, whatever its name is.
- **Updated tools:** after an update of Node or Python the tests run again and no old pass counts.
- **Fewer false alarms:** renamed files, tables of numbers that looked like a list of packages, frames around all pages, and a Python worker that hung at its end.

**Do you have an earlier 0.1 version?** The README says how to [take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.4/README.md#a-new-version).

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

The script compares the program with its checksum before it starts it. The [README](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.4/README.md#first-steps) has the steps after that.

**Do you have the older version?** Follow [Move from the old version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.4/README.md#move-from-the-old-version). Projects that stay on the older version keep working as before.

## What it does not do yet

- There is no build for Windows, for a Mac with an Intel processor, or for Linux on ARM.
- It does not run the tests of other languages, such as Go, Rust, Java, Kotlin or Ruby. It says so when a change holds such files.
- It does not build an Xcode project that belongs to no Flutter app.
- It opens web pages only. It does not look at the screens of a phone app.
- It does not check the licences of your packages. The older version could. A move names the commands that you can keep for that.
- GitLab: the parts for it are there, but nobody has tried them on a real GitLab yet. They also do less than those for GitHub.

## Files

- `hard-eng-0.1.4-linux-x64.gz` and `hard-eng-0.1.4-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
