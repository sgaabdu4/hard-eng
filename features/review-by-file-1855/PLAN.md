# Independent reviews: a second session on another machine can do one (#1855)

Status: Ready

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

- [ ] Regression: a session in a second clone does the review, and the asking checkout records it → `tests/test_challenge_away.py::test_a_session_in_a_second_clone_does_the_review`; fixed files `.hooks/challenge_away.py`, `.hooks/challenge_host.py` and `.hooks/deliver.py`
- [ ] Logic: the asking session writes its open request to a file, and only when it has one → `tests/test_challenge_away.py::test_only_an_open_request_of_this_session_is_sent`
- [ ] Logic: a second clone gets the same review text as a session in the asking checkout, also in a later round → `tests/test_challenge_away.py::test_a_later_round_carries_the_earlier_review`
- [ ] Logic: the task is refused to the asking session, to a session with no mark, in a changed checkout, at another commit and with another branch point → `tests/test_challenge_away.py::test_the_task_is_refused`
- [ ] Logic: the answer goes to a file, and is refused when the reviewing checkout changed or the text has no exact verdict line → `tests/test_challenge_away.py::test_the_reviewing_checkout_hands_in_no_answer`
- [ ] Logic: an answer is recorded one time, for the asking session's own open request, and refused when a file or the asking checkout was changed → `tests/test_challenge_away.py::test_the_answer_is_refused`
- [ ] Logic: the tests of the way inside one checkout pass with no edit → `tests/test_challenge_host.py::test_a_host_session_takes_the_task_and_its_answer_is_the_record`

## Baseline + execution

Result: Passed
Evidence: On the base a session in another clone gets "no open request has this token", and in another worktree "this is another checkout than the one that asked".
Execution: One builder. Order: this plan, the red tests, the fix, the record of the results. A reader with no context then tries to get a false review accepted.

## Risks + recovery

- No check is weaker: the way inside one checkout keeps its checks, and the new way runs the same ones on both sides.
- Cost: no hook loads the new module.
- Privacy: the request holds the review text, which quotes the change. Move the file only to a place that may hold the code.
- Limit: the asking session and its checkout must stay as they are until the answer is recorded, as for a review inside one checkout.
- Limit: the command prints how to use the two files; the rule text in `challenge.md` does not name them yet.
- Recovery: revert the fix commit. An open request of the new way is then an open request of the old one.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the tests run the command's own functions in two clones.
Real service: N/A — no outside service is called.
AI calls: N/A — the product calls no model.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
