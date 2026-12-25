# Ship

The task ends at the delivery that the person named: a pull request, a merge, a deploy or a store release. A merge is not the end when they asked for more. Say the exact word: opened, merged, deployed, submitted, live.

1. Commit everything. Each commit holds one change, and its message says why.
2. Find every fault first, on one commit: `check` passes, then `hard-eng review --base <commit>` and, for changed screens, `hard-eng look`. A small change (guide `plan`) needs no review; a long document inside a package does. Review a long change after its first behavior. A separate session that did not write the code answers each brief; store it with `--reply <file>`.
3. Repair all must-fix points in one go, each at its cause and in every place. Test and review again: that round reads only what is new. When the same file fails twice, change the approach. Decline a wrong point with its reason: `hard-eng review --base <commit> --decline <point> --reason <text>`.
4. Push, and open one pull request; `hard-eng request write --base <branch>` drafts its body. Write the problem and the result for a reader who does not know the code, then how it was proved, and how to undo it. No secret, no customer data, no private path.
5. Wait without a loop: a monitor of the host, or one background command that ends when they end.
6. `hard-eng decide --repo <owner>/<name> --pr <number>` says what is still missing. `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>` merges when it allows it. Joins and releases go the same way.
7. After the merge look at the result itself: the page, the job, the store entry with its build number and review state. A green job is not that look.
8. Close the issue, remove your branch and worktree, and stop what you started.

- A release to production, a store submission, a change of live data and a deletion need the person's yes for that act: `hard-eng ask`.
- After a push that was cut off, read what the host has before you try again.
- When the branch is old, read what the base changed. If the base already has the result, stop and say so.
- When access is missing, finish the rest and name the one step that is left, with its link.
