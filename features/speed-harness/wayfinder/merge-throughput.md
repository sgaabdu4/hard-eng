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
  - "overlap candidate": every other changed file was also changed on develop in between;
  - otherwise, an own change or a fix after a red run.
- Base movement must be established to attribute a repeat to develop. The original count grouped 12 repeats and 7 overlap candidates as a possible upper bound. Patch review confirmed two green reruns on 14 Dec. The other five overlap candidates contribute only to the upper bound.
- For each confirmed rerun, replaying the earlier head on the newer develop base reproduced the later tree outside `pyproject.toml`. The replay conflicted on `known_first_party`. The later tree kept develop's entries and added exactly the earlier head's entry, with identical content elsewhere in the file. See the [first run](https://github.com/sgaabdu4/hard-eng/actions/runs/49058020030) and [rerun](https://github.com/sgaabdu4/hard-eng/actions/runs/49228548030), and the [second run](https://github.com/sgaabdu4/hard-eng/actions/runs/49307128881) and [rerun](https://github.com/sgaabdu4/hard-eng/actions/runs/49313557224).
- Billed minutes are 0: the repository is public and uses standard GitHub runners (the run timing API reports `total_ms: 0`). Cost below is runner minutes, the sum of job durations, and run wall time.

**Measured.**

| | 13 Dec | 14 Dec | Both days |
|---|---|---|---|
| PRs merged | 25 | 23 | 48 |
| CI runs (`Hard Eng`) | 64 | 54 | 118 (2.5 per PR) |
| Green repeat runs (base advance not checked) | 8 | 4 | 12 |
| Overlap candidates | 2 | 5 | 7 |
| Patch-confirmed green reruns | 0 | 2 | 2 |
| Develop-driven runs, at most (repeats plus overlap candidates) | 10 (16%) | 9 (17%) | 19 (16%) |
| Runner minutes, all / develop-driven at most | 3,244 / 561 | 3,054 / 468 | 6,299 / 1,029 |
| Run wall minutes, develop-driven at most | 88 | 64 | 152 |
| Multiplier at most, runs / runner minutes | 1.19x / 1.21x | 1.20x / 1.18x | 1.19x / 1.20x |
| Multiplier at least, runs (patch-confirmed cases) | 1.00x | 1.04x | 1.02x |

The original timing aggregates support an upper bound for runner minutes and wall minutes.

- No PR had more than 2 candidate develop-driven runs.
- At most 6 PRs had final code green and waited unmerged at the same time.
- A green run takes 6.6 minutes at the median (9.5 at the 90th percentile).
- The median gap between merges was 30 minutes on 13 Dec and 40 minutes on 14 Dec.

The busy-day multiplier is between 1.02x and 1.19x in runs. Ready PRs generally rebased when their slot came. The larger cost is wall time. Merges came 30 to 40 minutes apart while a typical green CI run took about 7 minutes.

**Options, from primary sources.**

1. **GitHub merge queue.** It tests each PR "grouped into a `merge_group` with the latest version of the `base_branch`" and the PRs ahead of it. The GitHub docs say merge queues "are available in any public repository owned by an organization, or in private repositories owned by organizations using GitHub Enterprise Cloud". This repository is owned by a user (`isInOrganization: false`), so it cannot use one without a move. A move changes the owner and every installed project's source address. Not the smallest change.
2. **Loose status checks.** GitHub's protection on develop is already loose (`strict: false`); the up-to-date rule is Hard Eng's own `ship` check (`.hooks/shipping.py:855-860` on develop 8e0921187). Merging behind develop without a new run is the loose mode that GitHub's docs warn "may fail after you merge". That merges an untested tree. Declined.
3. **Test the PR's merge ref at merge time.** A `pull_request` run tests `refs/pull/N/merge` ("Last merge commit on the `GITHUB_REF` branch"). It does not run again when the base moves: its triggers are `opened`, `synchronize` and `reopened`. A fresh run at merge time still costs one run per PR each time develop moves, so it saves no runs. Develop also requires linear history, so the tested merge commit is not what a rebase merge lands. Declined.
4. **A tested train that moves develop by a direct ref update.** `ship` would rebase the ready PRs into one train, test its tip and then move develop to that tip. The project ships only through PR merges, and pre-push rejects a direct update to the base branch even when the tip is green. A `push` trigger for train branches does not change that. Declined.

**Recommendation.** Keep serial merges. No option above removes the repeat rounds within the PR merge path without a move of the repository or an untested merge.
- The two patch-confirmed reruns and the 19 candidates set the bounds at 1.02x to 1.19x in runs. The upper bound for time is about 1,000 runner minutes and 150 run wall minutes.
- The larger cost is the 30-to-40-minute gap between serial merges. That gap is not measured apart here, because it also includes agent wait time.
- The current slot rule holds repeats at or below 1.2x.

Sources:
- [Managing a merge queue](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue), with its availability note in the docs source: [gated-features/merge-queue.md](https://github.com/github/docs/blob/main/data/reusables/gated-features/merge-queue.md)
- [About protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
- [Events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)
- [Pull request merges](https://docs.github.com/en/pull-requests/reference/pull-request-merges)
