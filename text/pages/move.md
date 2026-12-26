# Move from the older version

A project has the older version when `.hooks/hard-eng.py` is there. Start with no open change.

1. Install the packages of the project first. Then, on a branch of its own:

   ```sh
   git fetch origin && git remote set-head origin --auto
   git switch -c hard-eng
   hard-eng install --replace-old
   ```

   It takes the older version out, puts this one in, and lists what it took. Each file and line of your own stays. When it cannot install, it puts everything back.

2. Repair what it lists as left for you, by file and line.
   - Something must still run each command of yours that it names, such as a check of licences. `check` and `verify` run the tests, types and lint of each package, `scripts` the build and the browser tests. Anything else needs a workflow of your own.
   - A test of yours can read a file that is gone, such as the old workflow. Point it at the new one.
   - A finished plan or an old note that names the older version can stay.
   - A folder of scripts with tests needs a `package.json` with a name, listed in `workspaces`. Else no job runs them.

3. Look at `hard-eng.json`: `install` took your settings over, the base branch too. Add what its last lines ask for, such as the exact Flutter version. A web app needs its start command in `screens.apps`: read `hard-eng read settings`. After each edit of this file run `.he/hard-eng install` again and commit what it writes.

4. Get the tools and make the project fit for the checks:

   ```sh
   .he/hard-eng tools install
   git add <each path that git status shows> && git commit -m "Hard Eng"
   .he/hard-eng setup
   ```

5. Repair the type findings that `setup` names, and commit. A type finding that is written down as old makes GitHub refuse the request. Only then write down the rest. `whole` ends with exit 1 when it finds something. A secret and a comment that switches a check off are never old, so `old start` asks you to repair them:

   ```sh
   .he/hard-eng packages refresh
   .he/hard-eng whole
   .he/hard-eng old start
   git add hard-eng.old.json && git commit -m "Old findings"
   ```

6. Check, test and push. `origin/main` stands for the base branch in `hard-eng.json`:

   ```sh
   .he/hard-eng check --base origin/main
   .he/hard-eng verify --base origin/main
   git push -u origin HEAD
   ```

   Two things stop this push also after `old start`, so repair them:
   - findings in a workflow of your own that got a new name, because Git sees a new file;
   - a package whose tests run less than 70% of its lines, when `setup` changed a file of it.

7. Open the pull request. In the branch rules of the host, ask for the checks `stage`, `check` and `verify` in place of `hard-eng`.

After the merge:
- Each other clone runs `.he/hard-eng install` once after the pull. A branch that still holds the older version can be pushed at all times.
- `.claude/rules/` and `.agents/models.json` came with the older version and stay. Delete them when you do not use them. `PRODUCT.md` and `DESIGN.md` are your own text.
- To go back, revert the merge and put the old check into the branch rules again.
