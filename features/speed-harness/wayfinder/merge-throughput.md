# Merge throughput

Type: grilling
Status: closed
Assignee: none
Blocked by: none

## Question

`ship` merges one PR at a time and refuses a head behind develop. Measured over the last 30 PRs, at most 9 of 66 CI runs (14%, about 54 CI minutes) were green runs run again after another merge: at most 1.2x. GitHub merge queue needs an organization-owned repository; this one is user-owned. Does the owner accept serial merges, or move the repository to an organization?

Recommendation: keep serial merges. The gain is small, and a move changes the owner, the Actions settings and every installed project's source address.

## Resolution

Decided as a Proposal in the plan: merges stay serial. A move to an organization is a repository setting, so only the owner can choose it.
