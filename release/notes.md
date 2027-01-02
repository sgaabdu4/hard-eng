Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.48

- **Time limit of a CI job:** each job tells Hard Eng its end, 3 minutes before the host's limit. A tool start after it stops red and names the part, instead of the host cancelling with no word.
- **Jobs without a time limit:** a new workflow job with no `timeout-minutes` is a finding; old jobs, also when changed, count as old, and a job that calls another workflow takes its limits.
- **Real-second waits:** a test with no screen that waits 1 second or more is a finding, not with a fake that replaces that wait, or in a loop.
- **Journeys on left-over data:** Playwright serial journeys and pytest `depends` are findings.
- **Guide ci:** join small jobs with the same setup; split only one longer than the rest together.
- **Night run:** a project that releases from a work branch gets a nightly run when that branch has a new commit; check and verify judge its head against the default branch, as the release will.
- **Stage:** a push after a green merged request reuses its check and verify results again. A cache step that the template skips, and the copies of a record that check keeps for the whole project, no longer make it run them again.
- **White pages:** `screen` tells a changed page that stays white for more than a second at the processor speed of a phone, at 390 px, when the base paints it sooner. Chromium only.
- **Layouts:** a changed file that wraps the pages of a router Hard Eng cannot read stops the check until a page inside it is named with --route.
- **Bars past the screen:** a bar at the edge of the screen that stands past it on a phone is a finding.
- **Stacked branches:** a branch in a stack is pushed, and its request opened, only on the newest commit of the branch below, and each refusal names the step.
- **Review questions:** a change on sign-in, rights, keys, payments, uploads or personal data, or on code that sends messages alone, gets questions of its own; a change that closes one way in is asked about the others.
- **Review goal:** each round knows the goal and scope of the change's plan, and names the accepted decisions of the project for the changed files.
- **Declined points:** `decide` and `merge` name each must-fix point that the writer declined, with its reason, also after a rebase.
- **Page measures:** `screen` names a page whose own scripts grew by more than 250 kB, data asked in more than three requests one after another, two equal buttons side by side, a thick side bent round a corner and a cut name in the navigation.
- **Phone screens in look:** `look` names changed phone screens that no browser shows, and its clean line speaks only of the screens it compared.
- **Screens in requests:** `request write` shows each clearly changed screen before and after, with a red box around the change; a small change is only counted. It takes the pictures of `look` and the pictures that tests keep, also beside a Flutter test.
- **How it works:** a request whose new plan draws how the program works is refused until its body carries the drawing.
- **Skips with a reason:** a Playwright test may skip only while a value that the workflow, the job or the Playwright step itself sets is missing, and the reason names that value. The value counts only for a step that runs that test on a push or pull request. A test that returns before its first check is a switch-off; a step of a test that returns early is not.
- **Skip offers:** a turn end whose last message offers to skip a test, check or review, override a guard, disable a hook or check, or push with --no-verify is stopped, unless the person first used that word about a test or check.
- **Codex rules:** install writes Codex rules that refuse a direct merge, and --no-verify or a changed hooks path in their usual first words, also before the hooks are trusted. The command guard holds every other form once the hooks are trusted.
- **Marks for every file:** a linguist mark that hits every file of a kind no longer switches off file length, format and dead code; a mark on a folder, a generator's name or one file still counts.
- **Plain replies:** install selects short plain replies for Claude Code where the project names no style, and the block tells Codex and Antigravity the same.
- **Env files in worktrees:** install writes .worktreeinclude, so a new Claude Code worktree gets the ignored .env files.
- **Keys in the history:** `whole` searches the whole Git history for keys; a removed key is named with its commit.
- **Revoked history keys:** each key found in the Git history shows a fingerprint; listing it under revoked_keys in hard-eng.json stops `whole` naming it, and a key in a current file is still named.
- **Live values in code:** `check` names a live address of environments/ typed into an added line.
- **Env reads outside settings files:** with settings_owners in hard-eng.json of the base, `check` names an added read of an environment variable elsewhere.
- **CI time limit:** `decide` stops a merge when a required job ran longer than ci_seconds in hard-eng.json of the base.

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
