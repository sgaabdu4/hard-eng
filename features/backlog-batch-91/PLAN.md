# Backlog batch 91: a native unchanged pair and a Real service record from an MCP call (#1468 #1452)

Status: Ready

## Outcome + scope

A native project can prove an unchanged screen with two tracked pictures of equal bytes, and `real-service` can write a record from an MCP call that the session's log shows as returned without an error. The record refusal says that a line equal to the base needs no record. Non-goals: a change to the browser route of a web project, proof that a picture was rendered, proof of which target an MCP call reached, Codex session logs, subagent log files, Kotlin projects.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1468 (`1468.md`), read in full; issue #1452 (`1452.md`), read in full; the coordinator's builder brief (`builder-brief.md`), read in full; the coordinator's batch notes for batch 91, read in full.
Reviewer: N/A — the brief starts no second agent; the builder checked each row against the four sources.
Deliverables: None

- #1468, "Let the unchanged form accept a native or widget-test render pair with equal bytes": In scope — a native project proves an unchanged screen with two tracked pictures
- Batch note, "Find out how a picture could be stale (After never re-rendered) and close that hole or state it as a limit": In scope — a stale After picture is refused
- Batch note, "a web project's browser route must not get weaker": In scope — a project with web code keeps the browser route
- #1452, "When the line is unchanged from the base, say \"unchanged from base, no record needed\" in the refusal itself": In scope — the record refusal names the exit for a line equal to the base
- #1452, "Accept a Real service record written from an MCP call log": In scope — `real-service` writes a record from an MCP call of the session's log
- Batch note, "That record must hold which tool, when, and that the call returned without an error": In scope — `real-service` writes a record from an MCP call of the session's log
- Batch note, "an agent's own words or a failed call never count": In scope — words and failed calls give no record
- Batch note, "never store the call's data or secrets in the record": In scope — the record holds no data of the call

## Repository context

Owners: `.hooks/ui_unchanged.py` (`unchanged_problem`, the one reader of the `N/A — unchanged:` pair), `.hooks/capture_fresh.py` (`capture_current`, which files may change after a picture), `.hooks/native_ui.py` (`_origin_is_native`, a native-only repository), `.hooks/real_service.py` (`command`, `record_problem`), `.hooks/person_words.py` (`cited_log`, the session's log by its ID).
Same cause: #770 and #785 asked native projects for browser captures; `is_native` took web evidence off native changes, and the unchanged pair was not changed then. Searched `UNCHANGED_LINE` and `unchanged_problem`: the callers are `ship_problem` and `_unchanged_plans_problem`, and both pass the visible files. Searched `real-service.jsonl`: `_recorded` is the one reader and reads only the plan, the branch and the commit.
Single source: freshness of a tracked picture uses `capture_current`, the rule of browser captures. The rules text of the unchanged pair is in he-ship `references/checks.md`, with one pointer in code-review `references/review.md`; of the record, in he `references/requirements.md`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's builder brief for batch 91 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

Pair: the tracked route opens only when a link is outside `.hard-eng/browser` and the repository holds native code and no web code at the base and at the head. Before is read from the base commit, After from the head commit, and their Git blobs must be equal. A golden that nobody rendered again is equal at both commits, so After must also be written by a commit of this branch, and only screen-neutral files may change after that commit. Uncommitted screen edits refuse the pair. A hand copy of Before under a new name passes these rules; no check can see a render, so this is a stated limit.

MCP record: `real-service --plan <plan> --target <target> -- mcp__<server>__<tool>`, the one word after `--` in place of a command, so no new option. It reads the Claude Code log of this session by `CLAUDE_CODE_SESSION_ID`. The last returned call of that tool decides: it must have no error, and it must have started at or after the head commit, as a shell run starts after it. The record holds the tool name and the time of the call, and no input, result or digest.

## Acceptance + steps

- [ ] Regression: a native project proves an unchanged screen with two tracked pictures (#1468) → `tests/test_native_unchanged.py::test_a_native_pair_of_tracked_pictures_proves_an_unchanged_screen`; fix in `.hooks/ui_unchanged.py`
- [ ] Logic: a stale After picture is refused: one not written on the branch, one older than a screen change, an uncommitted screen edit; different bytes and an untracked picture are refused (batch note) → `tests/test_native_unchanged.py::test_a_stale_or_different_picture_is_refused`
- [ ] Logic: a project with web code keeps the browser route (batch note) → `tests/test_native_unchanged.py::test_a_project_with_web_code_keeps_the_browser_route`
- [ ] Regression: the record refusal names the exit for a line equal to the base (#1452, Suggestion) → `tests/test_real_service.py::test_the_refusal_says_that_a_line_equal_to_the_base_needs_no_record`; fix in `.hooks/real_service.py`
- [ ] Regression: `real-service` writes a record from an MCP call of the session's log (#1452, Reproduction) → `tests/test_real_service.py::test_a_returned_mcp_call_of_the_session_is_recorded`; fix in `.hooks/real_service.py`
- [ ] Logic: words and failed calls give no record: a failed, refused or unfinished call, a call before the head commit, a call named only in the agent's text, a shell tool, no session log → `tests/test_real_service.py::test_words_and_failed_calls_give_no_record`
- [ ] Logic: the record holds no data of the call → `tests/test_real_service.py::test_a_returned_mcp_call_of_the_session_is_recorded`
- [ ] Logic: the rule texts say what the two checks now accept → N/A — text for agents; `tests/test_skill_links.py` checks its links, and the coordinator runs the Reader and the judge case

## Baseline + execution

Result: Passed
Evidence: On the unchanged code of `39e9b3cc5`, `tests/test_real_service.py`, `tests/test_look_untouched.py`, `tests/test_one_refusal_families.py` and `tests/test_local_ui_proof.py` passed: 64 tests, exit code 0.
Execution: one builder. Commits: this plan; for each fault the failing test, then the fix; the rule texts. The coordinator runs the code-defect review through `challenge`.

## Risks + recovery

A wrong "native" accepts a tracked pair on a web screen. The route asks for the strict native test at both commits, so a web marker anywhere refuses it. Recovery: revert the fix commit.
An MCP record proves only that a tool call returned. It cannot prove that the call made the changed calls, reached the named target, or ran the code of the branch, as a shell record cannot. Any MCP tool of the session counts. The log and the record are local files that a process on this machine can write.
Stated limit: Codex session logs and Claude Code subagent log files are not read; such a call gives no record, and the owner's words stay the way out. No Claude Code log was on the build machine, so the row shape was not compared with a real log.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Pending
Evidence: Not run yet.
E2E: N/A — no user journey; the tests run the real `git` and the real command.
Real service: N/A — the changed code calls no outside service; it reads Git and a local session log.
AI calls: N/A — no model call in the changed code.
Retro: Not written yet.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
