# Independent reviews: a second session on another machine can do one (#1855)

Status: Complete

## Outcome + scope

A session in another clone, also on another machine, can do the independent review that `challenge` asks for. The open request and the answer travel as two files. The asking checkout records the answer only for its own open request, one time, and refuses it when a file or a checkout was changed. The way inside one checkout stays as it is. Non-goals: how the files are moved, a proof of who wrote an answer, `ship`, and rule text.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1855, read in full
Reviewer: Not needed — one small source, read in full
Deliverables: None

- #1855, step 1 `--send`: In scope — the asking session writes its open request to a file, and only when it has one
- #1855, step 2 `--take`: In scope — a second clone gets the same review text as a session in the asking checkout
- #1855, step 2, the refusals: In scope — the task is refused to the asking session, to a session with no mark, in a changed checkout, at another commit and with another branch point
- #1855, step 3 `--answer`: In scope — the answer goes to a file, and is refused when the reviewing checkout changed or the text has no exact verdict line
- #1855, step 4 `--receive`: In scope — an answer is recorded one time, for the asking session's own open request, and refused when a file or the asking checkout was changed
- #1855, "The way inside one checkout stays as it is": In scope — the tests of the way inside one checkout pass with no edit

## Repository context

Owners: `.hooks/challenge_host.py` (the request, the task and the answer of a second session); `.hooks/challenge_away.py` (new: the two files); `.hooks/deliver.py` (the command line)
Reuse: the checks of the task, the answer and the record are the functions of the way inside one checkout: `task_problem`, `task`, `answer`, `snapshot`, `save`.
Same cause: None — no other command ties its result to one checkout and needs a second session.
Single source: the review text is made one time, by the asking checkout, because only it holds the earlier rounds of the branch. It travels in the request.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's words of 24 Dec 2026 ask for it: "Is there no way of just doing it in the cloud? You just need to spin up another one to check the previous one". And the handover of 23 Dec 2026 says "Decide design questions yourself".
Decision: the commit in the request fixes the tree, so the tree is not sent as a value of its own.
Decision: the asking checkout keeps the digest of the request that it sent last. An answer names the digest that it answers. So an edited request, an older request and the request of another checkout are refused with one comparison.
Decision: the two files must lie outside the checkouts, because a new file in a checkout ends its review.
Decision: a session reports its own mark, as inside one checkout. A digest finds a changed file, not a forged one. The check is as strong as today's, not stronger.

## Acceptance + steps

- [x] Regression: a session in a second clone does the review, and the asking checkout records it → `tests/test_challenge_away.py::test_a_session_in_a_second_clone_does_the_review`; fixed files `.hooks/challenge_away.py`, `.hooks/challenge_host.py` and `.hooks/deliver.py`
- [x] Logic: the asking session writes its open request to a file, and only when it has one → `tests/test_challenge_away.py::test_only_an_open_request_of_this_session_is_sent`
- [x] Logic: a second clone gets the same review text as a session in the asking checkout, also in a later round → `tests/test_challenge_away.py::test_a_later_round_carries_the_earlier_review`
- [x] Logic: the task is refused to the asking session, to a session with no mark, in a changed checkout, at another commit and with another branch point → `tests/test_challenge_away.py::test_the_task_is_refused`
- [x] Logic: the answer goes to a file, and is refused when the reviewing checkout changed or the text has no exact verdict line → `tests/test_challenge_away.py::test_the_reviewing_checkout_hands_in_no_answer`
- [x] Logic: an answer is recorded one time, for the asking session's own open request, and refused when a file or the asking checkout was changed → `tests/test_challenge_away.py::test_the_answer_is_refused`
- [x] Logic: an answer file inside the asking checkout is refused before the request closes, and the printed steps name a folder outside it → `tests/test_challenge_away.py::test_an_answer_inside_the_asking_checkout_can_be_moved_out_and_received`
- [x] Logic: a cut diff is read in the clone before its answer travels, and needs the commit of the last review there → `tests/test_challenge_away.py::test_a_cut_diff_is_read_in_the_clone_before_its_answer_travels`
- [x] Logic: a change of the new module ends a carried review → `tests/test_challenge_away.py::test_a_change_of_any_review_module_ends_a_carried_review`
- [x] Logic: the tests of the way inside one checkout pass with no edit → `tests/test_challenge_host.py::test_a_host_session_takes_the_task_and_its_answer_is_the_record`

## Baseline + execution

Result: Passed
Evidence: On the base a session in another clone gets "no open request has this token", and in another worktree "this is another checkout than the one that asked".
Execution: One builder. Order: this plan, the red tests, the fix, the record of the results. A reader with no context then tries to get a false review accepted.

## Risks + recovery

- No check is weaker: the way inside one checkout keeps its checks, and the new way runs the same ones on both sides.
- Cost: no hook loads the new module.
- Privacy: the request holds the review text, which quotes the change. Move the file only to a place that may hold the code.
- Limit: the asking session and its checkout must stay as they are until the answer is recorded, as for a review inside one checkout.
- Limit: when the diff of a later round is too long for the review text, the clone needs the commit of the last review. `--take` names it when it is missing.
- Limit: the command prints how to use the two files; the rule text in `challenge.md` does not name them yet.
- Recovery: revert the fix commit. An open request of the new way is then an open request of the old one.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over `3519891d8`. The 37 tests of the two clones pass, and the Regression test fails on the tree before the fix (`red_proof.py`: `bad: 0`). The test files that name a changed module: 28 files, 999 passed and 7 failed; those 7 need a user that is not root, `ssh-keygen` or another Git or tool set-up, and fail on this cloud machine without this change too. `check --static` and `check --quick` passed. Cost: `hook_work.py --base 3519891d8`: for stop, pre-push, session, guard and guard-sibling no count is above the base and the CPU time is inside the control band.
Reader: a reader with no context tried to get a false review accepted and ran each try. None got through: the same session on both sides, an answer used twice or after an amend, an answer to an older request, a base request, a mix with the way inside one checkout, a shared Git folder, a clone in another state, and odd file names. It found six other points, all repaired: the new module was missing from the files whose change ends a carried review; a cut diff could leave a later round stuck; `--receive` did not show what blocks; a cut diff can need a commit that the clone does not have; an answer could overwrite another file; and one check was not needed. No reader has read these repairs.
Review: the independent review through `challenge` found that an answer file put inside the asking checkout ended the review. It is refused now before the request closes, and both printed steps say where the file goes.
Not checked: a run on two real machines, and the full test suite, which runs in CI.
E2E: N/A — no user journey; the tests run the command's own functions in two clones.
Real service: N/A — no outside service is called.
AI calls: N/A — the product calls no model.
Retro: The new module was missing from the list of the files whose change ends a carried review. Prevention: `tests/test_challenge_away.py::test_a_change_of_any_review_module_ends_a_carried_review` reads each module of that name.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
