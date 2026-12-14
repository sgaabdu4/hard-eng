# Machine check for HE-SLOWNESS-BUG

Type: grilling
Status: closed
Assignee: none
Blocked by: none

## Question

The goal asks to promote HE-SLOWNESS-BUG to a check. Which deterministic form does the owner accept?

Recommendation: two parts that depend on no machine speed. (1) The tests gate fails when a test file has no measured weight in the shard-times file. Today 64 of 499 files have none. (2) Each gate in `hard-eng.gates.json` may set its own fixed `seconds` budget below the 600 s limit; passing it fails the gate and names the slowest step. No default is derived from history: 3 times a 402 s p90 would pass the 600 s limit. A per-test time limit is not proposed: at a load average of 100 or more, wall times on this Mac rose about 2x, so a fixed per-test limit would fail at random.

## Resolution

Coordinator answer (14 Dec 2026): keep the missing-weight failure and per-gate `seconds` budgets, and add a per-file limit in CI only: the shard merge step fails a test file whose time is more than 3 times its committed weight and more than 30 s over it. Built in slice 6.
