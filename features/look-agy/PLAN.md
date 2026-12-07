# Let Antigravity review a design, with proof that it opened each image

Status: Complete

## Outcome + scope

`look`, its critique and its dispute can now run their reviewer on Antigravity (`agy`), as `challenge` already can. Antigravity is tried in the order that `challenge_order` gives, and a session that runs on Antigravity can fall back to a fresh Antigravity session. The reviewer runs read-only, gets its prompt on stdin, and must be seen to open every image, as the two other reviewers must. Non-goals: a review that the host harness runs (the first part of the issue, planned as a change of its own), the order of the reviewers, the prompt, and the models.

## Sources + coverage

Sources: GitHub issue 822 of this repository, read in full; this plan covers its second part. `look` knew two reviewers, Claude and Codex. In a session on Antigravity with no working Claude and Codex login, `look` ended with `no reviewer completed` although Antigravity itself could review. The output of `agy --help` (version 1.5.21), read in full, and 15 real runs of `agy`, whose output streams were read in full.
Reviewer: a subagent that saw only the issue, the help text, the saved streams and this plan compared them. It confirmed each stated fact of the stream format against the streams. It found one need with no test, a reviewer that is installed and fails, which is the case the issue reports; that row and its test are added. It asked for four facts to be stated, and they are below: an empty answer after a denied read, the resolved paths, the two accepted message shapes, and the name of the read tool.
Deliverables: None

- A session on Antigravity can get its design reviewed: In scope — A fresh Antigravity session reviews read-only when no other agent is installed
- Installed agents that fail are skipped, as in the issue: In scope — A session on Antigravity reviews itself when Claude and Codex cannot run
- Antigravity is the other agent of a session without Codex: In scope — Antigravity reviews for a Claude session that has no Codex
- The proof is as strict as for the others: In scope — An Antigravity read counts only when it finished on the image itself
- A long prompt arrives whole: In scope — A prompt over the argument limit reaches Antigravity whole
- A dispute can use it too: In scope — Antigravity decides a dispute when it is the one reviewer left
- A dispute keeps the proof: In scope — A dispute refuses an Antigravity answer that opened no image

## Repository context

Owners:
- `.hooks/look_reviewer.py` owns the reviewer of `look`: the command of each agent, the order of the attempts, and the proof that an agent opened its images. `look.py`, `look_critique.py` and `look_dispute.py` call it.
- `.hooks/challenge.py` owns the read-only settings of an Antigravity session (`agy_read_only_settings`).
- `.agents/models.json` owns the order of the reviewers (`challenge_order`) and the model flags.

Same cause: `LOOK_REVIEWERS` named two agents, and `command` and the proof had two branches. `challenge.py` gained Antigravity earlier; `look` did not, because it needs a proof of each opened image and nobody had read how Antigravity reports a file read. Searched the callers for other places with two branches: `look_dispute.py` chose the proof with its own `claude or codex` line and filtered the paths itself. It now calls `folder_proof`, the one owner.
Single source: `PROOFS` in `look_reviewer.py` maps each reviewer to its proof. `agy_settings` in `challenge.py` builds the read-only settings for a list of readable folders; `agy_read_only_settings` calls it for a repository, `look` for its image folder.

How Antigravity is run and proved, from the real runs:
- The command is `agy` with the model flags, `--sandbox`, `--disable-slash-commands`, session settings that allow `read_file` in the image folder only and deny writes, MCP and URL tools, and `--input-format stream-json --output-format stream-json`. There is no `--print`: plain stdin is not read in print mode, and a prompt as an argument is cut at 131,072 bytes on Linux. The prompt goes in as one JSON line, `{"event":"user","message":{"content":…}}`. The real runs accepted the content as plain text and as a list of text blocks; four other shapes were refused or ignored, and an ignored message gives a stream with no result, which is no answer.
- Each tool call gives `step_update` events. A read that finished has `state: DONE` and `tool_name: read_file`, with the path in `tool_info.parameters.Path`. A read that failed has `state: ERROR` and `tool_info.error`. A file that was read as text has `tool_info.output` with its line count; an image has none.
- An image counts as opened when a `read_file` step is `DONE`, has no `error` and no `output`, and its path is a file of the image folder. The stream gives resolved paths, and the image folder is resolved before the two are compared. The answer is `result.response` of the last event with `status: SUCCESS`, and the session is its `conversation_id`. A session whose read was denied can still end with `SUCCESS` and an empty answer; the answer check of `look` refuses an answer that lacks its lines, as for the other reviewers. The session lists its read tool as `view_file` and reports each read as a `read_file` step; a read that a later version reports under another name does not count.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the open issue of this repository to be fixed.

## Acceptance + steps

- [x] A fresh Antigravity session reviews read-only when no other agent is installed → `tests/test_look_agy.py::test_a_fresh_antigravity_session_reviews_read_only_when_no_other_agent_is_installed`
- [x] A session on Antigravity reviews itself when Claude and Codex cannot run → `tests/test_look_agy.py::test_a_session_on_antigravity_reviews_itself_when_claude_and_codex_cannot_run`
- [x] Antigravity reviews for a Claude session that has no Codex → `tests/test_look_agy.py::test_antigravity_is_the_other_agent_of_a_claude_session_that_has_no_codex`
- [x] An Antigravity read counts only when it finished on the image itself → `tests/test_look_agy.py::test_an_antigravity_read_counts_only_when_it_finished_on_the_image_itself`
- [x] A prompt over the argument limit reaches Antigravity whole → `tests/test_look_agy.py::test_antigravity_gets_a_prompt_over_the_argument_limit_whole_and_never_one_it_would_cut` (since `features/look-prompt-limit/PLAN.md`, a prompt that agy would cut is not sent)
- [x] Antigravity decides a dispute when it is the one reviewer left → `tests/test_look_agy.py::test_antigravity_decides_a_dispute_when_it_is_the_one_reviewer_left`
- [x] A dispute refuses an Antigravity answer that opened no image → `tests/test_look_agy.py::test_a_dispute_refuses_an_antigravity_answer_that_opened_no_image`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`6ef14c31c`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- The proof reads the stream format of one Antigravity version. If a later version reports a read in another way, no image counts as opened, and the review ends `not done`. That is the safe side: a review is never accepted on a format the proof does not know.
- "No `output` field" is how an image read differs from a text read today. If a later version adds such a field to image reads, the result is the same `not done`.
- A session on Antigravity may now be reviewed by a fresh session of the same agent, when Claude and Codex are not installed or fail. Claude and Codex sessions already have this fallback, and the record marks it as `fresh_same_agent`.
- Antigravity gets no timestamp for a read, so the record holds the time at which the stream was read, as it does for Claude.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the first seven test cases failed before the change, six with `not done: codex is not installed` or `claude is not installed`. After the change they pass, and so does the case of the issue, added after the second reader: Claude and Codex are installed and fail, and a fresh Antigravity session reviews. The six test files of `look`, its dispute, its critique, the prompt on stdin and `challenge` pass, 147 of 147.
E2E: N/A — no interactive journey; the tests run the real `look` command on a real Git repository with a scripted reviewer.
Real service: Passed — Antigravity CLI 1.5.21: the changed code (`run_reviewer` and `folder_proof`) ran one real review on a folder with two real PNG files and one text file named `.png`. The session exited 0, answered with the colour of each picture, and the proof counted the two pictures and not the text file. The reply matched the scripted reviewer in every field the proof reads: `state`, `tool_name`, `tool_info.parameters.Path`, `tool_info.output`, `result.status`, `result.response` and `result.conversation_id`. Two refusals were caused in a second real session with the same settings and its stream was read by the changed proof: a read of a missing file (`ERROR`, `file does not exist`) and a read outside the allowed folder (`ERROR`, permission denied); neither counted as opened. The stdin form was found by real runs too: four message shapes were refused with their error text before `{"event":"user","message":{"content":…}}` was accepted.
Retro: `challenge` and `look` each kept their own list of reviewers, so a new agent reached one and not the other. A reviewer list that two commands share should have one owner; that is left for the change that lets a host harness run the review.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
