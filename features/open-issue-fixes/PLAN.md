# Four small fixes from open issues and the last review loop

Status: Complete

## Outcome + scope

- A push on a host Python without PyYAML no longer crashes when it weighs an earlier base pass (#895).
- A dart-decimate gate counts as a coverage reader: a local check leaves it to CI with the tests, and a full run starts it after them (#887).
- A review finding whose path has a stray leading `.` or `./` meets the decline that names the real path.
- In a dispute, a renamed copy of a capture takes the route of its bytes when every capture of those bytes names one route.

Non-goals: the picture identity owner of #888, the mutation report move of #889.

## Sources + coverage

Sources: issue #895 body, read in full; issue #887 body, read in full; the stray-dot decline fault from the owner-decision release review, read in full; the renamed-copy dispute fault that an installed project reported, read in full.
- #895 pre-push crash with no PyYAML, including its stdin suggestion (met with no re-exec: the hook reads YAML only in `runs_every_gate`, and the secret scan runs in a child `check` that gets the PyYAML runtime): In scope — A push with no PyYAML runs the check instead of reusing an earlier base pass
- #887 left to CI with the tests: In scope — The Dart template's dart-decimate gate is left to CI with the tests
- #887 order after the tests: In scope — A parallel dart-decimate or Fallow gate starts after the tests of its package
- Leading dot on a finding path: In scope — A `.features/...` or `./features/...` finding meets its `features/...` decline
- Renamed copy route: In scope — A renamed copy takes its route from its bytes only when they name one route
Reviewer: a fresh reader (sources and plan only, 2026-12-05) found: no test for the order part of #887 (added), no row for the refused Decision line itself (the renamed-copy row asserts the dispute clears the item), and the #895 stdin suggestion (recorded above as not needed).
Deliverables: None

## Repository context

Owners: `.hooks/push_text.py` (`runs_every_gate`), `.hooks/gate_schedule.py` (`reads_coverage`), `.hooks/challenge.py` (`unanswered_findings`), `.hooks/look_dispute.py` (`frame_routes`).
Same cause: each check refused or crashed on a fact it already had: a missing module is doubt, a coverage reader is named by its report type, a path exists without the dot, and the bytes name one route.
Single source: `reads_coverage` stays the one test for coverage readers; `frame_routes` stays the one route reader of a dispute.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: The maintainer asked to fix all open issues, fast and hard, with no check loosened (2026-12-05), and asked for the merge in the same thread: "Can you work fully autonomously to ensure all the issues are solved and merged and hard-eng is fully updated" (2026-12-05).

## Acceptance + steps

- [x] A push with no PyYAML runs the check instead of reusing an earlier base pass → `tests/test_push_reuse.py::test_a_push_on_a_python_without_pyyaml_runs_the_check_instead_of_reusing_an_earlier_base_pass`
- [x] A CI-owned push whose hook Python cannot import PyYAML does not crash; on the old code it fails at `ci_jobs.ci_check_gap`, the trace of #895 → `tests/test_gate_runner_ci_owned.py::test_a_ci_owned_push_on_a_hook_python_without_pyyaml_does_not_crash`
- [x] The Dart template's dart-decimate gate is left to CI with the tests → `tests/test_gate_runner_ci_owned.py::test_a_gate_that_reads_coverage_is_left_to_ci_with_the_tests`
- [x] A parallel dart-decimate or Fallow gate starts after the tests of its package → `tests/test_ci_speed.py::test_a_parallel_coverage_reader_starts_after_the_tests_of_its_package`
- [x] A `.features/...` or `./features/...` finding meets its `features/...` decline → `tests/test_ship_review_findings.py::test_a_stray_leading_dot_on_a_finding_path_still_meets_its_decline`
- [x] A dot path that names no file keeps its own name and stays open → `tests/test_ship_review_findings.py::test_a_dot_path_that_names_no_file_keeps_its_own_name`
- [x] A renamed copy takes its route from its bytes only when they name one route, so the owner's Decision line clears the item → `tests/test_look_decision_reach.py::test_a_renamed_copy_takes_its_route_from_its_bytes_only_when_they_name_one_route`
- [x] Two captures of the same pixels still keep their own routes → `tests/test_look_decision_reach.py::test_two_captures_of_the_same_pixels_keep_their_own_routes`

## Baseline + execution

Result: Passed
Evidence: develop `5a77d3293` passed its CI (Hard Eng and Canary). Each new test failed on the branch before its fix.
Execution: The coordinator, in the joined branch.

## Risks + recovery

A copy whose bytes match two routes stays unanswered, as before. A dot path is changed only when the dotted path does not exist and the plain one does. Recovery: revert the commits.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Focused tests passed: push reuse (10), CI-owned gates (9), ship review findings (29), dispute, placement and reach (67). The 16 static gates passed after a format fix. Reader tests of `he-ship/references/checks.md`: see the joined branch run.
E2E: N/A — check rules proved by the tests above.
Real service: N/A — no outside service is called.
Retro: (1) Escaped bugs: #895 and #887 were on the base branch; each now has a test that failed on the old code. (2) None — the leading-dot and renamed-copy faults are each guarded by their own tests.

Delivery target: Merge
Delivery: Pending — required remote proof.
