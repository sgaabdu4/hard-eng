# Promote HE-SEND-LIMIT to a check

Type: grilling
Status: closed
Assignee: none
Blocked by: none

## Question

The goal asks to move HE-SEND-LIMIT from guidance to a check. The rule's own `No check because:` line and the research say a static check cannot see whether code runs unattended or which call a provider bills. Does the owner accept that it stays guidance, or want a narrow check?

Recommendation: keep it guidance. A narrow form would match only known send calls (email, SMS, push SDKs) inside a timer or queue handler with no counter in the same file. That has a high false-positive rate, and it misses sends behind helpers.

## Resolution

Decided as a Proposal in the plan: HE-SEND-LIMIT stays guidance. The coordinator or owner may overrule.
