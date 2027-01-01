Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.47

- **Client pictures:** the board add-on takes a picture that a client proposes as a wireframe: its content goes into our own design, which is shown for a yes before it is built, and no worker is asked to match it.
- **Plain revert:** a change whose files are those of a recent commit of the base branch is judged by the rules on lost tests and on covered lines against that commit, and the commits it undoes are named; every other job still judges it against the base, and one more line brings all rules back.
- **Clean parts after a picked repair:** when a part's repair comes to the branch after a commit of the branch alone, the next list asks only what no clean round read; the read parts do not come back with that commit.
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
- **Pins of a release:** a pin row that its own request into the base branch holds is judged in a release by that landing, so a release into main no longer refuses it because main lacks its test; a pin added later still needs its test at the base.
- **Plan refusals in verify:** the local `verify` prints the `proof-failed` line of a changed criteria file that the run of the host would refuse with no test run, such as a pin whose test the base lacks, once every change is committed.
- **Old Git:** review, tidy and the checks that carry a read change onto another base need Git 2.45 or newer; with an older Git the change is read again and Hard Eng says why once, instead of calling it a conflict or taking a line of the base as read.
- **Cases of a part:** a case whose test cannot start on the part alone runs again on the whole branch, where every part is, once that branch holds the files of the part as the part has them; until then the refusal says to cherry-pick the part's commits into the whole branch first.
- **Removed Deno tests:** a test removed from a Deno test file is no finding when the change edits a file that the old test file imports by a relative path; such tests are named as not loaded. Imports of those files are not followed.
- **Take out the behaviour:** after the last review round the step first offers a fresh branch for the parts that stand alone, asks to take out the behaviour of the open points and not only their files, and names the changed files that no point names; the round that changes the approach speaks of behaviour too.
- **Parts built twice:** `check` names a part that a change adds under the name of a part the app already has, and a part added in a folder beside the atomic tiers and in none of them, with the part of the app that it nearly copies; parts that were there before and files that only re-export one stop nothing.
- **Own lock of a base app:** `apps`, `screen` and `look` install the packages of a base whose root has no lock file from the lock file of the app folder, so a move to one workspace lock can be checked.
- **Parts asked again:** a split review never lists a part again that its own command calls clean, also when the search for read parts ends early, so the list comes to an end.
- **Open rounds beside:** open review rounds of other branches no longer use up the search for the parts that were read; when the search still stops at its limit, the list of parts says so.
- **Wrapped badges:** the measures of a screen name a drawn, rounded badge of a few words, such as a state under a date in a table cell, whose words break onto two lines.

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
