# Let a session of the host harness run the independent review

Status: Complete

## Outcome + scope

Inside an agent session, `challenge` asks the agent first: can your harness start a separate session on another agent or model? Hard Eng names no harness. When it can, the working session gives that session one line. The new session runs `challenge --task <token>` and gets its assignment from Hard Eng, reviews, and runs `challenge --answer <token>` to hand its review to Hard Eng. The working session writes neither the assignment nor the result. When the harness cannot, the agent runs `challenge --local`, which is the old `challenge`: the local agent programs. Outside an agent session plain `challenge` runs the local programs as before. Non-goals: the review of screen pictures in `look`; a signed record; a check of the model or effort that the harness used.

## Sources + coverage

Sources: GitHub issue 822 of this repository, read in full. The maintainer's request in session, read in full: ask the agent whether its harness can run the review, fall back to the local programs when it cannot, and bind the route to no one harness. The help text of the T3 Code CLI 0.1.14, a nightly build (`t3 thread start --help`), read in full: it can start a session on another provider with a model and an effort, and it has no read-only choice.
Reviewer: a subagent that saw only the three sources and this plan compared them. It confirmed each stated fact of the sources. It found the main fault of the first form: the local programs still ran first, and Hard Eng named the host route only after all of them had failed, against both sources. `challenge` now asks first. It named three things with no row, which have rows now (the second part of the issue, the read-only lock, the model and effort), and four risks: no model or effort in the request, a late host route, a session started in another checkout, and a working session that changes its own checkout. Each is answered in the code or named under the risks. A second subagent, which wrote none of the text, read the changed skill texts and every message of the command as three first-time readers, as the Reader row of the skill asks, in two rounds. Round 1 gave ten points on the first form, among them that asking twice ended a running review and that a refusal told the reviewing session to ask again. Round 2, on the new form, gave eight points for a reader and six places where text and code did not agree; the worst was that the working session would paste four lines to the new session, of which one made that session ask for a review of its own. All were taken: the one line now stands alone, the reviewing session cannot ask, a taken request prints a wait message with no offer to start a session, and each text says what the code checks.
Deliverables: None

- Hard Eng asks the agent before any local program runs: In scope — Challenge asks the working session before any local program runs
- The local programs stay the fallback: In scope — The local programs run on request and outside an agent session
- A host session does the review, and Hard Eng gives the task and takes the answer: In scope — A host session takes the task and its answer is the record
- A clean host review lets a big change be pushed, and shipping names it as a host session: In scope — A clean host review counts for the push of a big change
- Asking again does not end a running review: In scope — Asking again keeps the running review and says where it stands
- The reviewing session cannot replace the request that it works on: In scope — The reviewing session cannot ask and end its own task
- A completed review is shown, and a second one is not asked for: In scope — A finished review of the whole branch is shown and not asked for again
- The reviewing session cannot switch its task to the local programs: In scope — The reviewing session cannot drop its task for the local programs
- The command that the question names keeps a request made with a base: In scope — Asking again with no base keeps a request that was made with a base
- A base that is given is used: In scope — A base asks for a review also when one is finished
- The command that the question names reports the request of the session before an older review of the same commit: In scope — An open request is reported and not an older review of the revision
- A review that was refused is reported before an older review of the same commit: In scope — A refused review is reported and not an older review of the revision
- The command that the question names reports the request also in a repository with no branch point: In scope — An open request is reported where no branch point is found
- The working session cannot review itself: In scope — The session that asked, and one that cannot be told apart from it, get no task
- A session started in another checkout is told where to go: In scope — A session in another checkout is sent to the one that asked
- No other session hands in an answer: In scope — Only the session that took the task hands in
- A review during which the checkout changed gives no record: In scope — An answer is refused when the checkout changed during the review
- Other sessions keep working on their own branches: In scope — Work of another session on another branch does not refuse the answer
- A session with no write access gets a clear message: In scope — A session that cannot write the record is told so
- A reply with no verdict is no review, and the session can hand in again: In scope — An answer without an exact verdict is handed in again
- One request gives one record: In scope — A request is answered once
- A session of the same agent is not called independent: In scope — A host session of the same agent is marked as a fresh session
- A checkout that would change gets no request: In scope — A checkout with changed or new files gets no request
- A review of screen pictures by a host session: Proposal — `look` stays on the local programs, because a host session gives no proof that it opened each image and `look` accepts no review without that proof; yes — user, answer "ok" to the explained design in session, 2026-12-01 12:55
- Antigravity as a reviewer of `look`, the second part of the issue: Later — user, answer "ok" to the explained design in session, 2026-12-01 12:55: in its own plan and PR, `features/look-agy/PLAN.md`
- A signed record: Proposal — no signature in this change, because the records of `challenge` are plain files with no signature today on both routes, and a key kept on the same machine would not stop a forged record; yes — user, answer "okay you choose what is best" in session, 2026-12-01, after the three limits of this change were listed
- A read-only lock on the host session: Proposal — no lock, because Hard Eng cannot lock a session that the harness starts and that session must write the record; a check of the checkout before and after the review replaces the lock; yes — user, answer "ok" to the explained design in session, 2026-12-01 12:55
- A check of the model and effort of the host session: Proposal — no check, because Hard Eng sees which agent program reviewed and cannot see its model or effort; the question to the agent names the model and effort to choose; yes — user, answer "okay you choose what is best" in session, 2026-12-01, after the three limits of this change were listed

## Repository context

Owners:
- `.hooks/challenge.py` owns the review: the reviewed range (`covered_point`), the assignment (`prompt_for`), the verdict lines (`VERDICTS`), the record (`save`), what is printed about a record (`announce`), the line that shipping prints (`shipping_note`), and the test that a push reads (`_has_clean_challenge`).
- `.hooks/challenge_host.py` (new) owns the host route: the question, the request, the assignment for the new session, and the hand-in. It also decides between the two routes.
- `.hooks/deliver.py` owns the command line of `challenge`.

Same cause: `challenge` reached a reviewer only by starting a local agent program. A harness with working accounts for other agents was not used, and a failed local program ended the review as `not done`.
Single source: the host route calls the same `prompt_for`, `VERDICTS` and `save` as the local route, so both give the same assignment, read the same verdict and write the same record. The tail of `challenge()` that wrote and announced the record became `save` and `announce`, used by both.

Decisions:
- Hard Eng cannot call a harness. It prints one question and one line for the agent, and the agent acts. This binds the route to no harness.
- The question comes first. Inside an agent session plain `challenge` asks, and starts no local program. `--local` is the old behaviour. A session with none of the three session ids is no agent session and gets the old behaviour at once, so a person at a terminal and CI see no change.
- How the two sessions are told apart: each agent program gives its commands a session id (`CLAUDE_CODE_SESSION_ID`, `CODEX_THREAD_ID`, `ANTIGRAVITY_CONVERSATION_ID`). The request stores the ids of the working session. A session gets the task only when it has an id that the working session did not have. A subagent inside the working session has the same ids and gets no task; a subagent of this Claude Code session printed the same `CLAUDE_CODE_SESSION_ID` as the session itself.
- No read-only lock: the local route locks the reviewer read-only. A host session cannot be locked from here, and it must write the record. So the task stores a digest of the checkout (its commit, its branch, its changed and new files), and the answer is refused when the digest differs. Other branches are left out of the digest, because other sessions work on them in their own checkouts and would cause false refusals.
- A refused answer writes no record. On the local route `not done` means that every local reviewer was tried, and such a record lets a push pass when the PR says so. One failed host session is less than that, so it must not give the same pass. The request keeps the reason, and the next `challenge` of the working session prints it.
- Asking again gives the same token and says where the review stands. Only `--local`, another `--base`, a new commit or a refused answer ends a request. Plain `challenge` keeps a request that was made with a base. The session that took a request cannot ask for this revision and cannot start the local programs for it.
- The task and the answer belong to the checkout that asked. Both are refused in another checkout of the repository, and the hand-in command that the task prints names the checkout.
- Plain `challenge` shows a completed review of this revision that covers the whole branch, from either route, and asks for no second one. `--local` still starts a new review, as before.
- A message to the reviewing session ends with what it does next: give the message as its result and stop. It never tells that session to ask for a review.
- A session of the same agent as the working session is recorded as a fresh session, as on the local route, never as independent. Shipping names a host review as one.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer asked in session for issue 822 to be fixed, redirected the first part to this design ("ask the llm if they have the option to do it if not then go to cli"), and approved the explained design.

## Acceptance + steps

- [x] Challenge asks the working session before any local program runs → `tests/test_challenge_host.py::test_challenge_asks_the_working_session_before_any_local_program_runs`
- [x] The local programs run on request and outside an agent session → `tests/test_challenge_host.py::test_the_local_programs_run_on_request_and_outside_an_agent_session`
- [x] A host session takes the task and its answer is the record → `tests/test_challenge_host.py::test_a_host_session_takes_the_task_and_its_answer_is_the_record`
- [x] A clean host review counts for the push of a big change → `tests/test_challenge_host.py::test_a_clean_host_review_counts_for_the_push_of_a_big_change`
- [x] Asking again keeps the running review and says where it stands → `tests/test_challenge_host.py::test_asking_again_keeps_the_running_review_and_says_where_it_stands`
- [x] The reviewing session cannot ask and end its own task → `tests/test_challenge_host.py::test_the_reviewing_session_cannot_ask_and_end_its_own_task`
- [x] A finished review of the whole branch is shown and not asked for again → `tests/test_challenge_host.py::test_a_finished_review_of_the_whole_branch_is_shown_and_not_asked_for_again`
- [x] The reviewing session cannot drop its task for the local programs → `tests/test_challenge_host.py::test_the_reviewing_session_cannot_drop_its_task_for_the_local_programs`
- [x] Asking again with no base keeps a request that was made with a base → `tests/test_challenge_host.py::test_asking_again_with_no_base_keeps_a_request_that_was_made_with_a_base`
- [x] A base asks for a review also when one is finished → `tests/test_challenge_host.py::test_a_base_asks_for_a_review_also_when_one_is_finished`
- [x] An open request is reported and not an older review of the revision → `tests/test_challenge_host.py::test_an_open_request_is_reported_and_not_an_older_review_of_the_revision`
- [x] A refused review is reported and not an older review of the revision → `tests/test_challenge_host.py::test_a_refused_review_is_reported_and_not_an_older_review_of_the_revision`
- [x] An open request is reported where no branch point is found → `tests/test_challenge_host.py::test_an_open_request_is_reported_where_no_branch_point_is_found`
- [x] The session that asked, and one that cannot be told apart from it, get no task → `tests/test_challenge_host.py::test_the_session_that_asked_and_one_that_cannot_be_told_apart_get_no_task`
- [x] A session in another checkout is sent to the one that asked → `tests/test_challenge_host.py::test_a_session_in_another_checkout_is_sent_to_the_one_that_asked`
- [x] Only the session that took the task hands in → `tests/test_challenge_host.py::test_only_the_session_that_took_the_task_hands_in`
- [x] An answer is refused when the checkout changed during the review → `tests/test_challenge_host.py::test_an_answer_is_refused_when_the_checkout_changed_during_the_review`
- [x] Work of another session on another branch does not refuse the answer → `tests/test_challenge_host.py::test_work_of_another_session_on_another_branch_does_not_refuse_the_answer`
- [x] A session that cannot write the record is told so → `tests/test_challenge_host.py::test_a_session_that_cannot_write_the_record_is_told_so`
- [x] An answer without an exact verdict is handed in again → `tests/test_challenge_host.py::test_an_answer_without_an_exact_verdict_is_handed_in_again`
- [x] A request is answered once → `tests/test_challenge_host.py::test_a_request_is_answered_once`
- [x] A host session of the same agent is marked as a fresh session → `tests/test_challenge_host.py::test_a_host_session_of_the_same_agent_is_marked_as_a_fresh_session`
- [x] A checkout with changed or new files gets no request → `tests/test_challenge_host.py::test_a_checkout_with_changed_or_new_files_gets_no_request`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`20997b893`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session.

## Risks + recovery

- Plain `challenge` inside an agent session no longer starts the local programs; it asks. An agent or a script that ran it unattended now gets the question and exit code 1, and must use `--local`. The question says so.
- The reviewing session is not locked read-only. The check of the checkout stands in for the lock. It sees a changed, new or deleted file that Git does not ignore, a new commit and a switched branch. It does not see a change to an ignored file, a new branch elsewhere, a push, or anything outside the repository.
- The working session must leave its checkout alone while the host session reviews. A change of its own ends the review with no record. The question says so, and the next `challenge` prints why.
- Hard Eng cannot check which model or effort the harness gave the session. The question names the `reasoning` role of `.agents/models.json`. The record names the agent program, which Hard Eng knows from the session id.
- The record is a plain file, as on the local route. An agent that sets the session ids of another agent by hand can write a record. The same agent can already write the record file itself; this route adds no new way and removes none.
- A harness whose sessions get none of the three session ids cannot use this route. Its working session is taken for no agent session and gets the local programs at once.
- The reviewing session needs write access to the folder of the records inside `.git`, which for a linked checkout lies outside the checkout. The question names the folder, and a session without access gets a message that names it.
- A harness may start the new session in another folder. The line that the working session passes on names the checkout, and a session in another checkout of the repository is told which one asked.

Recovery: revert the commit on `develop`. Records of a host review stay valid records; the local route reads them as any other.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: The tests of the first form were written together with the code, not before it. On the old code the test file does not load: `challenge_host` does not exist (1 error at collection). The independent review, itself run on this route by a real host session, gave four findings in round 1, all taken, each with a test that failed first (5 of 5 failed on the code before, among them the older test of the hand-in form): an answer handed in from another checkout of the repository closed the request or passed the check of the wrong checkout; plain `challenge`, the command that the question names, ended a request that was made with `--base`; the reviewing session could run `--local` and delete its own request; and a completed review was shown also when a `--base` asked for a wider one. A later round, on the commit rebased onto `20997b893` and again run by a real host session, gave two findings, both taken, with three tests that failed first (3 of 3). Both are about one more review that is asked with `--base` on a commit that already has a review: plain `challenge`, the command that the question names, showed the older review with exit code 0 while the new request was open, running or refused, and in a repository with no branch point it answered "pass --base" for a request that was open. The request of the session for the commit now answers first, with the start that it was made with, and the reviewing session is refused before an older review is shown. On the final code the 34 test cases of the new file pass, and with the older tests of `challenge` 92 of 92.
E2E: N/A — no interactive journey; the tests call the three steps with the session ids of two sessions.
Real service: Passed — T3 Code as the harness, Claude Code as the working session, Antigravity (Gemini 4 Neon) as the new session. The working session ran `challenge` and got the question and one line. A session that T3 Code started on Antigravity got that line and nothing more. It ran `--task`, reviewed for 17 minutes, changed nothing in the checkout, and handed in with `--answer`. The record holds the reviewer `agy`, `via: host session`, the outcome `findings` and the whole review text, and the working session's next `challenge` printed it. Refusals, each caused once for real: the working session ran `--task` with its own token and got "this session cannot be told from the session that asked", and it ran `--answer` and got "only the session that took the task hands in its answer"; no record was written. An earlier try with a Codex session never took the task, because the Codex account was at its usage limit; the request stayed open, and the working session went on with another agent.
Retro: My first form kept the local programs first and offered the host route only after they failed, which is the fault that the issue describes; I had read "fall back" as the order of the code and not as the order of the question. The two readers that saw only the sources and the texts found it, and the review found the gaps between two checkouts. For a later command that an agent and a second session use together: write the walk of each party step by step before the code, and let a reader play each party before the first review.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, the independent review, PR to `develop`, CI, then a release to `main`.
