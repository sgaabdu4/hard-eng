# MCP record and native pair, the parts that batch 91 left open (#1468 #1452)

Status: Complete

## Outcome + scope

`real-service` counts an MCP call that a subagent of the session made, and a call in the Codex log of the session. It no longer records a call that Claude Code moved to the background. A native Android project can prove an unchanged screen with two tracked pictures. Non-goals: a change to the browser route of a web project, proof of which target a call reached, Codex child threads, the judgement of which Kotlin files are screens.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1468, read in full; issue #1452, read in full; the coordinator's builder brief, read in full; the coordinator's start message for this work, read in full.
Reviewer: a second reader read the sources and this plan, and attacked the code by running it. It found that the real log form could be compared after all, that three limits of the start message and the Flutter half of #1468 had no row, that the web limit was too broad, and four code points: a browser source set, an Android library with no manifest, a moved config folder, and odd log rows. Repaired: each is a row, a limit or a test here.
Deliverables: None

- #1468, "Let the unchanged form accept a native or widget-test render pair with equal bytes", for a Kotlin or Java Android project: In scope — a native Android project proves an unchanged screen with two tracked pictures
- #1468, the same words, for a Flutter app and a widget-test picture: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); batch 91 built it, see `features/backlog-batch-91/PLAN.md`
- Start message, the tracked pair opens for Android only where Hard Eng judges such files: In scope — other Kotlin and Java projects keep the browser route
- Start message, "A Flutter app that also holds a `web/` folder keeps the browser route", because a browser capture of such an app is possible and the route of a web project must not get weaker: In scope — a project with web code keeps the browser route
- #1452, "Accept a Real service record written from an MCP call log", for a call of a subagent: In scope — a call of a subagent of the session is recorded
- #1452, the same words, for a Codex session: In scope — a call in the Codex log of the session is recorded
- Start message, "the last call over all of them decides, by time, and a failed later one still refuses": In scope — the call that returned last over the session log and the subagent logs decides
- Start message, "a call that was moved to the background": In scope — a call that moved to the background gives no record
- Start message, "Compare the shape of real `mcp__…` tool_use and tool_result rows" with what is read: In scope — the rows that the installed Claude Code writes are read as this change expects
- Start message, never a log of another session: In scope — a log of another session is not read
- Start message, Codex logs only if their form is certain: In scope — a call in the Codex log of the session is recorded
- #1452, "When the line is unchanged from the base, say \"unchanged from base, no record needed\" in the refusal itself": In scope — the record refusal still names the exit for a line equal to the base

## Repository context

Owners: `.hooks/person_words.py` (`cited_log`, `last_call`, the readers of the session logs), `.hooks/real_service.py` (`_session_call`), `.hooks/native_ui.py` (`_repo_is_native_only`, whether a commit holds web code), `.hooks/ui_unchanged.py` (`_native_project`).
Same cause: the MCP record of batch 91 read one Claude Code log file, and its native route knew only Dart and Swift. Searched `last_call`, `tool_blocks` and `cited_log`: `_session_call` is the one reader of `last_call`; `question_answers` uses `tool_blocks`, which does not change; `turn_text` uses `cited_log`, which keeps its result. Searched `_repo_is_native_only`: `_commit_is_native` and `_origin_is_native` keep their verdicts, because only the new Android reader passes `native`.
Single source: web code is judged by `_repo_is_native_only`, the rule of the Dart and Swift route. The rule text of both routes is a change of its own.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's builder brief authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

Evidence sources: the Claude Code documentation pages on hooks, subagents and MCP, searched for these points; the strings of the installed Claude Code 2.1.357; and the Codex source of `openai/codex` at commit `cc8ab2ea5654c15673ca3095fee461c88429a0c3` (tag `rust-v0.180.0`), read at the files named below.
Background call: Claude Code gives a call that it moved to the background a result with no error mark. The first line of that result starts with `MCP tool "` and holds `the background as task` or `started server-side task`. The words come from the installed Claude Code 2.1.357, which finds such a result by the same start; its documentation says that a main session call moves after two minutes and that a subagent's call does not. Such a call is the last call and it gives no record. It is not passed over for an older call, since it can still fail.
Subagents: the documentation gives `<session>/subagents/agent-<id>.jsonl` beside `<session>.jsonl`. Each `agent-*.jsonl` file below the `subagents` folder of this session is read, and no other file. Over all these files, the call whose result was written last decides; at an equal time, a failed one. A file of this session that cannot be read stops the record.
Codex: the form is certain from the source. A rollout row of type `event_msg` holds `mcp_tool_call_end` with `invocation.server`, `invocation.tool`, `duration` and `result` (`Ok` with `isError`, or `Err`) in the `legacy` history mode, and `item_completed` with an `McpToolCall` item (`server`, `tool`, `status`) and `started_at_ms` in the `paginated` mode (`rollout/src/policy.rs`, `protocol/src/items.rs`, `protocol/src/protocol.rs`, `core/src/mcp_tool_call.rs`). The session is `CODEX_THREAD_ID`. Codex replaces each character outside letters, digits and `_` in the names that the model sees (`codex-mcp/src/mcp/mod.rs`), so both names are compared in that form. A Claude Code session ID, as before, wins over a Codex one.
Android: the builder's choice. `is_visible` judges a Kotlin or Java file as a screen change only when its path names a theme, or when Git has no text patch for it; an image counts too. For such a change the tracked pair opens when each changed screen file is a Kotlin, Java, XML or image file under `src/` of an Android module, and neither commit holds web code, read with each HTML file and each `jsMain`, `wasmJsMain` or `webMain` source set as web. An Android module holds `src/<set>/AndroidManifest.xml`, or its own Gradle file has an `android {` or `androidLibrary {` block while the commit holds a manifest somewhere: a library needs no manifest of its own. A JVM project with no Android manifest keeps the browser route, since its templates can be a web page that no suffix shows.

## Acceptance + steps

- [x] Regression: a call that moved to the background gives no record (#1452) → `tests/test_real_service.py::test_a_call_that_moved_to_the_background_gives_no_record`; fix in `.hooks/person_words.py`
- [x] Regression: a call of a subagent of the session is recorded (#1452) → `tests/test_real_service.py::test_a_call_of_a_subagent_of_the_session_is_recorded`; fix in `.hooks/person_words.py`
- [x] Logic: the call that returned last over the session log and the subagent logs decides, and a failed later one refuses → `tests/test_real_service.py::test_the_last_returned_call_of_the_session_decides`
- [x] Logic: a log of another session is not read → `tests/test_real_service.py::test_a_log_of_another_session_is_not_read`
- [x] Regression: a call in the Codex log of the session is recorded, in both history modes (#1452) → `tests/test_real_service.py::test_a_call_in_the_codex_log_of_the_session_is_recorded`; fix in `.hooks/person_words.py`
- [x] Logic: a failed Codex call, a call of another tool and a call before the head commit give no record → `tests/test_real_service.py::test_a_codex_call_that_does_not_count_gives_no_record`
- [x] Logic: the record refusal still names the exit for a line equal to the base → `tests/test_real_service.py::test_the_refusal_says_that_a_line_equal_to_the_base_needs_no_record`
- [x] Regression: a native Android project proves an unchanged screen with two tracked pictures (#1468) → `tests/test_native_unchanged.py::test_a_native_android_project_uses_the_tracked_pair`; fix in `.hooks/ui_unchanged.py`
- [x] Logic: a JVM project with no Android module, a changed file outside a module and an Android project with web code keep the browser route → `tests/test_native_unchanged.py::test_other_kotlin_and_java_projects_keep_the_browser_route`
- [x] Logic: other Kotlin and Java projects keep the browser route: a browser source set, also in another module, and a server module beside the app → `tests/test_native_unchanged.py::test_other_kotlin_and_java_projects_keep_the_browser_route`
- [x] Logic: a call in a Claude Code config folder that `CLAUDE_CONFIG_DIR` moved is recorded → `tests/test_real_service.py::test_a_call_in_a_moved_claude_config_folder_is_recorded`
- [x] Logic: an odd row, one nested too deep and a Codex row with an impossible time hide no good call → `tests/test_real_service.py::test_an_odd_row_does_not_hide_a_good_call`, `tests/test_real_service.py::test_a_codex_row_with_an_impossible_time_does_not_hide_a_good_call`
- [x] Logic: the rows that the installed Claude Code writes are read as this change expects → N/A — a comparison with the installed program, recorded in Verification
- [x] Logic: a project with web code keeps the browser route → `tests/test_native_unchanged.py::test_a_project_with_web_code_keeps_the_browser_route`

## Baseline + execution

Result: Passed
Evidence: On the unchanged code of `a3ee395e0`, `tests/test_real_service.py` and `tests/test_native_unchanged.py` passed: 50 tests, exit code 0.
Execution: one builder. Commits: this plan; for each fault the failing test, then the fix. The rule texts land as a change of their own. The coordinator runs the code-defect review.

## Risks + recovery

A wrong "Android" accepts a tracked pair on a web screen. A web marker at either commit refuses it. These are no web marker: templates such as `.jsp`, `.ftl` and `.php`, HTML written in Kotlin, script files outside `ui_paths`, and a browser source set with a name of its own. So each changed screen file must be in an Android module. Recovery: revert the fix commit.
Newly refused: a last call that moved to the background; a last returned call that failed in a subagent log, where an older call of the main log was recorded before. Newly accepted: a call of a subagent, a Codex call, the tracked pair of an Android project. The plan check does not change.
Stated limit: no real Codex log was read; its row forms come from the Codex source alone. A Claude Code version that words a moved call in another way is recorded as before.
Stated limit: Codex child threads are not read, and a call of a Codex connector whose model name is not the server and tool name gives no record. Two Codex servers whose names differ only in replaced characters are not told apart. A Codex session that was started from a Claude Code shell reads the Claude Code log.
Stated limit: an older Claude Code that wrote subagent logs outside the session folder is not read.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Passed
Evidence: The installed Claude Code 2.1.357 ran in throwaway homes against a local stand-in for the model and a small MCP server, with no paid call. `session_logs` and `newest_call` read the logs that it wrote: a good call and a failed call, a call of a subagent, a later subagent call that passes or fails, a call that moved to the background, two parallel calls, a resumed session and a session in another worktree gave the expected result, 11 of 11 cases.
On 24 Dec 2026, with `a3ee395e0` as the base: the 24 test files and test that reach the changed code passed, 1,083 tests. The quick check passed every gate and named one plan fault, the second reader. The rest shard failed `source-freshness` (HTTP 403 on this machine) and named that fault and four `regression first` lines: the earlier commits of batch 91 on this branch change the same files, so each row of this plan is judged against them. With the head before this plan as the base (`0d89a05a4`), the commit order check printed `None` and the red proof gave `bad: 0` for the four rows. `hook_work.py` gave counts at or under the base and CPU inside the band for stop, pre-push, session and guard. The plan check does not change, and no plan in `features/` holds an `N/A — unchanged:` pair, so no plan is newly refused.
E2E: N/A — no user journey; the tests run the real `git` and the real command.
Real service: N/A — the changed code calls no outside service; it reads Git and local session logs.
AI calls: N/A — no model call in the changed code.
Retro: batch 91 stated as a limit that a call moved to the background was not told apart, so a call with no reply was recorded → `tests/test_real_service.py::test_a_call_that_moved_to_the_background_gives_no_record`. No new rule or check is needed.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
