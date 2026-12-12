# A skip line may cite the session where the person decided

Status: Complete
Hotfix: "New hotfix, same flow: #1238. A client coordinator is blocked on it now." — the coordinator's brief for #1238, 12 Dec
Follow-up: None — the same-cause search found no other place; see `Same cause:`

## Outcome + scope

A plan skip line (`N/A — user` or `excluded by the user`) that a session adds may cite the session where the person decided, as `(session <id>)`; the Stop check then also reads the person's typed words from that session's local transcript, with the filters it uses today, and a cited session with no transcript on this machine fails with a message that says so. Non-goals: local paths in plan lines, a transcript on another machine, and any change for a line with no citation.
Journeys: N/A — Hard Eng has no app screens; the change is in the Stop check and its guidance text.

## Sources + coverage

Sources: issue #1238, read in full; the coordinator's brief for #1238 of 12 Dec, read in full
Reviewer: second reader (Claude), 12 Dec — 5 points; fixed: the size limit is a decision, the search row names every project folder of the hook's own config folder, an ID that is not well formed fails with the not-found message, the filter row covers a cited Codex rollout; `excluded by the user` goes through the same check today, so it stays
Deliverables: None

- Issue #1238 problem, a worker cannot record a skip that the person approved in the coordinator's session: In scope — Regression: a skip line that cites the coordinator's session passes the Stop check when the person typed the quoted words there, and fails when the person did not
- Issue #1238 suggestion and coordinator's brief, the same filters as today: In scope — A cited session's tool results, hook text, meta, summaries, relayed messages and Codex agent messages are not the person's words
- Coordinator's brief, Claude Code transcripts under any `~/.claude*/projects/*/<id>.jsonl`, Codex rollouts under the Codex sessions folder ending with the id, the hook's own transcript folder first: In scope — The cited transcript is found in any project folder of the hook's own config folder, searched first, in another Claude Code config folder, or in the Codex sessions folder
- Issue #1238 suggestion, a cited session that cannot be found fails with a message that says so: In scope — A cited session with no transcript on this machine fails with a message that names the session and says that no transcript was found
- Issue #1238 suggestion, `skip_cases` names the new form: In scope — The held line's guidance names the `(session <id>)` form
- Coordinator's brief, one line in the trello-coordinator skill: In scope — Rule text: the coordinator's worker brief gives the worker the coordinator's session ID and the person's exact words
- Coordinator's brief, no local paths in plan lines: In scope — A plan line cites a session by its ID only; an ID with any character other than letters, digits and hyphens is not looked up and fails with the not-found message
- Coordinator's brief and issue, a line with no citation costs nothing new: In scope — Logic: Stop hook work reads "counts head <= base: yes"

## Repository context

Owners: `.hooks/person_words.py` (`person_words`, the one reader of the person's typed words; the new `cited_words`, which finds a cited session's transcript); `.hooks/turn_rules.py` (`plan_problems`, the Stop check of skip lines); `.hooks/turn_text.py` (`with_turn_problems`, which hands the readers to the check); `.hooks/plan_runs.py` (`skip_cases`, the guidance text); `.agents/skills/trello-coordinator/references/run.md` (Workers).
Same cause: the check reads only the session that writes the line; searched `.hooks` for `person_in`, `person_words` and `plan_problems`; `turn_problems` also reads the person's words, but it judges the session's own last message, where only that session's person counts, so it stays as it is. No earlier fix of this cause.
Single source: the person's words → `person_words.person_words`, reused for the cited transcript; the quote form → `plan_runs.PERSON_QUOTE`; the guidance → `plan_runs.skip_cases`.

## Decisions + authorization

Blockers: None
Decision: the citation is read only for a line whose quotes this session's words do not hold, so a line with no citation, or one that this session already proves, does no new work.
Decision: the hotfix stays within 6 changed files and 200 changed lines; plan files do not count.
Decision: the line in the coordinator skill goes in `references/run.md` under Workers, where briefs are written; `SKILL.md` has a size limit that the always-loaded text test holds.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the Stop check runs in Claude Code and Codex; both transcript forms are read.

## Acceptance + steps

- [x] Regression: a skip line that cites the coordinator's session passes the Stop check when the person typed the quoted words there, and fails when the person did not → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided`, fixed in `.hooks/turn_rules.py`, `.hooks/turn_text.py` and `.hooks/person_words.py`
- [x] A cited session's tool results, hook text, meta, summaries, relayed messages and Codex agent messages are not the person's words → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided`
- [x] The cited transcript is found in any project folder of the hook's own config folder, searched first, in another Claude Code config folder, or in the Codex sessions folder → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided`
- [x] A cited session with no transcript on this machine fails with a message that names the session and says that no transcript was found → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided`
- [x] The held line's guidance names the `(session <id>)` form → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided`, in `.hooks/plan_runs.py`
- [x] A plan line cites a session by its ID only; an ID with any character other than letters, digits and hyphens is not looked up and fails with the not-found message → `tests/test_cited_session_words.py::test_a_skip_line_may_cite_the_session_where_the_person_decided`
- [x] Rule text: the coordinator's worker brief gives the worker the coordinator's session ID and the person's exact words → N/A — rule text in `.agents/skills/trello-coordinator/references/run.md`; Writing Great Skills Reader pass on it and on the `skip_cases` text, 3 points fixed; `tests/test_skill_links.py`, `tests/test_trello_coordinator.py` and `biome ci` check it
- [x] Logic: Stop hook work reads "counts head <= base: yes" → N/A — measured with `hook_work.py --base origin/main --entry stop`, recorded in Verification

## Baseline + execution

Result: Passed
Evidence: main 5623dc751 passed CI (Hard Eng run 49025199461, Canary run 49025199547)
Execution: one builder in this worktree, branch `hotfix/cited-session-words` from `origin/main`; plan rows, then the failing test, then the fix; review through `challenge`; Complete with `--base origin/main`; a trial merge into develop names any port the join needs. Escaped bug: no gate could catch it, as each part worked alone; the coordinator flow and the Stop check met only in real use. The new case fails on main before the fix.

## Risks + recovery

- A transcript that another person's session left on a shared machine could be cited; the check reads only local files of this user, and the line still needs the person's exact words. Recovery: revert the hotfix.

Review declined: .hooks/turn_rules.py:425 a line whose quotes this session's words already hold passes although its citation is stale :: the person's words in this session are the first proof, and a stale citation adds nothing that the check relies on.
Review declined: .hooks/turn_rules.py:429 a short quote such as "yes" matches inside a longer word of the cited session :: the cited words use the same match as this session's words on main; a stricter match is a change to the shared check, not to the citation.
Review declined: .hooks/turn_rules.py:427 a citation with no closing parenthesis, or `(session expired)` inside a quote, is read as a citation :: such a line fails with the not-found message, which names the text it read; the line then gets a real ID or loses the citation.
Review declined: .agents/skills/he/references/requirements.md:142 .agents/skills/he/references/requirements.md:174 .agents/skills/he-plan/templates/PLAN.md:64 the rule texts still say the person's sentence comes from this session :: that form still passes; the held-line guidance, the Real-service help text and the coordinator brief name the cited form, and editing these two files would pass the hotfix limit of 6 files.
Review declined: .hooks/plan_order.py:288 mock-first reads a Swift file's head text, not the text at each commit :: this branch does not change `plan_order.py`; the head-text read came with #1236 and is already declined in features/flutter-screen-files/PLAN.md.
Review declined: .agents/skills/trello-coordinator/references/run.md:51 .hooks/plan_runs.py:58 no Claude or Codex judge case read the changed text :: no `tests/agent_checks.py` case reads `run.md` or the `skip_cases` text, so a judge run would not exercise it; the Writing Great Skills Reader read it, and the held-line text that agents see is tested.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: on main 5623dc751, the 8 new cases fail; with the fix, `tests/test_cited_session_words.py`, `tests/test_turn_text.py`, `tests/test_plan_runs.py`, `tests/test_plan_coverage.py`, `tests/test_plan_parent.py`, `tests/test_stop_checks.py`, `tests/test_trello_coordinator.py`, `tests/test_scaffold_replay.py`, `tests/test_skill_links.py` and `tests/test_look_craft.py` ran 395 passed, and after the review fixes the changed tests ran 178 passed; ruff, ruff format, pyrefly and Semgrep `performance.yaml` clean; `hook_work.py --base origin/main --entry stop` on a copy of an installed project with a branch commit that adds an uncited user skip line: "counts head <= base: yes" in each run, CPU inside the control band in the 3-pass run with nothing else running (head minus base +0.6, -1.5 and -0.7 ms); `challenge --local` closing round at e5d9f9074: clean; a trial merge into develop plus main: no conflict from this branch, no port needed, 170 tests pass there
E2E: N/A — Stop check logic; the test runs the real Stop hook entry.
Real service: N/A — the check reads local transcript files and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: the coordinator flow and the Stop check each passed their own tests; nothing tested a decision made in one session and recorded in another. The new case is that test.

Delivery target: Merge
Delivery: Pending — required remote proof.
