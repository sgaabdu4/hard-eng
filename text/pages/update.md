# Take a new version

1. Get `hard-eng.lock` of the approved release. Newer ones are marked as pre-releases, and are for trials only:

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
