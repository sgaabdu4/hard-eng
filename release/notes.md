Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.48

- **Older Git:** on Git older than 2.45, parts read as clean still count after a rebase that joins them with changes of the base.
- **Clean parts after a rebase:** an open round of another branch that Git cannot join holds back only the parts it could share, so the clean parts of your review are kept.
- **Asked for:** the first review round asks whether a request, an answer or the plan's outcome names each new thing that a person can see or choose.
- **Reversed promise:** a changed test that an unchanged criterion names, and whose text after `expect(...)` changed, runs in its old form against the new code, and cannot go when it fails there.
- **Database count:** the count on the code before the change also reads each changed script as it was then, also one that asks nothing.
- **Mockup check:** the note on a mockup asks for a screen check of the capture before the person sees it.
- **Held back by an intro:** a first heading or main button that an intro holds back for more than 3 seconds is a finding.
- **Colours outside DESIGN.md:** a typed colour that DESIGN.md does not name is a finding in sheets, icons, manifests and the theme colour, and so is a copy of a changed colour. Black, white, drawings of three colours or more and texts for people are left alone.
- **Board replies:** a reply of the board add-on clears only what the last check had read, so a comment that came in between stays a request.
- **Board pictures:** a picture or a description edit made by hand from the shared account is listed.
- **Board refusals:** a refused board request says whether the token, the key or the right to the board is the cause.
- **Proof after a tidy-up:** a regression test that failed in its own form keeps its proof after a later change of its title, a helper or the fixed file.
- **Run all jobs again:** when a record is of an older attempt, the decision says to run all jobs of the run again.

**Do you have an earlier 0.1 version?** Read [the notes of each version between](https://github.com/sgaabdu4/hard-eng/releases) first: one from before 0.1.34 can need a step before the update. Then follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.48/text/pages/update.md).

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

- `hard-eng-0.1.48-linux-x64.gz` and `hard-eng-0.1.48-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
