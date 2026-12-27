# Ship

The task ends at the delivery that the person named, not at the merge. Say the exact word: opened, merged, deployed, submitted, live.

1. Commit. Each commit holds one change, and its message says why.
2. `check` passes, then `hard-eng review --base <commit>` and, for changed screens, `hard-eng look`. A small change (guide `plan`) needs no review. A separate session that did not write the code answers each brief; store it with `--reply <file>`.
3. Repair all must-fix points in one go, each at its cause and in every place. Then test and review again. When the same file fails twice, change the approach. Decline a wrong point: `hard-eng review --base <commit> --decline <point> --reason <text>`; a reader judges the reason.
4. Push, and open one pull request; `hard-eng request write --base <branch>` drafts its body.
5. Wait without a loop: a monitor of the host, or one background command that ends when the checks end.
6. `hard-eng decide --repo <owner>/<name> --pr <number>` says what is missing. `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>` merges if allowed. On GitLab add `--gitlab <address>`.
7. Look at the result itself: the page, the job, the store entry with its build number. A green job is not that look.
8. Close the issue, stop what you started, and remove your branch and worktree: `git fetch origin`, then `hard-eng tidy` from the main checkout. A branch without a worktree is left for you.

- A release to production, a store submission, a change of live data and a deletion need the person's yes for that act: `hard-eng ask`.
- When access is missing, finish the rest and name the one step that is left, with its link.
