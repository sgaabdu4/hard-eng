# Legacy debt: record old findings at install or update, then fix 10% of them in each PR

Status: Ready

## Outcome + scope

A change that installs Hard Eng, or a Hard Eng update change, records the old findings of the project in `hard-eng.debt.json`: gate findings (by `adopt`) and whole-project rule findings (by `adopt`, and by the update itself with no agent step). Each later ordinary PR must remove at least 10% of the total that the schedule started with, so the file is empty after 10 PRs and is then deleted; after that no ordinary change can add it again. The full check also runs the gates when rule findings exist and fails at the end with both lists (#1074). Non-goals: the update cannot run gates, so an update records rule findings only; gate findings that a new release adds still need `adopt` in the update branch. Gate debt keeps its form-only match (no line numbers).
Journeys: N/A — check and update messages only; no user-facing journey.

## Sources + coverage

Sources: the task owner's brief `/Users/abid/hard-eng-wt/legacy-debt-BRIEF.md`, read in full; the user's order (9 Dec 2026), quoted in that brief, read in full; issue #1074, read in full.
Reviewer: N/A — the brief is one short source; the second reader is the `challenge` review of the final head.
Deliverables: None

- Record at install or update: In scope — "an update records the rule findings of the base and its PR passes"
- Rule findings recorded per header, digits as N, paths with digits or brackets: In scope — "recorded rule hits do not raise; a path with digits or brackets matches"
- Never recorded (tests, lockfiles, secrets, secret headers): In scope — "failing tests and secret headers are never recorded"
- 10-PR schedule (`total`, `prs`): In scope — "an ordinary PR under its quota fails; at its quota it passes; PR 10 needs zero"
- After zero no new file: In scope — "an ordinary change cannot add the file"
- One command keeps the file exact: In scope — "`adopt` drops fixed lines and sets prs; check prints it"
- New code strict: In scope — "a new finding on an added line fails; a recorded line that is edited but not fixed fails"
- #1074 gates run with rule findings: In scope — "gates still run when rule findings exist"
- Rule text HE-DEBT-SHRINK-ONLY: In scope — "rule text states the schedule"
- `prs` at least the base's + 1 (not exactly + 1): Proposal — a release PR from develop to main carries several counted PRs, and a higher `prs` only makes the quota stricter; yes — coordinator, brief design point 4 ("change it only with evidence, and say why")

## Repository context

Owners: `.hooks/debt.py` owns the debt file (load, record, judge, shrink check). `.hooks/whole_project.py` owns the whole-project rule pass. `.hooks/comments.py::validate_suppressions` owns the changed-line diff (`added`) and calls the whole pass. `.hooks/gate_runner.py::check` and `adopt` own the order of the check. `setup.py::plan_install` is the only new code that runs during an update: `update_runner.update_command` starts the project's installed (old) `hard-eng.py`, and `update.update_plan` commits what the new source's `setup.py --plan` prints in `files`. So the update record lives in the plan output.
Same cause: HE-DEBT-SHRINK-ONLY let only the install record debt (`debt.refuse_new_debt`); every later rule that judges old code (HE-UI-SOURCE, Clock in tests) then stopped every PR of an installed project. This change fixes the cause for gates and rules alike.
Single source: the debt file format, its line count and the schedule quota live in `debt.py` only; `whole_project.py` asks `debt.py` which rule hits are recorded. The update detector is `update.recorded_revisions` (reused, not copied).

Rule headers of the whole-project pass, recordable or never:

- HE-NO-SWITCH-OFF: never — it holds secret-scan switch-offs (Gitleaks allowlists, security marks) next to other ones.
- CI secret upload: never — about secrets.
- CI mise token: never — about tokens.
- Formal prover gate required, HE-COMMENT-LINES (markers and comment blocks), HE-NAMED-MARKDOWN, HE-LEAN-RULE-FILES, HE-LIVING-DOCS, HE-HOT-PATH (RLS auth calls), SQL schema invariant violation, Dead Python code, HE-ENV-CONFIG, E2E-CLEANUP, AI stacked retries, Backend query name missing from the schema, Silent drop of a failed reply, Clock in tests, Antigravity plugin MCP, HE-UI-SOURCE: recordable — old code findings with no secret.
- "UI files found at …; add them to ui_paths": never — a setup step, not an old finding.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the user's order of 9 Dec 2026 in the brief ("Let hard eng work by recording and fixing like 10% of issues in each PR"); the brief forbids push and PR.

## Acceptance + steps

- [ ] Logic: an update plan records the base's rule findings, keeps gate debt, adds new lines to `total` and keeps `prs` → `tests/test_debt_schedule.py`.
- [ ] Logic: the update change passes the shrink check; an ordinary change cannot add the file → `tests/test_debt_schedule.py`.
- [ ] Logic: an ordinary PR under its quota fails; at quota it passes with `prs` + 1; PR 10 needs zero; a stale `prs` names `adopt` → `tests/test_debt_schedule.py`.
- [ ] Logic: recorded rule hits do not raise; a hit on an added line and an edited recorded line fail; a path with digits or brackets matches; a gone recorded line names `adopt` → `tests/test_debt_schedule.py`.
- [ ] Logic: failing tests and secret headers are never recorded → `tests/test_debt_schedule.py`.
- [ ] Logic: the full check runs the gates when rule findings exist and fails at the end with both (#1074) → `tests/test_debt_schedule.py`.
- [ ] Rule text: HE-DEBT-SHRINK-ONLY and its copies state the schedule → Reader check.
- [ ] Real projects: the large web project's update records and passes; one new faulty line fails; a PR under quota fails; other sealed projects keep their result.

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: One builder, this session. Order: schedule and record, rule debt and #1074, rule text, real-project proof, static gates and timing, one `challenge --local` round.

## Risks + recovery

The update plan runs the whole rule pass under the old caller's 60-second limit; timed on the large web project before release. The record is made on the base tree before the new scaffold files are written, so a rule hit in a file the update rewrites can be gone after it: the update change does not fail on gone lines, and the next `adopt` drops them. Recovery: revert the commits.

## ux_reference

N/A — check messages only; no visible UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; real-project replay covers the check.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: Pending
