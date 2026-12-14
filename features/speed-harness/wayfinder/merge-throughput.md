# Merge throughput

Type: grilling
Status: answered
Assignee: none
Blocked by: none

## Question

`ship` merges one PR at a time and refuses a head behind develop. Measured over the last 30 PRs, at most 9 of 66 CI runs (14%, about 54 CI minutes) were green runs run again after another merge: at most 1.2x. GitHub merge queue needs an organization-owned repository; this one is user-owned. Does the owner accept serial merges, or move the repository to an organization?

Recommendation: keep serial merges. The gain is small, and a move changes the owner, the Actions settings and every installed project's source address.

## Resolution

Decided as a Proposal in the plan: merges stay serial. A move to an organization is a repository setting, so only the owner can choose it.

## Answer (14 Dec 2026)

**Method.**
- `gh` reads only. I took the 48 PRs merged into develop on 13 and 14 Dec, with every run of the main `Hard Eng` workflow on each PR's branch and the jobs of every attempt. The other required check, `canary`, is light and is not counted.
- For each run, I took the fingerprint (`git patch-id --stable`) of the PR's diff from its merge base with develop. I classed each run against the run before it on the same PR:
  - "repeat": the same diff, or only plan files changed;
  - "adapting to develop": every other changed file was also changed on develop in between;
  - otherwise, an own change or a fix after a red run.
- Billed minutes are 0: the repository is public and uses standard GitHub runners (the run timing API reports `total_ms: 0`). Cost below is runner minutes, the sum of job durations, and run wall time.

**Measured.**

| | 13 Dec | 14 Dec | Both days |
|---|---|---|---|
| PRs merged | 25 | 23 | 48 |
| CI runs (`Hard Eng`) | 64 | 54 | 118 (2.5 per PR) |
| Green runs repeated only because develop moved | 8 | 4 | 12 |
| Runs adapting only to develop changes | 2 | 5 | 7 |
| Develop-driven runs in all | 10 (16%) | 9 (17%) | 19 (16%) |
| Runner minutes, all / develop-driven | 3,244 / 561 | 3,054 / 468 | 6,299 / 1,029 |
| Run wall minutes, develop-driven | 88 | 64 | 152 |
| Multiplier, runs / runner minutes | 1.19x / 1.21x | 1.20x / 1.18x | 1.19x / 1.20x |

- No PR had more than 2 develop-driven runs.
- At most 6 PRs had final code green and waited unmerged at the same time.
- A green run takes 6.6 minutes at the median (9.5 at the 90th percentile).
- The median gap between merges was 30 minutes on 13 Dec and 40 minutes on 14 Dec.

So the busy-day multiplier is still about 1.2x. Ready PRs were not each sent back on every merge: owners rebased once, when their slot came. The larger cost is wall time. Merges are serial, and each one waits for one PR's rebase, push and fresh run, so merges came 30 to 40 minutes apart while the CI itself takes about 7.

**Options, from primary sources.**

1. **GitHub merge queue.** It tests each PR "grouped into a `merge_group` with the latest version of the `base_branch`" and the PRs ahead of it. The GitHub docs say merge queues "are available in any public repository owned by an organization, or in private repositories owned by organizations using GitHub Enterprise Cloud". This repository is owned by a user (`isInOrganization: false`), so it cannot use one without a move. A move changes the owner and every installed project's source address. Not the smallest change.
2. **Loose status checks.** GitHub's protection on develop is already loose (`strict: false`); the up-to-date rule is Hard Eng's own `ship` check (`.hooks/shipping.py:855-860` on develop 8e0921187). Merging behind develop without a new run is the loose mode that GitHub's docs warn "may fail after you merge". That merges an untested tree. Declined.
3. **Test the PR's merge ref at merge time.** A `pull_request` run tests `refs/pull/N/merge` ("Last merge commit on the `GITHUB_REF` branch"). It does not run again when the base moves: its triggers are `opened`, `synchronize` and `reopened`. A fresh run at merge time still costs one run per PR each time develop moves, so it saves no runs. Develop also requires linear history, so the tested merge commit is not what a rebase merge lands. Declined.
4. **A tested train that fast-forwards develop.** `ship` takes the ready PRs, which are already green on their own heads.
   - It rebases them in order onto develop, one on top of the next.
   - It force-pushes each PR branch to its place in the train, so each PR's head commit lies in the train.
   - The last PR's `pull_request` run tests the train tip. Develop is an ancestor of the tip, so the tested merge tree is the tip's tree.
   - When `hard-eng` and `canary` are green, `ship` moves develop to the tip with a fast-forward ref update.

   Why this works:
   - Develop's protection still needs the two checks on that commit, and it keeps `enforce_admins: true`.
   - GitHub then marks each PR as merged, because its head commits became reachable from the base ("indirect merges", per GitHub's pull request merges reference). This keeps the PR records.
   - Develop moves only to a tree that has passed.

   On a red train, `ship` drops the failing PR and retries the shorter train, or goes back to serial merges for that batch. A PR that becomes ready during a train run waits for the next train, so no run repeats.

**Recommendation.** Build option 4 as a `ship` train mode. It is the smallest change that removes the repeat rounds without merging an untested tree, and it needs no move of the repository.
- On these two days it would have removed the 19 develop-driven runs: about 1,000 runner minutes and 150 run wall minutes, the 1.2x.
- It also replaces one serial rebase, run and merge round per PR with one round per batch, which is where the 30-to-40-minute merge gaps come from.
- The run savings alone are modest, so the main gain is merge wall time. That gain is not measured here, because the gaps also include agent wait time.
- One precondition still needs proving on a test repository: a ref update to develop is accepted when the required checks on the tip come from the `pull_request` run of the last PR. If it is refused, add a `push` trigger for train branches to both required workflows.
- Until the train mode ships, the current slot rule holds repeats near 1.2x, and merges stay serial.

Sources:
- [Managing a merge queue](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue), with its availability note in the docs source: [gated-features/merge-queue.md](https://github.com/github/docs/blob/main/data/reusables/gated-features/merge-queue.md)
- [About protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
- [Events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)
- [Pull request merges](https://docs.github.com/en/pull-requests/reference/pull-request-merges)
