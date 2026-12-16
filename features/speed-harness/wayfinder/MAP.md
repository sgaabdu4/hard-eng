# Speed harness map

## Destination

Each open decision of the [speed harness plan](../PLAN.md) has an answer, so every slice can go to a builder. Building the slices is outside this map.

## Notes

Domain: Hard Eng checks, hooks and CI. Skills: he-plan, research, he-build. Participation: autonomous under the coordinator; the owner answers the grilling tickets. Standing preferences: no hook gets slower; no new machinery where removal works; no niche cases; every new rule reaches every installed project through `update-pr` and `adopt`.

## Decisions so far

- [HE-SLOWNESS-BUG check: missing weight, per-gate seconds and a CI per-file limit](slowness-check.md)
- [Merges stay serial](merge-throughput.md)

## Not yet specified

- Where the 5 s to 8 s before the first Stop gate goes (imports are 0.8 s). Slice 4 measures it first.

## Out of scope

- A warm runner image or a persistent public runner: cost and trust model (see [sources](../sources.md)).

## Tickets

- [Promote HE-SEND-LIMIT to a check](send-limit-check.md): decided, CI checks direct Appwrite email in recognized handlers and their same-file `waitUntil` helpers
- [Machine check for HE-SLOWNESS-BUG](slowness-check.md): grilling, closed
- [Merge throughput](merge-throughput.md): grilling, closed
- [Rule reach for the cost, offline and byte rules](rule-reach.md): research, open
- [Loop-call and nested-read precision](loop-call-precision.md): research, open
- [Local Semgrep reuse miss](semgrep-local-miss.md): research, open
- [Device budget baselines](device-baselines.md): research, open
