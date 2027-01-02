# Take a new version

Read [the notes](https://github.com/sgaabdu4/hard-eng/releases) of each version after yours first.

1. Get `hard-eng.lock` of the release:

   ```sh
   curl -fsSL https://github.com/sgaabdu4/hard-eng/releases/latest/download/hard-eng.lock -o /tmp/hard-eng.lock
   ```

2. Make a worktree with the new version, and see there what it finds new:

   ```sh
   .he/hard-eng pin move /tmp/hard-eng.lock --into <new folder>
   cd <new folder>
   .he/hard-eng pin --base origin/main
   ```

   `origin/main` stands for the base branch in `hard-eng.json`.

3. `.he/hard-eng pin --base origin/main --write` writes down what may count as old. Repair the rest, commit, and open a pull request.

`pin move` can make a second commit that takes out old tools which nothing starts. Keep both commits: don't squash it into the move. If a check of the request refuses only the second commit, `git reset --hard HEAD~1` drops it. After a push, send the branch again with a push that has `--force-with-lease` and names `origin` and your branch; `pin move` prints that line. The new head needs a new review round.
