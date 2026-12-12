# Modern Web Guidance: Chrome's guides ship as a pinned official reference, and agents read the matching local guide before they build a web UI feature

Status: Draft

## Outcome + scope

Every installed project gets Chrome's Modern Web Guidance as local files under the e2e skill, pinned to one upstream commit and rebuilt by `official_skills.py`; the web resilience reference and the UX planning reference tell agents to read the feature's local guide first, with no network and no `npx` tool (#1203). Non-goals: turning single guides into checks (#1201, #1202 own that), a guide index or search tool, stack gating of the folder, any hook change.
Journeys: N/A — no user-facing journey; the change is skill reference text and an embedded vendor folder.

## Sources + coverage

Sources: issue #1203, read in full; the coordinator's builder brief for #1203 in this session, read in full; the coordinator's common builder brief of 2026-12-12, read in full; GoogleChrome/modern-web-guidance at 583b65a74 (`skills/modern-web-guidance/SKILL.md`, the guide folder layout, `LICENSE`, `.codex-plugin/plugin.json`), read in full; GoogleChrome/modern-web-guidance-src at 82b84eb46 (`README.md` head, `AGENTS.md`, `guides/README.md`, the guide folder layout, the macro forms in `guide.md` files), read in part: the remaining source repository files (evaluation harness, demos, targets) are build inputs that ship to no agent, excluded by the coordinator — Authority: "embed only what the upstream layout needs" (builder brief for #1203, this session)
Reviewer: Pending — the coordinator starts the second reader at the plan's first commit.
Deliverables: None

- #1203 Change 1, embed as an official reference pinned to an upstream commit, rebuilt by `official_skills.py`: In scope — `official_skills.py` rebuilds `e2e/references/official/modern-web-guidance` from the commit in its `SOURCE.json`
- #1203 Change 1, under the web owner skill with no always-loaded skill description: In scope — Always-loaded text keeps its size
- #1203 Change 2, read the matching local guide before building a web UI feature, no network, no unpinned tool: In scope — The web resilience and UX planning references tell agents to read the feature's local guide first, and no embedded guide names `npx`
- #1203 Change 3, guides whose rules code can decide become checks: Later — coordinator, builder brief for #1203 ("Builders on #1201 (loading states) and #1202 (drags) turn single guides into checks; you only ship the guidance")
- #1203 Change 4, the daily tool update moves the pinned commit: In scope — The source freshness check lists the new pin with the `official_skills.py` repair, as for the Supabase pins
- Brief, pin a commit of `modern-web-guidance-src`: Proposal — pin the published `GoogleChrome/modern-web-guidance` instead: the source repository's guides hold unexpanded `{{ BASELINE_STATUS(...) }}`, `{{ FEATURE_FALLBACKS(...) }}` and `{{ GUIDE_REF(...) }}` macros, so the browser support and fallback text would ship broken; the published repository holds the built guides under the same Apache-2.0 license; yes — coordinator, Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Brief, keep the embedded size sane: In scope — The folder holds only the built guides and the license
- Brief, check the skill size limits: In scope — Every embedded guide is at most 36,000 bytes
- Brief, measure the always-loaded text before and after: In scope — Always-loaded text keeps its size
- Brief, skill text checks (path search in tests/, skill links, biome): In scope — Every test that names an edited file passes, with the skill link test and biome on `.agents/skills`

## Repository context

Owners: `official_skills.py` (sync, layout, split); `.agents/skills/e2e/references/web-resilience.md` (web platform APIs and browser floor; `codebase-design/references/ui.md` routes there); `.agents/skills/he-plan/references/ux.md` (planning for existing UI, the path a feature in an existing app takes before build); `.hooks/source_pins.py` (official pins join the git source freshness check by path); `tests/test_official_skills.py`.
Same cause: the split fault (a same-page link to a section moved to another part) can occur in every split official guide; the fix is in `split`, the one place that cuts guides; the two Supabase folders rebuild unchanged. The `npx` lookups and `{ #id }` heading ids are handled in `sync` for every official folder, not per guide.
Single source: the read-first rule lives in `web-resilience.md` (section Modern Web Guidance); `ux.md` and `ui.md` link to it and hold no copy. The pinned commit lives only in `SOURCE.json`. Searched `.agents/skills` for `developer.chrome.com/docs/modern-web-guidance`: the one link in `web-resilience.md` is replaced.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief for #1203 in this session: build #1203 on `fix/modern-web-guidance` from `origin/develop`, open one PR into develop, do not merge or watch.

Decision: the folder lives under the e2e skill, which `web-resilience.md` belongs to; e2e and codebase-design both install in every project, so neither adds a stack gate; the folder adds about 2.5 MB to each installed project, and nothing loads it until an agent reads a guide.
Decision: `SOURCE.json` takes the path `skills/modern-web-guidance/guides`, so the upstream `SKILL.md` and its `npx -y modern-web-guidance@latest` steps never ship.
Decision: `sync` turns each upstream lookup "(via `npx … retrieve "<id>"`)" into a relative link to the embedded guide and stops on an id with no local guide, so a bump that adds a guide reference fails loudly; it strips `{ #id }` and `{: #id }` heading ids, which GitHub ignores, and points their links at the heading's own slug.
Decision: `security/client-side-encryption.md` stays out through `drop` in `SOURCE.json`: Gitleaks `generic-api-key` matches the algorithm name `'MLKEM768-X25519'` beside `encapsulateKey` on two lines, and every installed project runs Gitleaks over its tracked files; vendor text cannot change and an ignore entry would be needed in each project. `digital-signatures.md` keeps its bare mention of that guide with no link.
Decision: he-build gets no link: its `SKILL.md` is at its size limit (`tests/test_look_craft.py` ALWAYS_LOADED), and a builder follows a plan whose UX step (`ux.md`) already reads the guide; E2E and `ui.md` reach the same section.
Decision: no guide index: folder and file names are the upstream guide ids, and the text gives a `grep -ril` search over the folder.

## Acceptance + steps

- [x] `official_skills.py` rebuilds `e2e/references/official/modern-web-guidance` from the commit in its `SOURCE.json` → `tests/test_official_skills.py::test_each_embedded_folder_records_its_source_and_license` passes, and a second `python3 official_skills.py` run changes no file
- [x] Logic: A same-page link follows the section that the size split moved → `tests/test_official_skills.py::test_a_link_to_a_section_that_the_split_moved_follows_it` passes
- [x] Logic: Each upstream guide lookup becomes a local link, a dropped guide loses its lookup, heading ids become slugs → `tests/test_official_skills.py::test_sync_points_guide_lookups_and_heading_ids_at_local_files` passes
- [x] Logic: A lookup of a guide that upstream lacks stops the sync → `tests/test_official_skills.py::test_a_lookup_of_a_guide_that_upstream_lacks_stops_the_sync` passes
- [ ] The web resilience and UX planning references tell agents to read the feature's local guide first, and no embedded guide names `npx` → `tests/test_official_skills.py::test_each_embedded_folder_records_its_source_and_license` passes; one Claude and one Codex `tests/agent_checks.py --judge` case on a drag-to-reorder task in an existing web app name `ui-behaviors/drag-and-drop.md`
- [x] The folder holds only the built guides and the license → 214 guides + `LICENSE` + `SOURCE.json`, no `SKILL.md`, no demos or tests
- [x] Every embedded guide is at most 36,000 bytes → `tests/test_skill_links.py` passes
- [x] Always-loaded text keeps its size → `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` passes; `AGENTS.md` + every `SKILL.md` = 71,940 bytes on `origin/develop` and on this branch
- [x] The source freshness check lists the new pin with the `official_skills.py` repair, as for the Supabase pins → `source_pins.pins` lists `GoogleChrome/modern-web-guidance` at 583b65a74 and `sync_script` returns `python3 official_skills.py`
- [ ] Every test that names an edited file passes, with the skill link test and biome on `.agents/skills` → the focused run of every test that names `web-resilience.md` or `ux.md`, `tests/test_skill_links.py`, `tests/test_official_skills.py` and `biome ci .agents/skills` pass
- [ ] A fresh web project with this branch installed passes its full check → `setup.py --new vite` on a scratch project, then `check` there passes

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
