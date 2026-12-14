# Machine check for HE-SLOWNESS-BUG

Type: grilling
Status: closed
Assignee: none
Blocked by: none

## Question

The goal asks to promote HE-SLOWNESS-BUG to a check. Which deterministic form does the owner accept?

Recommendation: two parts that depend on no machine speed. (1) The tests gate fails when a test file has no measured weight in the shard-times file. Today 64 of 499 files have none. (2) Each gate in `hard-eng.gates.json` may set its own `seconds` budget, lower than the 600 s limit, from 3 times its recorded p90; passing it fails the gate and names the slowest step. A per-test time limit is not proposed: at a load average of 100 or more, wall times on this Mac rose about 2x, so a fixed per-test limit would fail at random.

## Resolution

Decided as a Proposal in the plan: the recommendation above, built in slice 6. The coordinator or owner may overrule.
