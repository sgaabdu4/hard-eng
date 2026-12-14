# Device budget baselines

Type: research
Status: open
Assignee: none
Blocked by: none

## Question

What do cold start, slow-frame share and peak memory measure on one fixed low-end Android device and one iPhone, in profile mode, for the Flutter scaffold, over 5 runs each? And what spread do throttled lab runs of LCP, INP and CLS show for the web scaffolds? The spread decides whether a blocking ceiling is stable. Until then these stay out of the checks; web bytes and app size go ahead in slice 12.

The answer gives each metric (cold start, slow-frame share, peak memory, web INP as the main-thread case, LCP, CLS) a dated disposition: the spread that justifies a budget (for example a run-to-run spread under 10%), the journey that drives it, and what happens when the spread is too high (the metric stays a report). Each adopted ceiling gets an acceptance test that fails when a run passes it.
