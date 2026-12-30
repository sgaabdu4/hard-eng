Hard Eng is one program that checks the work of coding agents inside a project. It works with Claude Code, Codex and Antigravity.

## New in 0.1.34

- **Tests that pass only on a second try:** `verify` names a Bun test that does so, and its result is never stored or reused. When the change edits the file of that test, it counts as a failed test (#2087).
- **Database calls:** when the code before a change cannot be counted, the note names up to three places that the change can have added, and the end of a turn says them once (#2086).
- **Reviews in parts:** the review prints the step that ends a point on a file that left the branch, and the printed commands fit folders that were moved, deleted or locked (#2065, #2066). The first part brings a new version of Hard Eng, no part that is still to be read runs another one, and a part is not cut a second time (#2083, #2084).
- **Tests as proof in a review:** when no commit brings a test with the title of a case, the answer says which form of a JavaScript or TypeScript title counts (#2089). A test that stopped on an error of its own and was corrected later is tried as corrected, while the branch still starts at the same commit of its base (#2090).
- **Issues for Hard Eng:** everybody can read them, so a new issue that holds the name of your project, its owner or its folder is stopped, and the answer says how to write it. Comments, later edits, names of one or two letters and a short list of everyday words such as `app` or `notes` are not judged. When your project has another everyday word as its name, an issue that uses this word is stopped too.
- **Unsaved work:** before `git checkout`, `restore`, `reset --hard`, `clean`, `switch -f`, `rm -f`, `worktree remove` or a call with `--abort` throws unsaved files away, the hook copies them into its data folder on this machine and says where. It keeps at most 2,000 files and 100 MB for one command, and the line names the first ones that are left out. New files with secrets that Git does not ignore are copied too. Ignored files, submodules and the tree of a call with `--git-dir` or `--work-tree` are not kept, and Antigravity shows no such line. The command itself is not stopped (#2062).
- **A `cd` that fails:** the usual forms of a line that begins with a `cd` to a full path that is not there, and then changes files or commits with Git, are refused, because Git would write in the folder before (#2060).
- **Waiting for memory:** a process with several bookings counts once, so small jobs of other runs wait less. A waiting job no longer writes to the disk ten times a second (#2077), and a turn end that ran out of time while it waited says so.
- **Honest answers:** `delivered` says when nothing looks at the live system (#2080), `look` names a file whose change it could not see (#2076), a red schedule counts only while the default branch still has it (#2085), and a question of a branch or project that is gone is not named as open (a part of #2061).
- **Packages:** a change no longer counts as one of versions only when a package that is still asked for is gone from `bun.lock`, so it needs what any other change needs (#2068).
- **Plans:** `proof.rule` takes `secrets` and the document rules that begin with `doc-`, and a wrong name is answered with the right ones.
- **Old records** of a working tree go after 14 days with no write (#2055).
- **The board add-on:** unreadable history stops a run, edits and deletions are read right, and most phone numbers are refused, also with unusual spacing (#2069, #2070, #2071, #2073). A post that links to another board is refused. The check of figures in a post is gone (#2072), and so is the claim: one machine runs a board. Stop the schedule on every other machine before you update.
- **Gone:** the command `batch`. No guide named it, and none of the sessions that we counted used it.
- **A new project in one step:** `hard-eng new` in an empty folder starts the repository, puts Hard Eng in, makes a private repository on GitHub with your own `gh`, pushes and sets the rules of the branch where GitHub gives them. A second start goes on where the first one ended. `--local` stays on your machine.
- **Install:** started in a folder inside a repository that has no Hard Eng of its own yet, `install` writes nothing and says how to name that folder with `--root .`. When the remote is on a host that is neither GitHub nor GitLab by its name, it says that the checks may never start there.
- **First push:** the first run of a new project on GitHub is no longer red for want of a commit to compare with: the check compares with an empty project. Files of Hard Eng that are not as `install` writes them stop a first push.
- **Fewer lines to read:** five lines that agents read again and again and did nothing with are gone, such as the count of old findings. The note that Codex started no hook comes once a session. What a check stops is the same.
- **Reviews in parts:** parts that were read are not asked for again after a branch with many merges (#2093), and the brief says where to run an example (#2092).
- **Smaller faults:** a test run with a too slow file is not stored (#1436). `pin move` stops waiting for a remote that never answers (#1329). A fault that no base page shows names the way out (#1479). A merge reads up to five pages of scheduled runs, so a rare red one is seen (#1402). `decide` names a plan row whose test no command ran (#1451). A package fault that was published later is not called new with the version. `pin` never writes a finding of the Dart analyzer as an old one (#2035).

**Do you have an earlier 0.1 version?** Follow [Take a new version](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.34/text/pages/update.md).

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

- `hard-eng-0.1.34-linux-x64.gz` and `hard-eng-0.1.34-darwin-arm64.gz`: the program for Linux and for a Mac with an Apple processor
- `hard-eng.lock`: the checksums of both programs
- `fetch.sh`: gets the program and compares it with its checksum
- `hard-eng-licenses.txt`: the licences of the code in the program

The checks use tools of other makers. `hard-eng tools install` gets them from their makers, each with its own licence.
