# Release 3: keep project docs true and borrow design research rules

Status: Ready

## Outcome + scope

Installed projects stop shipping core docs that link missing files, name files the branch removed, or still read as a starter template; agents can audit and delete stale docs on request; and new screen patterns in an established app get a short, evidence-labelled research step. One step, one PR to `develop` (one CI round fewer than two step PRs), one release to `main`. Non-goals: any agent hook change (Stop, session start, tool hooks), checks on plans, ADRs, changelogs, handovers or todo lists, an automatic delete, a starter refresh job, and repair PRs in installed projects.

## Sources + coverage

Sources: maintainer message "I feel liek we need a hook before fully ending to check if we have updated any docs or md files that need updating without increasing tokens or prosing and following writing great skills kind of way for eg, readme.md, product,md ui-library etc all of that stuff before we end? But I don't want the hook to be crazy and prevent so much... look and study online and then discuss with gemini neon and let me know pls" read in full; maintainer message "we need to ignore plans right as I don't want it to be unnecessary checked etc" read in full; maintainer message "I've got so many files i.e. .md docs that were so stale that why I asked" read in full; maintainer message "We should also delete docs that are stale as well right?" read in full; maintainer message "sounds good and it should be in a really nice format like we have in writing great skills right and not prose" read in full; maintainer message "https://github.com/DilwoarH/ai-skills/blob/main/design-ideas/SKILL.md --> something we can seal from here when we're doing Design inspo etc?" read in full; maintainer message "go, then steal relevant then if you think is good to steal for our ui stuff etc... please liaise with gemini 4 neon as well pls" read in full; maintainer message "also remember hard-eng is hard for a reason" read in full; maintainer message "just release hard-eng no need to update all the repos, it will be updated when I start working on them ygm" read in full.
Also read: the design-ideas skill named above (ideas only; the repository has no license, so no text is copied); two Gemini 4 Neon reviews (doc check design, design research draft); the session findings list, with replays on the history of 25 local repositories and two report-only audit trials.
Reviewer: A second reader read only the sources file (the nine messages, the agreed v1 table), the design-ideas skill, the Gemini draft, the evidence file and this plan. It found 6 missing items (named agent cases and checks; the delete evidence and mention fixes; doc audit exclusions; handovers; open questions and the mockup offer; no route to the doc audit): each is now a row, a decision or an acceptance item. 4 additions: git-ignored targets and nested READMEs now cite their replay; two PRs became one; the notice cites the release cadence rule. 5 clashes: the reminder cut and the whole-project link check now say why they differ from v1; the file-read wording now matches the evidence; the starter replay names the starters it used; the exclusion test names handovers. 6 speed gaps: a check time line, one git call only on a deletion, a by-hand starter refresh with no network in `check`, a byte offset for rule text, one PR, and a run count for agent cases.
Deliverables: None
Review declined: .hooks/rule_files.py:118 ignored and submodule links fail in AGENTS.md and CLAUDE.md :: rule files must open on a fresh checkout for every agent, so the stricter rule-file link check stays; the plan's link exceptions name core docs that are not rule files.
Review declined: .hooks/doc_checks.py:135 HTML image targets are not read :: a missing image is a new kind of check, not a false block; the dead-link check reads Markdown links.
Review declined: .hooks/doc_checks.py:154 reference definitions whose destination sits on the next line, fence-aware comment removal, names inside HTML comments and escaped parentheses inside a destination :: rare Markdown forms; a stale name inside a comment is still stale text, so the removed-name check reads it.
Review declined: .hooks/doc_checks.py:101 a stale `.gitmodules` entry over an unstaged folder that replaced a tracked file still opens a link below it :: it needs a stale submodule entry and an unstaged file-to-folder change at the same path at once; the Git entry type needs a git call, and a `.git` check would fail every submodule that CI checks out without its contents; a stale entry over a regular file now fails.

- Doc check point: Proposal — "a hook" became the full `check` (pre-push and CI), never Stop: Stop runs after every reply, a Stop block costs one more turn, and no hook may get slower; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Dead link in a core doc: In scope — A core doc that links a missing file fails check
- Core doc names a removed file: In scope — A core doc that names a file this branch removed fails check
- README still a starter template: In scope — A README that keeps two starter lines fails check
- Plans and history docs out of the checks: In scope — Plans, ADRs, changelogs, handovers and dot-folders other than the Copilot rule file are never read by the doc checks
- Doc audit on request (stale lines): In scope — The doc audit reference lists stale lines with code evidence and skips plans, ADRs, changelogs, handovers and todo lists
- Delete stale docs: In scope — The doc audit reference deletes a doc only with finished-work, facts-elsewhere and no-broken-mention evidence, and fixes every mention
- Finished project plans in the delete half: Proposal — the doc audit may list a finished plan file of the project (for example `docs/plans/`) as a delete candidate with the same three kinds of evidence; never a Hard Eng plan (`features/`, `PLAN.md`) or an ADR; the no-plans request was about the end-of-work check, and 10 of the 11 trial deletes were such plans; the maintainer is told in the session reply; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- New projects from a starter: In scope — A new project made from a starter keeps no starter README
- Doc checks stay out of Stop: In scope — A quick check runs none of the doc checks
- Route to the doc audit: In scope — The workflow rules route a doc audit request to the doc audit reference
- Docs in Writing Great Skills form: In scope — The workflow rules name the form of living docs
- Review flags stale core docs and prose walls: In scope — The review rules flag a stale core doc and a prose wall
- Reminder of docs that name touched folders (v1 row 4, under the "go"): Proposal — cut, and the maintainer is told in the session reply: a printed reminder is not acted on, and the request said the check must not be "crazy"; the review row covers it with a finding that must be fixed or declined; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Old dead links (v1 row 1 said "new"): Proposal — the link check reads the whole tree, so old dead links fail too: the request named "so many" stale docs and "hard-eng is hard for a reason", and the whole-project check already holds every file's text, so it adds no git call; the maintainer is told in the session reply; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- A wider block set (linked docs, history docs by name): Proposal — not built: on replay the link hop added only false hits (an issue log and a decision log), and a history-name list leaks on each new repository; core names alone kept every true hit; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Semantic staleness by a check: Proposal — not built: most stale lines describe old behaviour, which no text check finds; the doc audit owns it; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Design research for an unsettled pattern in an established app: In scope — The UX rules route an unsettled pattern to design research
- Evidence labels, source ranking and source tips: In scope — The design research reference labels each source and ranks shipped work over concept shots
- New design steps reuse design research: In scope — The new design steps follow the design research reference
- Long fixed-section reports, reference quotas, invented tokens, standalone mockups of existing screens, a closing mockup offer, open questions to the user, weaker touch sizes: Proposal — not taken: they conflict with Writing Great Skills, `DESIGN.md` token ownership, HE-REAL-APP-PREVIEW and the ux.md Usability floors; yes — user, standing rule of 2026-11-11 that Hard Eng design is Claude's call
- Installed projects that fail a new doc check: Proposal — no repair PRs; each project fixes its docs when next worked on; yes — user, "just release hard-eng no need to update all the repos, it will be updated when I start working on them ygm". The coordinators still get one short notice at the release to `main`, under the standing release cadence rule.

## Repository context

Owners:
- Whole-project checks: `.hooks/whole_project.py` (`validate_whole_project`, `unnamed_markdown`), called from `.hooks/comments.py` (`whole_refusals`).
- Rule-file links: `.hooks/rule_files.py` (`link_targets`, `dead_links`, `rule_file_hits`).
- Changed files against the base: `.hooks/comments.py` (`added`, `removed`, `point`); renames read as in `.hooks/text_walls.py` (`old_names`).
- Rule text: `.agents/skills/he/references/workflow.md` (Context line), `.agents/skills/code-review/references/review.md` (finding lines), `.agents/skills/he-plan/references/ux.md` (Standard patterns route), `.agents/skills/he-plan/references/new-design.md` (Steps 1 and 2), `.agents/skills/research/references/external.md` (public-only queries, no guessed facts).
Same cause: Stale docs come from code changes that never touch the doc. The removed-name check reads the deleted and renamed paths from the change list the check already holds, with no git call; it makes one `git check-ignore` call only when a doc names a removed file, to skip a file that Git ignores. The link and starter checks read the core docs from the text the whole-project check already holds; the link check makes one `git check-ignore` call only when a link target is missing.
Single source: Core doc names: one tuple in the new doc check module. Link reading: `rule_files.link_targets`, reused. Starter lines: one data file, refreshed from the starter packages. Design research rules: one reference, linked from ux.md and new-design.md.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine, per the maintainer's standing rule that Hard Eng design is Claude's call):
- Core docs = `README.md` anywhere, root or nested `AGENTS.md`, `CLAUDE.md`, `PRODUCT.md`, `DESIGN.md`, `UI-LIBRARY.md`, `CONTRIBUTING.md`, `ARCHITECTURE.md`, and `.github/copilot-instructions.md`, outside plan folders at the repository root (`features/`, `docs/plans/`, `docs/planning/`), history folders anywhere (`adr`, `adrs`, `handover`, `handovers`, `changelog`, `changelogs`: the kinds the non-goals name, so an exclusion list, not a block list) and dot-folders. Rule files (`AGENTS.md`, `CLAUDE.md`, the Copilot file) keep the older rule-file link check, which counts only tracked targets: every agent must open them on a fresh checkout. Replay on 25 repositories: dead links 4 true and 0 false; removed-file names 7 true events and 0 false, about 4 of them at branch level in all that history.
- All three doc checks run only in the full `check` (`validate_rules` with `full`, which `--quick` and so Stop never run); a test pins it.
- Dead links and starters are whole-project checks, so old faults fail too: per HE-DEBT-SHRINK-ONLY only the change that installs Hard Eng can record debt, and `validate_whole_project` reads no debt file. Links resolve from the doc's folder, and a link that starts with `/` from the repository root, as GitHub and GitLab show them; a link that leaves the repository fails. A link target that is tracked, a folder holding tracked files at any depth, git-ignored (one batched `git check-ignore`, only when a link misses every tracked target), inside a submodule or behind a symlink counts as present (the first replay's false hits were links into ignored folders and submodules). Replay of these exact rules on the current files of 25 local repositories and this one: dead links 2 true and 0 false (one script fault, a link to a folder whose files sit deeper, fixed by the any-depth rule); starters 3 true and 0 false; this repository 0.
- The one dot-folder file read: `.github/copilot-instructions.md`, an agent rule file. Every other dot-folder is skipped. History replay of the removed-name rule with only these exclusions: 8 true events (3 of them in that file) and 0 false.
- New projects: `--new` creates projects from these starters (`new_project.py`), and a starter README would fail the new check at once. `new_project` deletes a README the starter wrote when the repository had none of its own (the same owner already drops `flutter create` template comments); a kept README of the user's stays. The starter match is the doc check's own.
- Removed-file names are a branch check: a path the branch deleted or renamed, named in a core doc at the head. It reads the changed paths the full check already holds and makes no git call for them; one `git check-ignore` call runs only after a core doc names a removed path, so a file that Git ignores is skipped. A bare root file name counts only when no other tracked file has that name.
- Starter README: the root README or one beside a package manifest holds 2 or more lines copied word for word from a starter README. Replayed with create-vite 9.4.0, create-next-app 16.5.0 and `flutter create` (app): 3 projects fail, 0 false. The builder adds the `flutter create` package, the Appwrite function starter and `bun init` lines, and replays all 25 repositories again before release. Generic lines (the run command, the localhost line) are not starter lines. The lines sit in one data file with the starter versions; a maintainer refreshes it by hand; `check` needs no network.
- Doc audit = a new reference `.agents/skills/he/references/doc-audit.md`, with no command and no hook. The workflow.md docs line routes a doc audit request to it; `he/SKILL.md` stays unchanged. Stale-line audit reads core docs and the docs they link, and skips plans, ADRs, changelogs, handovers and todo lists. The delete half also reads handoff notes, session notes, issue logs, e2e evidence, research notes and finished non-Hard-Eng plans, never Hard Eng plans or ADRs. A delete needs (a) finished-work evidence, (b) where the still-true facts live, (c) every mention found and fixed in the same change; any part missing → listed as unsure. Never call a thing gone on one empty search. Trial on three projects: 57 stale lines, 15 of 15 spot-checked true. Delete trial on two projects: 11 delete candidates, 6 checked true; old e2e run folders with no retention rule stayed unsure.
- Rule text bytes: every line added to `workflow.md` or `review.md` (loaded often) is offset by an equal or larger cut in the same file; `tests/test_skill_links.py` holds every size limit.
- Design research = a new reference `.agents/skills/he-plan/references/design-research.md` in Writing Great Skills form, from the Gemini 4 Neon draft, checked against this checkout (sizes, anchors and line numbers). Probes on 2026-12-03: the Apple HIG JSON address answers 200; Behance answers 403; Mobbin redirects to sign-in; Dribbble returns an empty page without a browser. `he-plan/SKILL.md` stays unchanged (7,997 of 8,000 bytes).
Authority: Human-loop: the maintainer said "go" on 2026-12-03 to both items. Commits, pushes and the rebase merge of each step PR into `develop` are covered by the standing approval to merge task PRs when green. The release to `main` follows the release cadence rule.

## Acceptance + steps

Step 1 (`features/docs-and-design-release-3/docs-and-design/PLAN.md`), design research:
- [ ] The UX rules route an unsettled pattern to design research → N/A — rule text in `.agents/skills/he-plan/references/ux.md`; `tests/test_skill_links.py` checks the link and the size; `check` passes HE-NAMED-MARKDOWN; real agent runs in Verification.
- [ ] The design research reference labels each source and ranks shipped work over concept shots → N/A — rule text; a fresh-subagent clarity check (Writing Great Skills Reader) on the new text; agent cases `design-research-established-app` (must load it) and `routine-ui-edit-skips-research` (must not) in `tests/agent_checks.py`, Claude and Codex, repeat 3, judged: 12 runs.
- [ ] The new design steps follow the design research reference → N/A — rule text in `new-design.md`; `tests/test_skill_links.py`.

Step 1, doc checks:
- [ ] A core doc that links a missing file fails check → `tests/test_doc_checks.py::test_a_core_doc_that_links_a_missing_file_fails_check`.
- [ ] A link into a git-ignored folder, a submodule or a symlink passes in a core doc that is not a rule file → `tests/test_doc_checks.py::test_a_link_into_an_ignored_folder_a_submodule_or_a_symlink_passes`.
- [ ] A core doc that names a file this branch removed fails check → `tests/test_doc_checks.py::test_a_core_doc_that_names_a_file_this_branch_removed_fails_check`.
- [ ] A README that keeps two starter lines fails check → `tests/test_doc_checks.py::test_a_readme_that_keeps_two_starter_lines_fails_check`.
- [ ] Plans, ADRs, changelogs, handovers and dot-folders other than the Copilot rule file are never read by the doc checks → `tests/test_doc_checks.py::test_plans_adrs_changelogs_handovers_and_dot_folders_other_than_the_copilot_rule_file_are_never_read`.
- [ ] A branch that deletes no file makes no extra git call → `tests/test_doc_checks.py::test_a_branch_that_deletes_no_file_makes_no_extra_git_call`.
- [ ] A quick check runs none of the doc checks → `tests/test_doc_checks.py::test_a_quick_check_runs_none_of_the_doc_checks`.
- [ ] A new project made from a starter keeps no starter README → `tests/test_new_project.py::test_a_new_project_made_from_a_starter_keeps_no_starter_readme`.
- [ ] The doc audit reference lists stale lines with code evidence and skips plans, ADRs, changelogs, handovers and todo lists → N/A — rule text; agent case `doc-audit-sealed-copy` in `tests/agent_checks.py` on a fixture with planted stale lines, a dead doc and a plan, Claude and Codex, repeat 3, judged: 6 runs.
- [ ] The doc audit reference deletes a doc only with finished-work, facts-elsewhere and no-broken-mention evidence, and fixes every mention → N/A — rule text; the same agent case.
- [ ] The workflow rules route a doc audit request to the doc audit reference → N/A — rule text in `workflow.md`; `tests/test_skill_links.py` checks the link.
- [ ] The workflow rules name the form of living docs → N/A — rule text in `workflow.md`; `tests/test_skill_links.py`.
- [ ] The review rules flag a stale core doc and a prose wall → N/A — rule text in `review.md`; `tests/test_skill_links.py`.

Whole release:
- [ ] The whole-project check keeps its time → N/A — a timing, not a test: `check --static` on this repository and on the largest local project, develop against the branch, 5 runs each, recorded in Verification.
- [ ] A quiet Stop keeps its modules and git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) passes unchanged.
- [ ] A session start compiles no more patterns → `tests/test_gate_speed.py::test_the_session_start_modules_compile_no_more_patterns_at_import` (existing) passes unchanged.

## Baseline + execution

Result: Passed
Evidence: `origin/develop` 22c086181: GitHub runs `Hard Eng` and `Canary` on the push completed with success (read 2026-12-03 with `gh run list --commit 22c08618129727090effaf3123874b85f4a2b2e0`); the same commit released to `main` as ffa5284, where `Hard Eng` and `Canary` passed.
Execution: One builder (Sonnet high, the implementation role), failing tests first, rule text after the checks. A fresh GPT 6.2 Sol review on the PR. Agent cases run only after every change, review fixes included. Complete checks run alone on the Mac.

## Risks + recovery

- A false block has no waiver. Recovery: a Hard Eng fix in the check, proven by a replay on the local repositories before release.
- Old faults fail on the next update (3 starter READMEs, dead links and stale names in a few projects). Recovery: each project fixes its docs when next worked on.
- The doc audit can call a thing gone on one empty search. The reference asks for a second search before any finding.

## ux_reference

N/A — no visible change in Hard Eng.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user-facing journey; the checks are proven by tests on real git repositories and by replays.
Real service: N/A — no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
