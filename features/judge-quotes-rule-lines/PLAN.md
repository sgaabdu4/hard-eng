# Agent case judges quote the rule lines they grade

Status: Complete

## Outcome + scope

An agent case judge grades by the rule lines of the installed reference, quoted into its rubric at run time, so a rule change reaches the judge and its calibration at once; a judge that cannot find a rule line it grades by leaves the case Ungraded. Rule-text work runs the Reader and one agent case per client before the first independent review. The doc audit rule names a search of the history by path as a valid second search, which real judges reading the live rule refused. Non-goals: any hook or `check` change, a wider read check for agents, new cases.

## Sources + coverage

Sources: maintainer message of 2026-12-04, "so isn't this an issue with hard-eng when it doesn't fix the root cause and then basically just go on a review loop or is that not the case and I'm being an idiot", read in full; maintainer message of 2026-12-04, "Okay, this repo is hard-eng so fix pls and also remember hard-eng is ahrd for a reason but also Performance, speed, O(1), efficiency without regression and also we need to ensure it works fine etc...", read in full.
Also read: the release 3 review rounds (`features/docs-and-design-release-3/PLAN.md` Verification): round 5 found that the doc audit judge restated rule lines, and that its copy had gone stale against the rule.
Reviewer: A second reader read only the two messages, the coordinator's answer to the first, and this plan. It found 5 gaps and 1 unsupported addition: fresh reviews instead of `challenge` rounds and the "hard" demand had no row; the cost of the new lookup and the limit of the proof were unstated; the dropped "optional" sentence had no reason. Each is now a row, a decision or a limit.
Deliverables: None

- Judge copies of rule lines went stale: In scope — The judge grades by the rule lines of the installed reference
- A renamed rule line hides behind an agent failure: In scope — A renamed rule line leaves the case Ungraded before any agent failure
- Fixes landed after a clean review: In scope — Rule-text work runs the Reader and one agent case per client before the first independent review
- Fresh reviews instead of `challenge` rounds: Proposal — no change: Hard Eng already runs each independent review through `hard-eng.py challenge`, which reviews the change since the last round, rechecks only earlier points after findings and prints the fix rules; the four fresh reviews were the coordinator's own choice, now a coordinator memory; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- "hard-eng is hard for a reason": In scope — A renamed rule line leaves the case Ungraded before any agent failure
- "Performance, speed, O(1), efficiency without regression": In scope — No hook or check file changes and no rule text that loads in every session of an installed project
- A judge reading the live rule refuses a valid second search: In scope — The doc audit rule accepts a search of the history by path as the second search

## Repository context

Owners: agent case judges in `tests/agent_checks.py` (`judge_design_research`, `judge_doc_audit`, `judge_rubric`); rubric text in `tests/agent_doc_text.py`; reference reads in `tests/agent_actions.py` (`reference_lines`, `missing_rules`); source repository rules in `AGENTS.override.md`.
Same cause: each rubric restated rule wording by hand. `rule_lines` reads the graded lines from the Hard Eng source the case installed, the text the agent also reads, so judge and agent see one text; a bare run or an agent edit of its copy cannot change what the judge reads.
Single source: the rule lines live in the references only; each rubric names them by their start (`DESIGN_GRADED`, `AUDIT_GRADED`, built on the read-check starts) and keeps only fixture facts and grading floors that no rule line states.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine, per the maintainer's standing rule that Hard Eng design is Claude's call):
- Each graded start must name exactly one installed line; none or several leaves the case Ungraded with the start named. The quote is resolved first in each judge, so a renamed line never reads as an agent fault.
- The read check (`DESIGN_RULES`, `AUDIT_RULES`) stays as it is: widening it would change what agents must read.
- Kept as grading floors, since no rule line states them: at least two sources for this case, a `[seen]` reference gives its URL, evidence sits beside its change, staging is not graded. The Gather line ("no fixed quota") is not quoted, so the judge reads no conflict with the two-source floor.
- Cost: the judge lookup reads one installed reference per judged case, once: O(lines of that file), in test tooling only; no hook, `check` or CI gate runs it.
- The Reader-and-case step lives in `AGENTS.override.md`, which Claude and Codex both load in this repository only: `.claude/rules/subagents.md` ships to installed projects, which hold no agent cases, and Codex does not load it, so it keeps develop's text. The line joins the Writing Great Skills line: 5762 bytes against 5623, in a file no project receives. It is guidance with no machine check: no file or command shows when a Reader ran.
- The judge quotes the source the case installed (`Run.source`, the checkout or `--source` revision), so `--bare` runs keep their own checks and an agent that edits its copy of a rule fails for the edit. Quoted lines match at any length; the 40-character floor stays in the read check only.
- Calibration samples hold only results the fixture backs: `git log -S build.sh` finds the commits that wrote the README, so the passing sample's second search is `git ls-files '*build.sh'`, which both the old and the new rule accept. No sample depends on the new path-log wording, so a `--source` comparison with an older revision still calibrates.
- Calibration samples follow the live rule, not the old judge copy: each finding names its doc line, the deleted doc's Finished, Facts kept and Mentions evidence sit in its own item as the delete row asks, and the mention search runs by name and by path. Real judges refused each old form against the live rule.
- The doc audit's second-search line states its reason (a second search must find what the first could miss) and lists kinds as examples: another spelling, a file listing (`git ls-tree`) or the history (`git log -S`, `git log --all -- <path>`). Agents on both clients used `git log --all -- <path>`; a Codex judge reading the old line refused it 3 of 3 and accepted the same reply with `git log -S` 3 of 3. The reference loads on request only.
Authority: Human-loop: the maintainer said "fix pls" on 2026-12-04. Commits, pushes and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green.

## Acceptance + steps

- [x] The judge grades by the rule lines of the installed reference → `tests/test_agent_doc_cases.py::test_the_judge_grades_by_the_rule_lines_of_the_installed_reference`.
- [x] A renamed rule line leaves the case Ungraded before any agent failure → `tests/test_agent_doc_cases.py::test_a_renamed_rule_line_leaves_the_case_ungraded_before_any_agent_failure`.
- [x] Rule-text work runs the Reader and one agent case per client before the first independent review → N/A — guidance in `AGENTS.override.md`; no machine check can see a Reader run.
- [x] No hook or check file changes and no rule text that loads in every session of an installed project → N/A — the diff touches `tests/agent_*.py`, the on-request `doc-audit.md` reference (5687 bytes against 5577), the repository-only `AGENTS.override.md` and this plan.
- [x] The doc audit rule accepts a search of the history by path as the second search → N/A — a judge-only probe of a real Codex reply with `git log --all -- <path>` and of a path-log sample on both clients, recorded in Verification.
- [x] An agent edit of the rule or a bare run keeps the case checks → `tests/test_agent_doc_cases.py::test_an_agent_edit_of_the_rule_or_a_bare_run_keeps_the_case_checks`.
- [x] A real judge still grades every calibration report of both rubrics → N/A — one `tests/agent_checks.py --judge` run of the design research and doc audit cases on each client, recorded in Verification.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` 876c43e9b (release 4 step 1 merged): `ship --stage delivered` passed on it (2026-12-04).
Execution: by the coordinator, failing tests first.

## Risks + recovery

- Judges differ on one mention search by stem: Claude's judge accepted the old one-search mention sample once, Codex refused it in every graded run. The passing sample shows both searches, so calibration holds on both.
- No measure yet shows fewer review rounds; the next rule-text change records its round count in its Verification.
- A reworded rubric misleads a real judge → the calibration controls fail the case as Ungraded; the real judge runs before the review.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no visible change.

## Verification

Result: Passed
Evidence: Tests: each new test failed before its change (the stale rubric could not grade by the rule; a renamed line did not stop the case; an agent edit of its rule copy turned into Ungraded); `tests/test_agent_doc_cases.py` and `tests/test_skill_links.py` 71 passed at the final text; every test file that names a changed file passed (536 tests) before the sample fixes. Real judges, judge only, at the final text: all nine samples 2 runs each, 18 of 18 graded as expected on Codex `gpt-6.2-sol` and 18 of 18 on Claude `claude-opus-5-5`. Probes that drove the fixes: the old passing sample failed on gpt-6.2-sol for a missing doc line (2 of 3), one mention search (2 of 2 graded runs) and evidence split from its deletion item (4 sightings); each sample now follows the live rule and holds only results the fixture backs. A Codex reply with `git log --all -- <path>` as its second search failed 3 of 3 under the old rule line, passed 3 of 3 with `git log -S` and 3 of 3 under develop's judge text, so the rule line now lists the history by path among its examples; the path-log sample graded 15 of 15 on each client before it left the runtime samples. Full cases (`tests/agent_checks.py --judge`) at the final text: Claude PASS design research and PASS doc audit. Codex gpt-6.2-sol FAIL both, each on a real agent fault: its design plan wrote "seen" inside link text and cited Shopify with no label (develop's judge text fails the same plan 3 of 3, so no regression), and its doc audit read command chained `cat` with `rg`, failed and returned no rule text, which the read check caught. Earlier full runs: Codex design PASS once, doc audit FAIL once on a build row that named no command. Static gates and `check --base origin/develop --plan-stage Complete --static` pass. Rule text: Reader rounds on the moved review step (2 quotes, then reworded) and the doc audit line (1 quote, then no quotes), each reworded.
Retro: The first rubric rewrite pointed at rule lines but kept samples written to the old judge copy, so real judges reading the live rule refused the passing sample three ways → each sample now follows the live rule, and the judge-only probe grades every sample on both clients before a full case. I ran Codex once on its default model instead of the model `models.json` names → the full cases ran again on gpt-6.2-sol. I told the maintainer a stale sample failed "on both models" before Claude's results were read → corrected in the next update.
E2E: N/A — no user-facing journey; the agent cases are the proof.
Real service: N/A — the change calls no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
