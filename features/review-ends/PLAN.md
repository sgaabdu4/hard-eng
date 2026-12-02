# Make the independent review end: one open round, three kinds of point, then closing rounds

Status: Complete

## Outcome + scope

The independent review (`challenge`) now ends by rule. The first review of a change is its one open round: the reviewer lists every fault, and before it reports a point it decides whether the point is real, remote, or more than the outcome needs. It reports only the real ones. A point that it leaves out needs no fix and no `Review declined:` line. While the last review of a branch ended with findings, the next run is a closing round: the reviewer gets those points, sorts each again, and reports again only a real point that is still there. A new point does not count in a closing round, in old code or in a fix. Hard Eng marks it in the stored review, and a closing round with no counted point is clean. Before, every round was an open hunt, each fix was new code to hunt in, and a review ended only when a reviewer happened to return no point. Non-goals: which changes need a review, who reviews, the ship rules for a finding that nothing answers, and the design review (`look`).

## Sources + coverage

Sources: the maintainer's words in session, read in full: "why the heck is it always finding new stuff? That shouldn't be happening. You should have found all the issues in the first instance itself and you should make a decision on whether it's an actual issue, or it's just overcomplicating it, or whether it's something that's so remote that it would never ever happen. There's no point in even fixing that and declining it." The review records of two repositories, read in full with a script that counted them. In one installed project, one reviewer ran 18 rounds in three hours on two branches: every round ended with findings, 276 finding lines in all, and at least 154 of them named the fix for an earlier point. In this repository, one change had four rounds with 12, 8, 9 and 12 points, 41 finding lines, 30 of them about an earlier fix.
Reviewer: N/A — one source
Deliverables: None

- All points come in the first round: In scope — The reviewer is told to sort each point and to leave out the remote and the unneeded
- A decision on each point, real, remote or more than needed, with no fix and no decline for the last two: In scope — The reviewer is told to sort each point and to leave out the remote and the unneeded
- Later rounds find no new point: In scope — A new point in a closing round is not counted and the round is clean

## Repository context

Owners:
- `.hooks/challenge.py` owns the reviewer's task and the review records. The task text is now four parts: `TASK`, `KINDS` (the three kinds), `HUNT` (the open round) and `VERDICT`. `closing_lines` decides whether a run is a closing round, `closing_prompt` writes its task, and `closed` settles its text and outcome. `save` calls `closed`, so both routes of the command get the same rule: the local agent programs and a session of the host harness.
- `.hooks/challenge_host.py` (`host_review`) is the entry of the command. Its local route now shows a completed review of the commit and starts no second one, as its host route already did.
- `.agents/skills/code-review/references/challenge.md` is the guide that the reviewer reads. It states the three kinds and the one open round.

Same cause: the review had no end rule. A review ended only on a verdict with no finding. Each answer to a finding made a new commit, the new commit needed a new review, and that review was a new open hunt by a session with no stake in the earlier rounds. A reviewer that is asked for faults finds some, so the chance of an empty round did not rise from round to round. The task text made it worse in two ways. It counted a rare case as a fault, so a fix could always be said to miss a rarer case. And since the last release it told later rounds to hunt in the code of earlier fixes. The counts under Sources show the result: most points of a later round were about the fix for an earlier point. Searched the other model review that ship reads, the design review: it has the same shape, a verdict with no Fail from a reviewer that judges again on each run. It is not changed here.

Decision: three parts, each from the maintainer's words.

- One open round. The first review is the open hunt, and its task says so. While the newest earlier review of the branch ended with findings that name a file and line, a run is a closing round. A clean review ends the closing rounds; later commits then get an open round with the earlier reviews, focused on the changes since the last review, as before the last release. Findings that name no file and line cannot be checked again by name, so the next round stays open. A second run of the command at a commit that has a completed review of the whole branch starts no reviewer: it shows that review. So nobody gets a second hunt, or a second answer, for the same commit. A review from a named commit (`--base`) still runs.
- Three kinds. Before it reports a point the reviewer decides: real (normal work with the change meets it, or it breaks a project rule or a security boundary), remote (it needs a coincidence that normal work does not produce), or one that asks for more than the outcome needs (its remedy is a hardening, a fallback or a wider check for a case that does not fail in normal work). A part that the change itself adds and the outcome does not need is real, and it stays open in a closing round until it is removed or declined. Only a real point is reported, with why normal work meets it. The sentence "a rare one counts" is removed. A closing round sorts each point again by the same rule, so a remote point of an older review drops out there.
- No new point in a closing round, by code and not by trust. The reviewer gets the whole last review, with its steps and reasons, and the plan decisions. The limit for that review is 96,000 bytes, four times the limit of a later open round, since a closing round passes one review and no other. A review above that limit is cut and followed by every file:line of it, so no point is hidden. The reviewer is told to report a point again under the same file:line that the last review gave it. A file:line can now hold the brackets and round brackets of a route folder, for the closing round, for ship and for a decline. `closed` counts a finding only under such a file:line. It marks any other finding line `Not counted, new in a closing round:`, which the reader of findings at ship does not take for a finding, and with no counted line it sets the verdict to clean. So the set of points can only shrink from round to round. The record of a closing round holds `closing`, and the ship line ends with `closing round`.

The text of the last release that sent later rounds into the code of earlier fixes is removed from the task of a later open round. That task no longer asks for each earlier finding again: a review that ended clean settled every point before it, and a point is reopened only with new evidence from the new changes.

Single source: `closing_lines` in `.hooks/challenge.py`, for the task and for the stored result.

Escaped bug: the fault is on `main`. The tests of the review proved what each round's task says and that a finding blocks ship. None asked what makes a series of rounds end, because each test ran one or two rounds with a stand-in reviewer. The new tests give the stand-in reviewer a new point in a second round and prove that it does not count.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer gave the rule in session, with the words under Sources.

Review declined: .hooks/challenge.py:436 another fault at the file:line of an old point counts as the old point :: the remedy asks for more than the outcome needs: an identity for each finding is new stored state. The case fails to the strict side: the round stays at findings and the session must look at that line again. No new point can enter at a line that the open round did not name.

Removed test: tests/test_challenge_rules.py :: test_a_re_review_names_what_a_fix_left_behind_and_can_ask_to_cut_a_fix_back :: it proved that a later round is told to look for faults in the code of earlier fixes and to list every fault of that focus; that instruction is the cause of the rounds that do not end and is removed. `test_the_round_after_findings_only_checks_the_points_of_the_last_review` and `test_a_new_point_in_a_closing_round_is_not_counted_and_the_round_is_clean` prove what a later round does now.

## Acceptance + steps

- [x] The reviewer is told to sort each point and to leave out the remote and the unneeded → `tests/test_challenge_rules.py::test_the_reviewer_sorts_each_point_and_leaves_out_the_remote_and_the_unneeded`
- [x] The round after findings only checks the points of the last review → `tests/test_challenge_rules.py::test_the_round_after_findings_only_checks_the_points_of_the_last_review`
- [x] A new point in a closing round is not counted and the round is clean → `tests/test_challenge_rules.py::test_a_new_point_in_a_closing_round_is_not_counted_and_the_round_is_clean`
- [x] A point that is still open keeps the closing round at findings → `tests/test_challenge_rules.py::test_a_point_that_is_still_open_keeps_the_closing_round_at_findings`
- [x] A point on a route path is checked again and a decline answers it → `tests/test_challenge_rules.py::test_a_point_on_a_route_path_is_checked_again_and_a_decline_answers_it`
- [x] A second run at the same commit shows its review and starts no reviewer → `tests/test_challenge_rules.py::test_a_second_run_at_the_same_commit_shows_its_review_and_starts_no_reviewer`
- [x] A closing round gets the whole last review and every point of a cut one → `tests/test_challenge_rules.py::test_a_closing_round_gets_the_whole_last_review_and_every_point_of_a_cut_one`
- [x] The round after a clean review or after points with no place is open → `tests/test_challenge_rules.py::test_the_round_after_a_clean_review_or_after_points_with_no_place_is_open`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`5e3e26838`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, tests first.

## Risks + recovery

- Code that is written after the open round gets no open hunt. A fix is checked against the point that it answers, and the tests, the gates and CI run on it as on any code. Ship names the review a closing round, so a reader of the PR sees it. A branch that takes a large new piece of work after its open round gets no hostile read of that piece until a review of the branch ends clean.
- The first round can miss a real fault, and a later round no longer catches it. That is the price of an end. Before, a later round could catch it, and the rounds did not end.
- Which points are remote is the reviewer's decision, and a reviewer can sort a real fault as remote. The task gives the test: does normal work with the change meet it.
- A reviewer in a closing round can write a new point that is real. It is kept in the stored review, marked as not counted, so the working session can read it. Nothing makes the session act on it.
- The reviewer is told to keep the file:line of a point exactly. A reviewer that reports an open point under a new line number has that line marked as not counted, and the point drops out.
- Findings that name no file and line give an open round again.
- Two different faults at one file:line are one point for a closing round.
- No run with a real reviewer program is in the tests, so they prove what the reviewer is told and what the code does with its answer, not how well a reviewer sorts. The first real run was the open round of this change: nine points, none of them a coincidence of two sessions, against 12, 8, 9 and 12 points in the four rounds of the change before it.

Recovery: revert the commit on `develop`. A record with `closing` is read by the old code as a plain record.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: on the released code four of the first five new tests failed; the fifth guards the open round, which holds under both rules. The open round of this change then made nine points: seven are fixed with three more tests that failed before their fix, one is declined above, and one was a row of this plan that claimed more than its test proves. The closing round that followed could report only those nine again. It reported two, and both are fixed: a review of more than 20,000 bytes reached the closing round cut, and a second run at one commit could bring back points that a clean round had dropped. With the change the tests pass, and the review tests pass with them, 121 of 121 (`tests/test_challenge.py`, `tests/test_challenge_host.py`, `tests/test_challenge_rules.py`, `tests/test_ship_review_findings.py`). Six older tests asked for the old task of a round after findings; five now ask for the closing round, and one is removed with its reason above.
E2E: N/A — no interactive journey; the tests run the command with a stand-in for the reviewer program.
Real service: N/A — the change calls no outside service.
Retro: The last release tried to end the rounds by asking the reviewer for more in each round. It gave more points in each round and no end. A loop ends by a rule about the loop, not by a better step inside it. The rule here came from asking what can enter a later round: nothing new. When a gate waits for an empty answer from a model, ask what makes that answer more likely on each try; when nothing does, the gate needs an end rule.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, `challenge`, PR to `develop`, CI, then a release to `main`.
