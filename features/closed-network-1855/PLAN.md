# Independent reviews: a machine that may not read a registry can still ask for one (#1855)

Status: Complete

## Outcome + scope

Before a review, `challenge` runs the quick, static and scan gates. On a cloud machine one of them fails, because the network refuses its registry with HTTP 403, so no review can start there. After this change the request goes on when a refused registry is the only failure, and it names the gate that did not run. Each other failure still stops it. Non-goals: the gates themselves, `check`, `ship` and CI, which judge as before.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1855, read in full
Reviewer: Not needed — one small source, read in full
Deliverables: None

- #1855, a review by a session on another machine; a trial with two real clones found that `challenge` did not start on a cloud machine: In scope — a gate that fails only because its registry refuses this machine does not stop the request, and each other failure does

## Repository context

Owners: `.hooks/challenge_host.py` (`code_gates`: the gates before a review)
Reuse: the list of failures that `check` prints at its end (`.hooks/run_recap.py`) and its `FAIL` lines.
Same cause: None — no other command needs a passing check on a machine that only asks for a review.
Single source: `check` decides what failed; this change only reads its answer.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's words of 24 Dec 2026 ask for reviews in the cloud: "Is there no way of just doing it in the cloud?". And the handover of 23 Dec 2026 says "Decide design questions yourself".
Decision: only HTTP 403 counts. It says that this machine may not ask. A spent rate limit of GitHub is a 403 too, but it names itself and stops the request. A timeout, another HTTP error or a lost connection can pass on a second run, so it stops the request as before.
Decision: a gate that compares pins with a registry says nothing about the lines under review. CI runs it on each pull request, so a stale pin cannot reach `develop` this way.
Decision: the request goes on only when each listed failure is such a gate and each `FAIL` line says so. A plan fault, a missing list or one other failure stops it.

## Acceptance + steps

- [x] Regression: a check that fails only at a registry with HTTP 403 does not stop the request → `tests/test_challenge_closed_network.py::test_only_a_refused_registry_does_not_stop_the_request`; fixed files `.hooks/challenge_host.py`
- [x] Logic: a gate that fails only because its registry refuses this machine does not stop the request, and each other failure does → `tests/test_challenge_closed_network.py::test_only_a_refused_registry_does_not_stop_the_request`

## Baseline + execution

Result: Passed
Evidence: On the base, `challenge` in a fresh clone on a cloud machine ends with "gate failed: ./source-freshness" after "Registry unreachable: HTTP Error 403: Forbidden", and no request is made.
Execution: One builder. Order: this plan, the red test, the fix, the record of the results. A reader with no context attacks it by running it.

## Risks + recovery

- One gate checks several pins. When one registry refuses, a stale or wrong pin that the gate found before is not shown here, also when the change itself edits that pin. CI judges it.
- A stale pin that this machine cannot see is found later, in CI. Its repair is a new commit, which can need one more review round.
- Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the head of the change that lets a review travel (`376237733`). The two rows with a refused registry fail before the fix and pass after it (`red_proof.py`: `bad: 0`); all 15 rows pass now. The tests of `challenge` that call the gates pass. `check --static` and `check --quick` passed. On a cloud machine, `challenge` in a fresh clone names the gate and makes the request.
Reader: a reader with no context ran 12 small projects through a real `check` with a real 403, and one full run. No failure of lint, types, a plan, a rule or a lock file got past the change, and the 403 keeps no other gate from running. Three points are repaired: a spent rate limit counted as a refusal, a listed fault that is no gate was read as one, and the plan did not name the pin that a refusal hides.
Not checked: the independent review through `challenge` is still owed, and the full test suite, which runs in CI.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: The first build of cloud reviews was tested only with replaced gates, so nobody saw that the gates fail there. Prevention: `tests/test_challenge_closed_network.py::test_only_a_refused_registry_does_not_stop_the_request`, and a trial with two real clones before the hand-over.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
