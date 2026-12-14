# Promote HE-SEND-LIMIT to a check

Type: research
Status: open
Assignee: none
Blocked by: none

## Question

The draft rule of slice 13 matches a known send call (email, SMS, push or chat SDK) inside code that a scheduler or queue starts, with no read of a stored count in the same handler. Run on sealed copies of the installed projects, how many findings are true and how many are false, for each pattern? A pattern with false findings is declined, and the count is recorded here; sends behind helpers stay guidance.

## Coordinator answer (14 Dec 2026)

Build a static check for the patterns a scan can see (slice 13). Open research: run the draft rule on real installed copies and count true and false findings; decline a pattern only with that count.
