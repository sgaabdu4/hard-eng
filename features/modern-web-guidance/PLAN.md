# Modern Web Guidance: Chrome's guides ship as a pinned official reference, and agents read the matching local guide before they build a web UI feature

Status: Ready

## Outcome + scope

Every installed project gets Chrome's Modern Web Guidance as local files under the e2e skill, pinned to one upstream commit and rebuilt by `official_skills.py`; the web resilience reference and the UX planning reference tell agents to read the feature's local guide first, with no network and no `npx` tool (#1203). Non-goals: turning single guides into checks (#1201, #1202 own that), a guide index or search tool, stack gating of the folder, any hook change.
Journeys: N/A — no user-facing journey; the change is skill reference text and an embedded vendor folder.

## Sources + coverage

Sources: issue #1203, read in full; the coordinator's builder brief for #1203 in this session, read in full; the coordinator's common builder brief of 2026-12-12, read in full; GoogleChrome/modern-web-guidance at 583b65a74 (`skills/modern-web-guidance/SKILL.md`, the guide folder layout, `LICENSE`, `.codex-plugin/plugin.json`), read in full; GoogleChrome/modern-web-guidance-src at 82b84eb46 (`README.md` head, `AGENTS.md`, `guides/README.md`, the guide folder layout, the macro forms in `guide.md` files), read in part: the remaining source repository files (evaluation harness, demos, targets) are build inputs that ship to no agent, excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Reviewer: a fresh Opus reader (sources and plan only, 2026-12-12) found 9 gaps, each repaired: the index row is a Proposal with the published README's guide list named as the index it declines; Change 3's candidate list is a PR row; the daily task row is split into the in-repo freshness path and a Later row for the scheduled task prompt; the size row names non-web projects; the Proposal row names the issue too; an owner-skill row; the build-without-plan path is a Decision; the fresh-project line checks the folder; the drop has its own row, and the upstream framework line now ships in `web-resilience.md`.
Deliverables: None

- #1203 Change 1, embed as an official reference pinned to an upstream commit, rebuilt by `official_skills.py`: In scope — `official_skills.py` rebuilds `e2e/references/official/modern-web-guidance` from the commit in its `SOURCE.json`
- #1203 Change 1, under the web owner skill with no always-loaded skill description: In scope — Always-loaded text keeps its size
- #1203 Change 2, read the matching local guide before building a web UI feature, no network, no unpinned tool: In scope — The web resilience and UX planning references tell agents to read the feature's local guide first, and no embedded guide names `npx`
- #1203 Change 2, search the local guide index by the feature: Proposal — no separate index: the guide file names are the upstream guide ids, step 1 lists the folder and step 2 searches it; the published `README.md` guide list and the `description:` lines of the source repository stay out, as neither ships in the guide folder; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1203 Change 3, guides whose rules code can decide become checks: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the builder briefs of #1201 and #1202 own those checks
- #1203 Change 3, list the next candidates in the PR: In scope — The PR body lists the next guides whose rules code can decide
- #1203 Change 4, the daily tool update moves the pinned commit: In scope — The source freshness check lists the new pin with the `official_skills.py` repair, as for the Supabase pins
- #1203 Change 4, the daily scheduled task moves official pins: Later — user, this builder's report to the coordinator, 2026-12-12: the T3 task "Daily Hard Eng tool version update" reads only the Tool pins workflow, which covers no official pin; its prompt lives outside this repository
- Brief, pick the owner skill that web UI work already loads: In scope — The web resilience and UX planning references tell agents to read the feature's local guide first, and no embedded guide names `npx`
- Brief, every web project: Proposal — the folder ships in every project, web or not, about 2.5 MB each, as e2e installs everywhere and no stack gate exists for one folder; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Decision, leave out `security/client-side-encryption.md` (Gitleaks false match): In scope — Logic: Each upstream guide lookup becomes a local link, a dropped guide loses its lookup, heading ids become slugs
- #1203 Change 1 and brief, pin a commit of `GoogleChrome/modern-web-guidance-src`: Proposal — pin the published `GoogleChrome/modern-web-guidance` instead: the source repository's guides hold unexpanded `{{ BASELINE_STATUS(...) }}`, `{{ FEATURE_FALLBACKS(...) }}` and `{{ GUIDE_REF(...) }}` macros, so the browser support and fallback text would ship broken; the published repository holds the built guides under the same Apache-2.0 license; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief, keep the embedded size sane: In scope — The folder holds only the built guides and the license
- Brief, check the skill size limits: In scope — Every embedded guide is at most 36,000 bytes
- Brief, measure the always-loaded text before and after: In scope — Always-loaded text keeps its size
- Brief, skill text checks (path search in tests/, skill links, biome): In scope — Every test that names an edited file passes, with the skill link test and biome on `.agents/skills`

## Repository context

Owners: `official_skills.py` (sync, layout, split); `.agents/skills/e2e/references/web-resilience.md` (web platform APIs and browser floor; `codebase-design/references/ui.md` routes there); `.agents/skills/he-plan/references/ux.md` (planning for existing UI, the path a feature in an existing app takes before build); `.hooks/source_pins.py` (official pins join the git source freshness check by path); `tests/test_official_skills.py`.
Same cause: the split fault (a same-page link to a section moved to another part) can occur in every split official guide; the fix is in `split`, the one place that cuts guides; the two Supabase folders rebuild unchanged. The `npx` lookups and `{ #id }` heading ids are handled in `sync` for every official folder, not per guide. Repeat failure in this checkout: the stop check refused plan lines three times (Proposal answers; the exclusion quote and Acceptance lines with no test name; a coordinator Later row with no standing quote); one cause, plan lines written before the plan check ran on them; each refused line is repaired, and the plan check now runs after each plan edit.
Single source: the read-first rule lives in `web-resilience.md` (section Modern Web Guidance); `ux.md` and `ui.md` link to it and hold no copy. The pinned commit lives only in `SOURCE.json`. Searched `.agents/skills` for `developer.chrome.com/docs/modern-web-guidance`: the one link in `web-resilience.md` is replaced.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief for #1203 in this session: build #1203 on `fix/modern-web-guidance` from `origin/develop`, open one PR into develop, do not merge or watch.

Decision: the folder lives under the e2e skill, which `web-resilience.md` belongs to; e2e and codebase-design both install in every project, so neither adds a stack gate; the folder adds about 2.5 MB to each installed project, and nothing loads it until an agent reads a guide.
Decision: `SOURCE.json` takes the path `skills/modern-web-guidance/guides`, so the upstream `SKILL.md` and its `npx -y modern-web-guidance@latest` steps never ship.
Decision: `sync` turns each upstream lookup "(via `npx … retrieve "<id>"`)" into a relative link to the embedded guide and stops on an id with no local guide, so a bump that adds a guide reference fails loudly; it strips `{ #id }` and `{: #id }` heading ids, which GitHub ignores, and points their links at the heading's own slug.
Decision: `security/client-side-encryption.md` stays out through `drop` in `SOURCE.json`: Gitleaks `generic-api-key` matches the algorithm name `'MLKEM768-X25519'` beside `encapsulateKey` on two lines, and every installed project runs Gitleaks over its tracked files; vendor text cannot change and an ignore entry would be needed in each project. `digital-signatures.md` keeps its bare mention of that guide with no link.
Decision: a Markdown file in a `references/official/<name>/` folder that holds a `SOURCE.json` is not an instruction file (`project_files.instruction_name`), so Hard Eng's prose check (HE-LEAN-RULE-FILES) skips upstream text that no edit can change (three guides hold two capital boosters on one line), here and in each installed project; every other check, Gitleaks and the link test included, still reads these files. A first try wrote exact-path `linguist-vendored` marks from `sync`; `hook_work.py` showed the session hook parsing each mark line (+3,670 calls), so it was reverted.
Decision: he-build gets no link: its `SKILL.md` is at its size limit (`tests/test_look_craft.py` ALWAYS_LOADED), and a builder follows a plan whose UX step (`ux.md`) already reads the guide; E2E and `ui.md` reach the same section.
Decision: no guide index: folder and file names are the upstream guide ids, and the text gives a `grep -ril` search over the folder.
Decision: a small web change built with no plan reaches the guide through the Context step of `he/references/workflow.md`, which every build reads, and through E2E and `ui.md`; he-build's `SKILL.md` gets no text.
Decision: `sync` writes `SOURCE.json` only after the folder rebuilds, so a failed bump keeps the old pin, and it ends each Markdown file with a notice that Hard Eng changed it (Apache-2.0 section 4(b)); the Supabase folders get the notice too.
Review declined: .hooks/project_files.py:535 tests/test_instruction_text.py:155 the `instruction_name` skip trusts any `SOURCE.json` beside a `references/official/<name>/` file :: `sync` deletes and rebuilds each such folder from the pinned commit, so a hand edit there is lost on the next sync; in an installed project the folder is a Hard Eng copy that the update replaces; every other check, Gitleaks and the link test included, still reads these files.
Review declined: .agents/skills/e2e/references/web-resilience.md:11 drop step 3, the area guides, from `web-resilience.md` :: the upstream `SKILL.md` asks agents to read the discipline guide (html, css, js, forms, accessibility, performance, security, privacy) beside the feature guide; the area guides hold the browser floor and fallback rules that the feature guides link to.
Review declined: .agents/skills/e2e/references/official/modern-web-guidance/ui-components/stack-drill-down-2.md:354 .agents/skills/e2e/references/official/modern-web-guidance/ui-components/stack-drill-down-2.md:391 .agents/skills/e2e/references/official/modern-web-guidance/security/quick-sign-ins.md:80 sample code in two guides mishandles a fragment link, the Back step after a deep link, and a slow request before the credential chooser :: vendor text at the pinned commit; any local edit is lost on the next sync, and the fix belongs upstream; the agent adapts the sample to the project, and the project's own gates check the code it writes.
Review declined: tests/agent_checks.py:565 a plan saved through `shutil.copyfile()` escapes `before_plan()` :: `before_plan` uses `WRITES`, the one write detector that every agent case shares; Claude writes plans with its edit tools and Codex with `apply_patch` or a shell redirect, all of which it matches; a Python copy write is outside that detector for every case, not only this one.

## Acceptance + steps

- [x] `official_skills.py` rebuilds `e2e/references/official/modern-web-guidance` from the commit in its `SOURCE.json` → `tests/test_official_skills.py::test_each_embedded_folder_records_its_source_and_license` passes, and a second `python3 official_skills.py` run changes no file
- [x] Logic: A same-page link follows the section that the size split moved → `tests/test_official_skills.py::test_a_link_to_a_section_that_the_split_moved_follows_it` passes
- [x] Logic: Each upstream guide lookup becomes a local link, a dropped guide loses its lookup, heading ids become slugs → `tests/test_official_skills.py::test_sync_points_guide_lookups_and_heading_ids_at_local_files` passes
- [x] Logic: A lookup of a guide that upstream lacks stops the sync → `tests/test_official_skills.py::test_a_lookup_of_a_guide_that_upstream_lacks_stops_the_sync` passes
- [x] The web resilience and UX planning references tell agents to read the feature's local guide first, and no embedded guide names `npx` → `tests/test_official_skills.py::test_each_embedded_folder_records_its_source_and_license` passes; `tests/agent_checks.py --case web-feature-reads-guide --judge` passes on Claude and on Codex (the agent reads `ui-behaviors/drag-and-drop.md` before its first plan write, and the plan names the drag): `--repeat 3` on Claude and on Codex: 3 of 3 PASS each, 2026-12-12; one earlier Claude run that read the guide after its first draft failed, so the pointer moved into the Grounding step of `ux.md`
- [x] The folder holds only the built guides and the license → `tests/test_official_skills.py::test_each_embedded_folder_records_its_source_and_license` passes: 214 guides + `LICENSE` + `SOURCE.json`, no `SKILL.md`, no demos or tests
- [x] Every embedded guide is at most 36,000 bytes → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` passes
- [x] Always-loaded text keeps its size → `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` passes; `AGENTS.md` + every `SKILL.md` = 71,940 bytes on `origin/develop` and on this branch
- [x] The source freshness check lists the new pin with the `official_skills.py` repair, as for the Supabase pins → `tests/test_source_pins.py::test_a_copy_that_the_root_sync_script_rebuilds_gets_that_script_as_its_repair` passes for the path form; on this branch `source_pins.pins` lists `GoogleChrome/modern-web-guidance` at 583b65a74 and `sync_script` returns `python3 official_skills.py`
- [x] Every test that names an edited file passes, with the skill link test and biome on `.agents/skills` → N/A — a set of runs, not one test: the focused run of every test that names `web-resilience.md` or `ux.md`, `tests/test_skill_links.py`, `tests/test_official_skills.py` and `biome ci .agents/skills` pass
- [x] A fresh web project with this branch installed holds the guide folder and passes its full check → N/A — a scratch install, not a repository test: `uv run python setup.py --new vite` on a scratch project, `PRODUCT.md` and `DESIGN.md` filled, then `python3 .hooks/hard-eng.py check` there passes: 15 PASS, exit 0, 2026-12-12
- [x] Logic: A bump whose rebuild fails keeps the old pin → `tests/test_official_skills.py::test_a_bump_whose_rebuild_fails_keeps_the_old_pin` passes
- [x] Logic: Each rebuilt Markdown file ends with the change notice → `tests/test_official_skills.py::test_sync_rebuilds_the_folder_exactly_from_the_recorded_commit` passes
- [x] Logic: The web guide case needs the guide read before the first plan write, and a plan that covers the drag → `tests/test_agent_doc_cases.py::test_a_web_feature_plan_needs_the_local_guide_read` passes
- [x] Logic: An official copy beside its `SOURCE.json` is not an instruction file → `tests/test_instruction_text.py::test_an_official_copy_that_the_sync_rebuilds_is_not_an_instruction_file` passes (it failed first)
- [ ] The PR body lists the next guides whose rules code can decide → N/A — PR text, not code: the PR body has a folded list of candidate guides

## Baseline + execution

Result: Passed
Evidence: `git switch -c fix/modern-web-guidance origin/develop` at 9ee369adf; `tests/test_skill_links.py tests/test_official_skills.py` before the embed: 21 passed (the 3 failures came only with the new folder).
Execution: one builder (this session) builds and verifies; each code-defect review runs through `challenge`.

## Risks + recovery

A bump can bring new vendor text that trips a project gate (Gitleaks) or a new guide lookup form; the sync stops on unknown lookups, the npx assertion fails on a new form, and the secrets gate fails the bump PR, so a bad bump does not merge. Recovery: add the file to `drop` with the reason in the PR.

## ux_reference

N/A — no visible change; skill reference text and embedded vendor guides only.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the proof is the sync tests, the link test and the agent judge cases.
Real service: N/A — no outside service is called at run time; the sync reads a public Git repository.
AI calls: N/A — no AI call in code.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
