Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.48

- **Kept copies of keys:** before a command that can throw work away, a file that Git does not know or ignore and that is named like a key, a password file or a database (`.env`, `id_rsa`, `*.pem`, `*.p12`, `*.tfvars`, `*.sqlite`, a packed SQL dump and the like) is copied into a folder of its own that the next cleaning after a day removes, not after 14 days; the line names these files and asks to add them to .gitignore. The folder of all copies is closed to others again when it was open; a link or a folder of another account in its place, or a data folder that others may write, gets no copy.
- **Size cap:** Hard Eng's own gate refuses a change that takes the Rust lines of src/ above 230,862 or of tests/ above 214,411 (today plus 5 %, in release/size-cap.txt), and says how many lines must go elsewhere; a raised cap is named, since only the owner raises it.

## New in 0.1.47

- **GitLab login token:** `decide` and `merge` on GitLab send the token as a Bearer token, so the login token of glab works as well as a personal, project or group token.
- **Plan verify count:** `plan --moment verify` says how many rows a run backs and how many only name a test or a rule, and names a test that stands for several rows.
- **Look reply:** a look reply refused for the mark of an older brief prints its points, so they go into the next reply.
- **Detached reader:** a reader in a detached checkout of the tip of only one branch reads and hands in to that branch, where this repository printed that branch's brief for the commit or its last round read the commit; a reader in another clone hands its reply as a file to the writer.
- **Rebased reviews:** after a rebase or a join of the base, round 1's change is replayed on the new base, so the review still tells repair lines from lines of the first change; where Git cannot replay it, it says the origin is unknown.
- **Same fault again:** a review finding that is the fault of a repaired must-fix point again names that point with `again_of`; the files of both then stop a further patch, and the change of approach names which points of which rounds share each file. A history that uses `again_of` needs this version on every machine that runs `decide`.
- **Paths of round one:** the first review round also asks about late answers, data changed underneath and old callers, and a clean first reply names in "checked" a changed line where it looked, or it is not recorded.
- **Deno replay:** a Deno test with a deno.json above it, or below a supabase/functions folder, runs on the old code with the rights the head gives it, so it can prove a repaired fault; only its own assertion failing counts, any other error is a test that did not start.
- **Fixes on test rows:** a test, journey or pin row may keep `fixes` and `same_cause`, checked as on a regression row; they never prove the row.
- **Reason of a case:** the step for `--reason` asks for the command that showed the fault and what it gave before and after the repair.

**Do you have an earlier 0.1 version?** Read [the notes of each version between](https://github.com/sgaabdu4/hard-eng/releases) first: one from before 0.1.34 can need a step before the update. Then follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.47/text/pages/update.md).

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

- `hard-eng-0.1.47-linux-x64.gz` and `hard-eng-0.1.47-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
