# Stop rules and rule texts: skip marks, later checks, a yes in a plan, a test project, waiting work, sources for facts (#1472 #1392 #1728 #1798 #1394 #1518)

Status: Complete

## Outcome + scope

A plan line that only names a skip mark passes Stop, a last message that promises a later check with nothing registered is held once, a new `Proposal` row with a yes of the user quotes that yes so that Stop can compare it, and the texts tell an agent to use the project's own test project, to go on with free work and to give each fact a source. Non-goals: a proof of a yes through the host, a check on a request for access, a Stop rule for waiting or for facts, and a change of the CI form of a `Proposal` row.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads a refusal or a rule.

## Sources + coverage

Sources: issue #1472 with its comment and batch note, read in full; issue #1392 with its batch note, read in full; issue #1728 with its batch note, read in full; issue #1798 with its batch note, read in full; issue #1394 with its comment and batch note, read in full; issue #1518 with its comment and batch note, read in full; the coordinator's shared builder rules and task message of 24 Dec 2026, read in full; the Stop part of the hook pages of Claude Code, Codex and Antigravity, read in full
Reviewer: No reader read only the sources and this plan. A second agent, which did not build the branch, read the sources, this plan and the code on 24 Dec 2026, and ran the code against its own inputs. It found the faults in Verification, all repaired except the limits named there.
Deliverables: None

- #1472, "Remove code spans and quoted text from the line before the marker test": In scope — a plan line that holds the skip mark only in a code span or in quotes passes Stop
- #1472 comment, "plus one row per quote length 1, 2 and 3": In scope — quoted labels of 1, 2 and 3 characters pair with their own closing quote
- #1472 comment, "No new work on a Stop with no changed plan": In scope — a turn with no skip mark in a plan loads no new module
- Coordinator, "a real skipped step must still be found (attack this)": In scope — a real skip line is held in each form that the plan check reads
- #1472 comment, "The message-path fault of this issue is not covered by that fix": In scope — a message that names a mark in a code span or in quotes is not held
- #1392, "a last message that promises a later check (a fixed phrase list) needs a background task, wake-up or PR watch registered": In scope — a promise of a later check with nothing registered is held once
- Coordinator, "where a host does not show it, do not block there and say so": In scope — Codex and Antigravity are never held by the promise rule
- Coordinator, "A false stop is worse than a missed one: replay the rule on made-up near misses": In scope — a near miss of a promise is not held
- #1392, "`ship` and `update-pr` offer a blocking wait that ends with the CI result": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the task message names the Stop rule only
- #1728, idea 3, "Keep the present guard, and state the limit in the guidance so that a reviewer checks the quoted words": In scope — the review text tells the reviewer to check quoted words
- #1728, "A `Proposal` row quotes no words, so the guard has nothing to compare": In scope — a new `Proposal` row with a yes of the user is held when its quoted words are missing or were not given
- #1728, ideas 1 and 2, "a signed or hashed record" and "a yes through the host": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the task message keeps the proof through the host open
- #1798, "Change the two texts in gap 3": In scope — each text on the real run names the project's own test project before a request to the person
- Coordinator, "they must not let an agent approve a real test project itself": In scope — each text says that a name from the agent's own change is no approval
- #1798, "Name the way that works today": In scope — the rule names the way for a new optional field
- #1798, suggestions 1, 3, 4, 6 and 7 (parts (b) and (c) of the batch note): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); part (b) belongs to #1389
- #1394, "while one item is blocked, continue every item that does not depend on it": In scope — HE Build holds one direct line for a blocked item
- #1394, a Stop rule and a notice when a release closes the issue: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the task message says no Stop rule now
- #1518, "A rule: a statement of fact ... needs a source that the agent opened in this session", second-hand claims included: In scope — the shared rules hold one line on the source of a fact
- #1518, a sources list for a draft and the study of general words: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the task message says no Stop rule now

## Repository context

Owners: `.hooks/turn_rules.py` (`plan_problems`, `decision_problems`), `.hooks/turn_text.py` (`with_turn_problems`), new `.hooks/plan_marks.py` and `.hooks/turn_promises.py`, both loaded only for the case that needs them; `.hooks/plan_runs.py` (`SKIPS`, `REAL_HELP`); `AGENTS.md`, `.agents/skills/he/references/requirements.md`, `.agents/skills/he/references/real-service-run.md`, `.agents/skills/he-plan/templates/PLAN.md`, `.agents/skills/he-build/SKILL.md`, `.agents/skills/code-review/references/challenge.md`.
Same cause: #1472: `skip_problem` hides quoted text before its test and `plan_problems` did not; an earlier fix left its batch because its quote pattern needed three characters. No other reader of `user_skip`. #1728: Decision lines got the word check earlier and it helped there; `Proposal` rows were left out.
Single source: the comparison of quoted words stays in `turn_rules.given`; the row form stays in `plan_coverage`; the words that say which test project to use are one constant in `plan_runs` for both messages.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, as the coordinator's shared rules record. Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.

### #1472: a new plan line that holds a skip mark

| Line | Mark outside code spans and quotes | Mark only inside them |
| --- | --- | --- |
| starts with `Sources:`, `E2E:` or `Real service:` after list, tick and emphasis marks | words are checked | words are checked, because the plan check reads the mark there too |
| a checkbox row with no test, no requirement ID and no other `N/A — ` | words are checked | words are checked, because the plan check takes the mark as the proof |
| any other line | words are checked | passes |

A quote opens after a character that is no letter or digit and closes before one, so an inch mark opens no quote. Code spans and quotes are read from left to right.

### #1392: a last message that promises a later check

What each host gives the Stop hook: Claude Code 2.1.357 gives `background_tasks` and `session_crons` (measured with the real program: a background command, `CronCreate` and `ScheduleWakeup` each show). It shows no watch that an MCP tool registered; the session log shows that call. Codex documents neither field. Antigravity documents only `fullyIdle`, which shows no timer.

| Host input and message | Result |
| --- | --- |
| either field is missing (Codex, Antigravity, old Claude Code) | not held |
| a background task or a scheduled wake-up is listed | not held |
| the log cannot be read, or it holds a call of an MCP tool that watches, subscribes, schedules, triggers, wakes or reminds | not held |
| the message asks a question, or asks for a step (`please`, `tell me`, `you merge`, `waiting for you`, `I need the`) | not held |
| the message names a coordinator, or holds a draft for someone else | not held |
| the paragraph waits for the person, such as `when you open` or `if the owner`, or lists a plan or steps | not held |
| the sentence stands in quote marks of any kind, reports a text (`shows`, `prints`, `text`, `mail`, `note`, `said`) or a habit (`each`, `every`, `always`) | not held |
| a second Stop of the same turn | not held |
| a phrase of the closed list, and none of the rows above | held once |

The closed list: `I will` or `we will` (also `'ll` and `going to`) + a check word + `when`, `once`, `after` or `as soon as` a run, a job or CI ends, or `in N minutes`, or `again later` (check words include `ping you`, `post the result`, `take another look` and `circle back`); and `I am watching`, `monitoring` or `keeping an eye on` a run, a job, CI or a pull request.

### #1728: a new `Proposal` row with a yes, at Stop

| Row | Result |
| --- | --- |
| `yes — client, ...` | not judged; the reviewer reads it |
| `yes — user, ...` whose place, right after the comma, is `AGENTS.md`, `AGENTS.override.md` or `docs/adr/` | not judged; the words are in the repository for the reviewer |
| `yes — user, ...` with quoted words that the person gave in this session or in the cited one | passes |
| `yes — user, ...` with quoted words that the person did not give | held |
| `yes — user, ...` with no words in double quotes on the line; single, low or angle quote marks do not count | held |
| a shortened quote (`...`), or a dialog answer with no question after `asked` | held |
| a row that a plan of the base holds word for word, in any plan file | not judged |
| no session log | not judged, as before |

The CI form of a row does not change: existing tests and installed plans hold rows with no quote. The three messages of `plan_coverage` that give the form of a yes name the quoted words, so that an agent writes them at once.

## Acceptance + steps

- [x] Regression: a plan line that only names a skip mark was held (#1472) → `tests/test_plan_skip_marks.py::test_a_line_that_only_names_the_mark_passes`; fixes `.hooks/plan_marks.py`
- [x] Regression: a promise of a later check with nothing registered passed (#1392) → `tests/test_turn_promises.py::test_a_promise_with_nothing_registered_is_held`; fixes `.hooks/turn_promises.py`
- [x] Regression: a new `Proposal` row with a yes that nobody gave passed (#1728) → `tests/test_proposal_owner_words.py::test_a_new_yes_of_the_user_is_compared`; fixes `.hooks/decision_lines.py` and `.hooks/plan_coverage.py`
- [x] Regression: two messages sent the agent to the person first (#1798) → `tests/test_own_test_project.py::test_the_messages_ask_the_person_only_when_no_project_is_named`; fixes `.hooks/plan_runs.py`
- [x] #1472: a plan line that holds the skip mark only in a code span or in quotes passes Stop; quoted labels of 1, 2 and 3 characters pair with their own closing quote → `tests/test_plan_skip_marks.py::test_a_line_that_only_names_the_mark_passes`
- [x] #1472: a real skip line is held in each form that the plan check reads → `tests/test_plan_skip_marks.py::test_a_real_skip_is_still_held`
- [x] #1472: a turn with no skip mark in a plan loads no new module → `tests/test_plan_skip_marks.py::test_the_readers_load_only_for_their_case`
- [x] #1472: a message that names a mark in a code span or in quotes is not held → `tests/test_plan_skip_marks.py::test_a_message_that_only_names_the_mark_passes`
- [x] #1392: a promise of a later check with nothing registered is held once → `tests/test_turn_promises.py::test_a_promise_with_nothing_registered_is_held`
- [x] #1392: Codex and Antigravity are never held by the promise rule, and a registered task, wake-up or watch passes → `tests/test_turn_promises.py::test_what_the_host_shows_decides`
- [x] #1392: a near miss of a promise is not held → `tests/test_turn_promises.py::test_a_near_miss_is_not_held`
- [x] #1728: a new `Proposal` row with a yes of the user is held when its quoted words are missing or were not given → `tests/test_proposal_owner_words.py::test_a_new_yes_of_the_user_is_compared`
- [x] #1728: a row that only moves to another plan is not judged → `tests/test_proposal_owner_words.py::test_a_row_that_only_moves_is_not_judged`
- [x] #1472: a long line with many open quotes is read in linear time → `tests/test_plan_skip_marks.py::test_a_line_with_many_open_quotes_is_read_in_linear_time`
- [x] #1798: each text on the real run names the project's own test project before a request to the person; each text says that a name from the agent's own change is no approval → `tests/test_own_test_project.py::test_each_text_names_the_projects_own_test_project_first`
- [x] #1798: the rule names the way for a new optional field → `tests/test_own_test_project.py::test_the_rule_names_the_way_for_a_new_field`
- [x] #1394: HE Build holds one direct line for a blocked item → N/A — rule text, read in the file; the judged Claude case passed
- [x] #1518: the shared rules hold one line on the source of a fact, within the byte limit → `tests/test_agent_hooks.py::test_shared_agent_rules_stay_within_the_released_size`
- [x] #1728: the review text tells the reviewer to check quoted words → N/A — rule text, read in the file; the judged Claude case passed

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --static --plan-stage Ready` on the base with this plan only: exit 0. The CI result of the base commit `e983fbaba` was not opened here; the coordinator names it as the base.
Execution: one builder; order: #1472, #1392, #1728, #1798, then the rule texts. Each fault has a red test commit, then its fix.

## Risks + recovery

A false stop costs one extra turn, never two in a row, because a second Stop of the turn is not judged. Recovery: revert the commits of one issue; each issue has its own.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: 14 of the 19 test files that name a changed module ran on 24 Dec 2026 and passed; `test_look_branch_reads`, `test_look_ends`, `test_shard_join_rules`, `test_pr_text_local` and `test_challenge_host` did not run after the review. `check --static` and `check --quick` with `--plan-stage Complete` gave exit 0. Each `Regression:` test fails on the commit before its fix, and the tests of the review fail on the code before the review. The rest shard ran before the review: only `source-freshness` failed, because the host refused its requests.
The promise rule read each paragraph of the Markdown files of this repository and its two skill submodules as a last message: 39,207 paragraphs, none held. Claude Code 2.1.357 ran on this machine against a local stand-in for the model and gave 5 Stop inputs; the rule held the 2 with both lists empty and passed the one with a background command and the 2 with a wake-up. A count on installed private projects is owed.
Attack on #1472: 20 made-up plan lines ran through the reader. One real skip passed: a checkbox row whose only proof was a quoted mark. It is held now. A mark in a code span inside a table row still passes, because the plan check reads no table row.
Attack on #1392: 58 made-up last messages ran through the rule. Four near misses, a habit and a reported text, were held; they pass now.
Attack on #1728: a row that only mentioned `AGENTS.md` after another place passed. It is compared now. On this repository the reader compares 8 rows in 68 plans, and each holds quoted words. A count on installed private projects is owed.
Review of 24 Dec 2026, by an agent that did not build the branch. It ran 96 more honest last messages and 32 promises. 35 of the first 79 honest messages were held: hand-offs in an earlier sentence or paragraph, drafts, quotes in single, low and angle marks, reported texts, headings such as `Monitoring jobs`, and `an hour-long`. 8 of the 96 are still held: 6 promise a later check with nothing listed, one gives a step of a runbook, and one says `in one hour blocks`. Of the 32 promises 25 passed before and 14 pass now, because the list is closed: `I'll merge once CI is green`, `I'm waiting for CI to finish`, `I'll check on it shortly` and `I'll keep you posted` are the main ones.
Review of #1728: an old row was held when the branch only renamed its plan. It is not judged now. Both fault texts said that no words of the person were quoted, or that the person did not give them, also for single quote marks, a shortened quote and a dialog answer with no question. The texts now say what is compared.
Review of #1472: a line of 100,000 open curly quotes took 42 seconds. It takes 0.02 seconds now. That is the new reader of marks. The older search for the person's words in a line that is held still slows down on such a line (3 seconds for 20,000 quotes); the base commit has that too, so it stays open. A mark in single quotes is still held, because an apostrophe can look like one; the refusal shows the line.
Work on a turn with nothing to judge, counted against the base: with no plan and with a changed plan the pattern compiles (10 and 83), the loaded modules (86 and 91) and the started processes (0) are the same. Messages of 100,000 to 520,000 characters took at most 0.2 seconds.
HE-REAL-SERVICE-RUN has a file of its own on the develop of 24 Dec 2026, so its new words stand in `real-service-run.md`, and no text had to move for size.
Rule text removed from `AGENTS.md`: `Explain additions in updates` (the line "Before done" asks to report expansion) and `apply publication privacy` in the issue line (the privacy line covers each publication). HE Build lost `continue independent authorized work`, which its new line says directly.
Two tests of `tests/test_push_text_checks.py` and one smudge test of `tests/test_pr_text_local.py` fail on this machine, on the base commit too.
The Writing Great Skills Reader did not read the changed texts: the builder may start no agent. That read is owed.
Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only".
Judged Claude case, 24 Dec 2026, one run each: a new agent answered from the new text, another from the old text, and a third graded both without knowing which was which: 15 of 15 points with the new texts, 10 of 15 with the old. The tasks were answered on paper, not in a project, and this is not the run of `tests/agent_checks.py --judge`.
E2E: N/A — no user journey; the tests run the real Stop entry on a real Git repository.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: Finding: the first attack list of the builder held few hand-offs, drafts and other quote marks, so the rule stopped honest messages; prevention: those messages are rows of `tests/test_turn_promises.py::test_a_near_miss_is_not_held`. No other repeated failure.

Delivery target: Merge
Delivery: Pending — required remote proof.
