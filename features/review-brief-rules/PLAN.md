# Review brief rules: the review bundle names the rules that the changed plans cite, so a part a rule requires is not called extra work

Status: Complete

## Outcome + scope

A reviewer no longer calls a rule-required change extra work. When the changed plans cite rule IDs (`HE-*` from Hard Eng's requirements, `REQ-*` from the project's), the open review bundle names each cited ID once with the file that holds its text. An ID counts only when the requirement registry holds it and it is not retired, so a one-part word such as a codec name is not a rule. Outside the fenced bundle, the review brief adds one fixed line: a part that one of these rules requires is not extra work, so judge it against the rule. The IDs come from the changed plan texts that the bundle already reads, with no rule run and no stored state, and the brief adds bytes only when a plan cites an ID. The PR uses `Refs #1135`. Non-goals: a rule that no changed plan cites, closing review rounds, and the debt record, which the reported finding never reached because the branch's own new code raised it.
Journeys: N/A — no user-facing journey; Hard Eng's review brief changes.

## Sources + coverage

Sources: issue #1135 with its comments, item 9, read in full; the coordinator's #1135 triage note (item 9), read in full; the coordinator's task message of 13 Dec 2026, read in full; the coordinator's decision message of 13 Dec 2026 (the reported case, the cited-rules shape, decisions 1 and 2), read in full; the common builder brief of 12 Dec 2026, read in full
Reviewer: the coordinator's second reader on 23e9b871f found seven gaps, each folded in: the triage note and the common builder brief were missing from Sources; row 16 was wider than the cited-rules shape, and the dropped debt-record part had no row; the red test did not reproduce the reported shared-part case, the repeated ID, the REQ-* ID or where each rule's text lives; the no-cited-rules row named the wrong source and left out "no rule run and no stored state"; Refs #1135 and the ship and gate steps had no row; the fixed instruction line sat inside the fenced data block; the tests named a new file instead of `tests/test_challenge_rules.py`
Deliverables: None

- #1135 item 9 and the coordinator decision of 13 Dec 2026, pass the cited rules of the reported case into the review brief: In scope — the review brief names each cited ID once with the file that holds its text, and one fixed line outside the fenced bundle says that a part a cited rule requires is not extra work
- #1135 item 9, the reported case, a shared part that the same-part rule required, called more than needed: In scope — on a branch that extracts a shared part, whose changed plan cites HE-UI-SOURCE twice and a REQ-* ID
- Coordinator decision of 13 Dec 2026, no rule run and no stored state, and bytes only when a plan cites IDs: In scope — with no changed plan, or no cited ID, the review brief holds no cited-rules part and no fixed line, so it needs no rule run and no stored state
- #1135 triage note (item 9), the debt-record part (removed hard-eng.debt.json rule entries, cleared whole-project hits), and findings outside the reported case, such as a rule that no changed plan cites: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 13 Dec 2026: "1 accepted for findings outside the reported case."
- #1135 "Seen once" needs a second sighting or a repro first: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 13 Dec 2026: "2 accepted: build it now, as a Later — coordinator row with the ADR 0003 authority form; the red test reproduces the missing brief text."
- Coordinator, the smallest fix that reaches the reported case: In scope — the review brief names each cited ID once with the file that holds its text
- Coordinator, keep it small and bounded: In scope — the cited-rules part has its own byte cap, so the diff room and the cut-file list stay the same
- Coordinator task message and the common builder brief, Refs #1135 and the ship and gate steps: In scope — Refs #1135; hook_work before the first review shows "counts head <= base: yes" and CPU inside the control band for each entry

## Repository context

Owners: `.hooks/challenge_bundle.py` (`open_bundle`, the open review bundle, which already reads the changed plan texts), `.hooks/challenge.py` (`prompt_for`, the review brief, which holds the reviewer's instructions outside the fenced bundle), `.hooks/requirement_registry.py` (`REQUIREMENT_ID`, the rule ID form, and `REQUIREMENT_FILES`, the files that hold rule text).
Same cause: `open_bundle` passes commits, changed plan parts and the diff, and nothing names the rules that the changed plans cite, so a reviewer sees a rule-required change, such as a shared part, as more than needed (#1135 item 9).
Single source: the rule ID form stays `REQUIREMENT_ID`; the rule text files stay `REQUIREMENT_FILES`; the registered rules stay `registry_entries`; the bundle stays `open_bundle`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task message: "#1135 item 9, the review brief does not name the Hard Eng rule findings that the branch clears ... Keep it small and bounded; Refs #1135."

## Acceptance + steps

- [x] Regression: on a branch that extracts a shared part, whose changed plan cites HE-UI-SOURCE twice and a REQ-* ID, the review brief names each cited ID once with the file that holds its text, and one fixed line outside the fenced bundle says that a part a cited rule requires is not extra work (#1135 item 9; the coordinator decision of 13 Dec 2026), through `challenge.prompt_for` → `tests/test_challenge_rules.py::test_the_brief_names_each_rule_the_changed_plans_cite_once_with_where_its_text_lives` (fails before the fix in `.hooks/challenge_bundle.py` and `.hooks/challenge.py`)
- [x] Logic: with no changed plan, or no cited ID, the review brief holds no cited-rules part and no fixed line, so it needs no rule run and no stored state (the coordinator decision of 13 Dec 2026) → `tests/test_challenge_rules.py::test_the_brief_names_no_rules_when_no_changed_plan_cites_one`
- [x] Logic: the cited-rules part has its own byte cap, so the diff room and the cut-file list stay the same (the coordinator task message of 13 Dec 2026: "Keep it small and bounded") → `tests/test_challenge_rules.py::test_the_cited_rules_part_keeps_to_its_own_cap`
- [x] Logic: Refs #1135; hook_work before the first review shows "counts head <= base: yes" and CPU inside the control band for each entry, and runs again after a rebase only when `git range-diff` shows this branch's commits changed; ruff, ruff format, pyrefly and Semgrep `performance.yaml` pass on the changed files; `challenge --local` ends clean; Complete passes against origin/develop; `pr-text` passes; the PR is not merged or watched (the coordinator task message of 13 Dec 2026; the common builder brief of 12 Dec 2026) → N/A — ship and gate steps; result in Verification

## Baseline + execution

Result: Passed
Evidence: On 23e9b871f, before any edit, `uv run pytest -q tests/test_challenge_rules.py`: 28 passed in 161 s.
Execution: One builder, this session. The red test is committed first, then the fix. Reviews run through `challenge`. After a rebase, hook work and Complete run again only when `git range-diff` shows this branch's commits changed.

## Risks + recovery

A plan that cites many rules crowds the bundle. Recovery: the part has its own byte cap. A plan that cites a rule for a part the rule does not require. Recovery: the line asks the reviewer to judge the part against the rule, not to accept it.

## ux_reference

N/A — Hard Eng internals; no visible UI.

## Verification

Result: Passed
Evidence: The Regression test failed before the fix at ffa0dcc5c (both prompt paths lacked the cited-rules part; the cap test found no part). After the review fixes, `tests/test_challenge.py`, `tests/test_challenge_rules.py`, `tests/test_challenge_host.py`, `tests/test_ship_review_findings.py` and `tests/test_requirements.py`: 184 passed. The repository's requirement registry check passes with the new tests. ruff and ruff format clean; Semgrep `performance.yaml` clean on both changed hook files; pyrefly shows no error in the changed lines. `hook_work.py --base origin/develop` at 5b20b9e86, before the first review: pre-push, session and guard each "counts head <= base: yes", CPU inside the control band; the stop entry found nothing to check. `challenge` round 1 at 5b20b9e86 found 4 points: 3 fixed (registered rules only, the reviewer may read the cited rule's entry and its links, test IDs built at run time), 1 declined below; round 2 clean at 680714a4a. After the rebase onto develop 9dc2d11b1, `git range-diff` showed every commit unchanged, and Complete (`check --base origin/develop --plan-stage Complete`) passed at a78767c42. Round 3 there found 2 points: the readable links are now repository files only, and 1 is declined below.
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call is added.
Review declined: .hooks/challenge_bundle.py:137 .hooks/challenge_bundle.py:143 every open review scans the changed plan texts for cited rules twice :: the scan reads a few plan texts and the two rule files once each in a run that then waits minutes for a model; choosing the line from the rendered bundle would let fenced diff text, such as this branch's own tests, add an instruction
Review declined: .hooks/challenge_bundle.py:135 .hooks/requirement_registry.py:149 a committed registry file that links to a file outside the checkout is read before the reviewer's sandbox starts :: the requirement registry check reads the same files the same way in every `check`, and the bundle passes only the IDs that the plan text already names, never the file's text

Delivery target: Merge
Delivery: Pending — required remote proof.
Retro: (1) the first review found that the brief told the reviewer to skip skill files while the cited rule's text lives in one → None, the fixed line now names the rule's entry and its links as readable. (2) the first build counted any `HE-` word as a rule and the tests named unregistered IDs → None, the registry already held the answer; the bundle and the tests now use it.
