# The official Supabase and Appwrite agent skills are embedded in the backend skills, pinned and freshness checked

Status: Complete

## Outcome + scope

Issue #914 is fixed. A sync script copies each useful official vendor skill into its backend skill as `references/official/<skill>/`. Each folder holds the upstream license and a `SOURCE.json` with the repo, path and commit. The route table of each backend skill names each embedded folder, and each row says what ours keeps. Each skill gains `references/official-differences.md`, which judges every vendor line against ours. The skill pin freshness gate and the bump job's sync came from the CI hygiene work. This plan cites their tests. Non-goals: separate installed skills, the `appwrite-review-*` skills, and any growth of always-loaded text.
Journeys: N/A — Hard Eng has no app screens; the change is skill text and a sync script.

## Sources + coverage

Sources: issue #914 body, read in full
Reviewer: A second reader read only the issue and this plan. It found 5 source items with no row, 11 rows whose line did not fully prove the item, and 4 acceptance lines that carried a plan rule. Repaired: rows for acceptance bullets 1 and 4, the two Supabase skills and the bump job's sync; Proposal rows for the "ours:" form in place of "our rule wins" and for the Appwrite half, which ships in its own repository; acceptance words now name the descriptions, both Codex limits, the `SOURCE.json` listing and the Marionette limit. Declined: "one step each", which is the gate's output form, not a new rule.
Deliverables: None

- #914 fix 1: copy the useful official files into each backend skill as references, each with its license and a source file of repo and commit: In scope — Each embedded folder records its source and license
- #914 the Supabase skills `supabase` and `supabase-postgres-best-practices`: In scope — the Supabase embed holds `supabase` and `supabase-postgres-best-practices`
- #914 fix 1: do not install them as separate skills: In scope — holds no nested `SKILL.md`
- #914 fix 2: the routing table names each official reference: In scope — Each official row names its folder and the differences ours keeps
- #914 fix 2: each route row names the work it covers and says that our rule wins on a conflict: Proposal — each row names its folder and an "ours:" line that links `official-differences.md`, in place of a line that says our rule wins; no test checks the work named on each row; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #914 fix 3 and the Appwrite half of fixes 1 and 2: Proposal — the Appwrite embed, its route rows and its exclusion of the `appwrite-review-*` skills ship in the `appwrite-backend` repository's own PR, with its own freshness check and job; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #914 fix 4: a sync script copies the pinned upstream commit: In scope — The sync rebuilds the folder exactly from the recorded commit
- #914 acceptance: the sync script rebuilds the folder exactly from that commit: In scope — The sync rebuilds the folder exactly from the recorded commit
- #914 fix 4 and acceptance: a recorded commit behind upstream past the cutoff fails; one at the head passes: In scope — Pins behind the cutoff fail with one step each, and pins at or past it pass
- #914 fix 4: the bump job runs the sync and bumps the commit in its one PR: In scope — runs each sync script after every pin of its skill
- #914 acceptance: the routing table names each embedded reference and a link test resolves every link: In scope — Every distributed skill link resolves
- #914 acceptance: always-loaded text does not grow: In scope — Always-loaded text keeps its size
- #914 acceptance: Codex reference size limits hold: In scope — Distributed skills fit the Codex skill limit

## Repository context

Owners: `official_skills.py` at the repository root (sync, `--bump`, split), registered in `hard-eng.gates.json` beside `release_canary.py` so the format, lint, types, dead-code, duplicates and security gates cover it; `.agents/skills/supabase-backend/` (SKILL.md route rows, `references/official/`, `references/official-differences.md`, `deploy-and-mcp.md`, `migrations-and-testing.md`, `query-optimization.md`); the `appwrite-backend` skill lives in its own repository and changes through its own PR; `.hooks/source_pins.py` and the `source-freshness` gate (CI hygiene work).
Same cause: N/A — new embedded references; no earlier fix of this cause. One older clash was settled: `deploy-and-mcp.md` sent all changes through migrations and CI, while `migrations-and-testing.md` banned MCP writes on production only; both now say agents read live data through MCP and change it only through CI-applied migrations.
Single source: each vendor difference lives once, in the skill's `official-differences.md`; route rows keep a short "ours:" line and link it. The Biome pin comes from `tool_setup` (2.6.10) with `.agents/biome.json`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] The sync rebuilds the folder exactly from the recorded commit (red: collection error, module missing; green: 6 passed) → `tests/test_official_skills.py::test_sync_rebuilds_the_folder_exactly_from_the_recorded_commit`
- [x] `--bump` moves the recorded commit to the upstream head → `tests/test_official_skills.py::test_bump_moves_the_recorded_commit_to_the_upstream_head`
- [x] An oversized reference splits at headings the same way every time; one section over the limit stops the sync; a `## ` line inside a fence is not a cut point → `tests/test_official_skills.py::test_an_oversized_reference_splits_at_headings_the_same_way_every_time` + `tests/test_official_skills.py::test_one_section_over_the_limit_stops_the_sync`
- [x] A linked skill syncs in its own repository, not here → `tests/test_official_skills.py::test_a_linked_skill_syncs_in_its_own_repository`
- [x] Each embedded folder records its source and license, and holds no nested `SKILL.md`; the Supabase embed holds `supabase` and `supabase-postgres-best-practices` → `tests/test_official_skills.py::test_each_embedded_folder_records_its_source_and_license`
- [x] Each official row names its folder and the differences ours keeps: the route table names each embedded folder, and each row holds "; ours: " and no "wins on conflict" (red: 1 failed; green: 7 passed) → `tests/test_official_skills.py::test_each_official_row_names_its_folder_and_the_differences_ours_keeps`
- [x] The Appwrite embed holds 11 guides and no `appwrite-review-*` skill: 10 SDK guides and the CLI guide → N/A — the Appwrite embed lives in the `appwrite-backend` repository and ships in its own PR; the builder counted the 11 guides there, and no test checks the exclusion
- [x] Every distributed skill link resolves, the route table's links included → `tests/test_skill_links.py::test_distributed_skill_links_resolve`
- [x] Always-loaded text keeps its size: skill descriptions unchanged; `supabase-backend` SKILL.md 4,104 bytes before and after; `appwrite-backend` SKILL.md 10,606 before, 10,570 after, under its existing cap → `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size`
- [x] Distributed skills fit the Codex skill limit: Codex cuts a reference at 36,000 bytes, and the largest embedded file is 26,063; the `appwrite-backend` SKILL.md was over the 8,000-byte cut before this change, and its submodule owns it → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` + `tests/test_skill_links.py::test_an_oversized_reference_fails_unless_a_submodule_owns_it`
- [x] Pins behind the cutoff fail with one step each, and pins at or past it pass; the gate lists each `SOURCE.json` under `references/official/` (#914 fix 4, built in the CI hygiene work) → `tests/test_source_pins.py::test_pins_behind_the_cutoff_fail_with_one_step_each_and_pins_at_or_past_it_pass`
- [x] The bump job moves a submodule pin (and of MCP entries, only the locked Marionette one), and runs each sync script after every pin of its skill → `tests/test_source_pins.py::test_the_bump_command_moves_a_submodule_pin_and_the_locked_marionette_entry_only`

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). The notes record no separate starting test run. Measured before the change: `supabase-backend` SKILL.md 4,104 bytes (the cap in `tests/test_look_craft.py`), `appwrite-backend` SKILL.md 10,606 bytes, already over the 8,000-byte Codex cut. The new test file failed first at collection (module missing).
Execution: one builder; the embed, sync script and tests first, then the route rows and the differences files. The skill repository got the same two commits in its own branch.

## Risks + recovery

- A later `--bump` changes vendor text with no fresh judgement; the differences tables need a review on each bump.
- A later Biome pin change can reformat vendor text and needs a resync.
- Recovery: revert the commits; the embedded folders are plain reference files.

Rule text checks before review: recorded once for all rule text of this branch in `features/agent-turns/PLAN.md` (Risks + recovery).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Focused set (official, skill links, look craft, Supabase setup, skill routing): 54 passed; with `tests/test_mcp_setup.py` added: 99 passed. Static gates pass after each commit's edits; Semgrep `p/python` on the new files 0 findings; gitleaks on the new files none. Through the link (a temporary root with Hard Eng's `biome.json` and the new skill repository tree as the submodule): Biome 2.6.10 shipped-format clean; link, script-call and frontmatter failures empty; Appwrite SKILL.md 10,570 bytes. Skill repository: `tool/sync_official.test.mjs` red "Cannot find module", then 4 pass; the routing and contract tests red 2, then 34 pass; Biome 2.6.9 clean; `tool/check_no_hard_eng.sh` clean. Biome changes inside code fences: Supabase none in 36 files; Appwrite only quotes, whitespace, trailing commas and semicolons in two TypeScript guides (normalised compare). A throwaway Postgres (supabase/postgres 17.12.0.002): the vendor REVOKE fails the policy; our GRANT returns only the member's row. Readers: 8 rounds on the differences and route text; rounds 7 and 8 had no safety or owner findings; the two word swaps of round 8 were not read again. Not checked: Codex nested `SKILL.md` discovery with the real tool (the rename is the safe default); whether `appwrite generate` and `--help` work with no session; server support for joins and aggregations on self-hosted Appwrite 2.0.0 to 2.6.2, and the Dart and Python SDK pins for them; whether Hard Eng's SQL replay accepts `supabase/schemas/`; the skill repository's own freshness job; the submodule bump in Hard Eng after the skill repository PR merges; judge cases; the Complete gate and the full suite (CI runs them).
E2E: N/A — skill text and a sync script, proved by focused tests and a real sync.
Real service: Passed — GitHub (upstream vendor skill repositories over git): a second real sync at the recorded commits left `git status` clean in both repositories (network run by hand). The upstream heads read on 2026-12-06 are the recorded commits.
AI calls: N/A — no AI or paid-media call.
Retro: The first wording ("this skill wins") read as "only these win" (Reader correction) → `tests/test_official_skills.py::test_each_official_row_names_its_folder_and_the_differences_ours_keeps` refuses "wins on conflict". Reader rounds 3 to 5 found vendor lines no row covered and claims no owner file backed → one owned `official-differences.md` per skill. A Biome override that turned formatting off for the vendor folder was rejected, since it would weaken a shipped gate.

Delivery target: Merge
Delivery: Pending — required remote proof.
