# Step 1b evidence before the remaining trials

The baseline is the accepted Linux run before the analyzer and file graph trials. A tested example alone does not establish a generated failure class. Timing logs are local because the checkout is private.

| Acceptance sentence | State | Evidence or gap |
|---|---|---|
| File graph, machine store, booking table and report reader work together | Not proven | The package graph has no file edges. The reader still needs generated failure trials. |
| The machine store shares passing results | Proven | The second-worktree tests in `tests/store.rs` restore the check and verification reports. |
| The booking table admits work and recovers leases | Proven | `src/booking/tests.rs` covers the simultaneous final slot, killed parent, damaged table, reused PID and 40,000 arrivals. |
| A no-change run starts no tool and ends under 0.1 s | Proven | `23-r3-t2-recheck.log` shows 20 warm hits, worst 66.059 ms, and three traces with no Bun starts. Repeat at the final head. |
| Two worktrees of one tree share each stored job result | Not proven | Five TypeScript jobs have second-worktree controls. The analyzer is absent. |
| A job kind excluded from storage stays uncached | Not proven | The warm switch-off scan always runs. The carried rule for a job without a valid report needs a repeated-run control. |
| A shared package test hit supplies its coverage file to changed-line cover | Not proven | The store tests cover hits and uncovered edits. Compare the restored coverage file and verdict with a clean run for both changes. |
| The app analyzer hit supplies its report to the merge decision | Not proven | No analyzer job or decision reader exists. |
| Both named jobs are stored and the reader passes its row | Not proven | The analyzer and generated report trials are missing. |
| Whole valid SARIF, JUnit, LCOV and JSON reports are read | Proven | The four whole-report controls in `tests/report.rs` pass. |
| Missing, malformed and partial reports fail even at exit zero for all four formats | Not proven | `tests/report.rs` has examples, without generated cuts and field mutations. |
| A skipped needed JUnit test fails | Proven | `junit_needed_test_that_is_skipped_or_absent_is_invalid` in `tests/report.rs`. Conflicting duplicate results still need a trial. |
| A lone CR widens coverage to every line of that source | Not proven | `23-cr-lcov.log` counts four lines for three LF lines. |
| On 20 past changes every known affected package, test and deploy unit is picked | Not proven | No history comparison yet. |
| The known set comes from a full build, changed outputs and planted failures | Not proven | No independent output comparison yet. |
| Extra work is counted separately | Not proven | No counts yet. |
| A resolved pick excludes a known unrelated package | Proven | `a_change_in_the_shared_package_picks_both_consumers_and_not_the_unrelated_package` in `tests/graph.rs`. Repeat for file edges. |
| An unresolved pick includes the whole relevant set | Proven | `a_consumer_that_cannot_be_resolved_widens_the_pick_to_every_package` in `tests/graph.rs`. Repeat for file edges. |
| Removing the last import catches the unchanged file | Not proven | The existing removal test covers a package link only. |
