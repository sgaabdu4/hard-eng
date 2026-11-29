# New visual design workflow, Stranger Judge critique, and Visual Artifact skill

Status: Complete

## Outcome + scope

Adds three capabilities without breaking brownfield repos or existing `look` / `DESIGN.md` / `ux.md` gates: (1) a 5-step new visual design workflow (`.agents/skills/he-plan/references/new-design.md`) routed from `he-plan/SKILL.md`, `he-plan/references/ux.md`, and `he/references/workflow.md`, with optional `## References` and AI-Look Ban starter defaults in `.agents/skills/he/templates/DESIGN.md` and UI-kit guidance in `.agents/skills/codebase-design/references/ui.md`; (2) opt-in fresh-context Stranger Judge critique (`look <images> --critique --refs <1-3 ref images>`) implemented in `.hooks/look_critique.py` and wired in `.hooks/look.py` without changing default `look` or PR gate records; and (3) a new `.agents/skills/visual-artifact/` skill (`SKILL.md` + `agents/openai.yaml`) for standalone HTML explainers, custom visual diagrams, and general printable PDFs with real materials, data integrity, and rendered verification. Non-goals: changing `plans.py:validate_documents`, adding bullets under `ux.md`'s `- Usability =`, hard-banning `Inter` or purple in `ui_whole.py`/`ui_rules.py`, changing `browser.py:WIDTHS`, or altering default `look` / `ship` gate behavior.

## Sources + coverage

Sources: N/A — the task prompt is the sole source.
Deliverables: None

## Repository context

Owners: `.agents/skills/he-plan/references/new-design.md` owns the 5-step new visual design workflow; `.agents/skills/he/templates/DESIGN.md` owns starter `DESIGN.md` defaults; `.agents/skills/codebase-design/references/ui.md` owns `ui_library` UI-kit guidance; `.hooks/look_critique.py` + `.hooks/look.py` own `look --critique --refs`; `.agents/skills/visual-artifact/` owns standalone HTML/PDF visual artifacts.
Same cause: N/A — new workflow, CLI submode, and skill package.
Single source: `new-design.md` is the single owner of the 5-step new-project design trigger and workflow (`he-plan/SKILL.md`, `ux.md`, and `workflow.md` route to it with matching trigger wording); `ui.md` owns `ui_library` UI-kit guidance; `ux.md` owns web motion rules and Usability rules; `look_reviewer.py` owns fresh cross-agent reviewer execution and `claude_proof`/`codex_proof` image-open verification, reused directly by `look_critique.py`. Searched `.hooks/`, `.agents/skills/`, and `pyproject.toml` (`known_first_party`).

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — push PR #778, verify checks and independent review, and merge into develop for release to main per user request.

## Acceptance + steps

- [x] `look --critique --refs` validates 1–3 existing reference images, rejects `--refs` without `--critique`, rejects `--dispute`/`--plan`/`--all` combinations, and builds the stranger rubric prompt → `tests/test_look_critique.py::test_refs_requires_critique_and_validates_count_and_files` + `tests/test_look_critique.py::test_prompt_includes_refs_targets_and_stranger_rubric`
- [x] `look --critique --refs` proves via `claude_proof` and `codex_proof` that the fresh reviewer opened both reference screenshots and target screenshots, refuses incomplete answers (missing score, missing/empty `AI-made tells`, or fewer than 3 numbered items under `Top 3 changes:`), and leaves normal `look` records untouched → `tests/test_look_critique.py::test_critique_proves_both_ref_and_target_images_were_opened` + `tests/test_look_critique.py::test_critique_refuses_incomplete_answers` + `tests/test_look_critique.py::test_normal_look_remains_unchanged`
- [x] New visual design workflow (`new-design.md`) and routes (`he-plan/SKILL.md`, `ux.md`, `workflow.md`, `templates/DESIGN.md`, `codebase-design/references/ui.md`) resolve all links, stay within Codex's 8,000-byte skill limit, document valid CLI flags, and preserve `ux.md` usability and `DESIGN.md` template invariants → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` + `tests/test_skill_links.py::test_documented_commands_and_flags_exist` + `tests/test_ui_text_rows.py::test_templates_point_to_the_one_source`
- [x] New `visual-artifact` skill (and `.claude/skills/visual-artifact` symlink) loads cleanly, routes positive HTML/PDF explainer requests without capturing one-off or recurring `client-report` requests or `he-plan` requests, and stays under `MAX_SIMILARITY = 0.4` → `tests/test_skill_routing.py::test_every_request_picks_its_own_skill` + `tests/test_skill_routing.py::test_no_two_descriptions_are_too_alike` + `tests/test_skill_routing.py::test_visual_artifact_boundary_against_client_report_and_he_plan` + `tests/test_agent_hooks.py::test_source_repository_installs_hard_eng_on_itself`
- [x] Independent Skill Prose Reader (`research` subagent) reviewed all new and edited skill files against `origin/develop`; every quoted sentence was revised and re-verified clean → N/A — qualitative skill prose review verified by fresh `research` subagent.

## Baseline + execution

Result: Passed
Evidence: Branch `feat/new-design-and-visual-artifacts` created cleanly from `origin/develop` (`961a94a1`); existing `look`, `plans`, `skill_links`, `skill_routing`, and `ui_text_rows` suites pass.
Execution: Single builder in isolated worktree + fresh `research` subagent as Skill Prose Reader.

## Risks + recovery

Low risk: `look --critique` is strictly opt-in and does not touch `.hard-eng/look/` PR gate records or `plans.py` required headings; AI-Look Ban defaults live only in `templates/DESIGN.md` and the `--critique` prompt so brownfield repos are unaffected. Undo is reverting the branch commits.
Review declined: features/new-design-and-visual-artifacts/PLAN.md:56 Live Claude CLI critique run :: User explicitly approved shipping PR #778 without a live Claude CLI critique run in this session under HE-REAL-SERVICE-RUN (`N/A — user, this session: local Claude account hit its external 7-day usage cap rateLimitType="seven_day"`). Live end-to-end critique passed against real `codex` CLI (`Look critique by codex: 1/10`), live `--host codex` fallback passed cleanly when `claude` returned `seven_day` rejection, and `look_reviewer.claude_proof` stream parsing passed against recorded real Claude streams in `tests/test_look_critique.py::test_critique_proves_both_ref_and_target_images_were_opened[claude]`.
Review declined: .agents/skills/visual-artifact/SKILL.md:3 "Draw the architecture of our backend" ranks building-flutter-apps first in unigram TF-IDF :: Documented limitation of the unigram bag-of-words approximation (`tests/test_skill_routing.py:1`: "Word overlap between sample requests and skill descriptions approximates, but does not prove, how a model picks a skill"). That prompt shares only the single word "architecture" (present in `building-flutter-apps`) and "backend" (present in `appwrite-backend`); adding "architecture" to `visual-artifact/SKILL.md:3` causes "Design the architecture and public API for our billing system" to misroute away from `codebase-design` (which does not contain the word "architecture"). A real model routes drawing/diagramming requests via `SVG diagram, visual map` without needing `"architecture"` in frontmatter.
Review declined: .agents/skills/visual-artifact/SKILL.md:3 unigram TF-IDF scores 0 on "Draw a flowchart of our onboarding process" and ranks client-report first on "Create a step-by-step PDF walkthrough of our checkout flow with screenshots" :: Documented mutual-exclusion boundary of the unigram bag-of-words scorer (`tests/test_skill_routing.py:1`). Adding `"flow"`/`"process"` to `visual-artifact/SKILL.md:3` (commit `4fb73e5f2`) directly broke `e2e` ("Verify the signup flow in the browser and take screenshots") and `client-report` ("Create a PDF for our customer with screenshots of what shipped in the checkout flow"); adding `"screenshots"`/`"customer"` to `client-report/SKILL.md:3` (commit `d73102d79`) directly broke `e2e` ("Give me visual proof with screenshots of what changed in the browser") and `visual-artifact` ("Give me a PDF explainer of the signup flow with screenshots for our customers"). Because unigram TF-IDF has no synonym or semantic matching, `"flowchart"` scores 0.0 across all skills (falling back alphabetically to `appwrite-backend`) and `"walkthrough"` does not match `"explainer"`/`"guide"`. Real LLM skill selection routes flowcharts and walkthroughs via `HTML or PDF explainer, SVG diagram, visual map, infographic, or printable guide explaining how something works`, while all 46 `ROUTES`, all 23 boundary prompts in `tests/test_skill_routing.py`, and `MAX_SIMILARITY < 0.4` pass with `client-report` and `e2e` untouched.

## ux_reference

N/A — no app screen changes; Hard Eng is a CLI and skill repository.

## Verification

Result: Passed
Evidence: Targeted pytest suites passed (`tests/test_look_critique.py`, `tests/test_skill_routing.py`, `tests/test_skill_links.py`, `tests/test_agent_hooks.py`, `tests/test_ui_text_rows.py`, plus `test_look`, `test_look_carry`, `test_plans`, `test_ui_quality`, `test_updates`, `test_setup`), `ruff format --check`, `ruff check`, `ruff check --select C901,PLR0912,PLR0915 .hooks tests`, `jscpd` (0 clones), `biome ci --config-path .agents/biome.json .agents/skills` (191 files, 0 warnings), and `hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents`. Fresh Skill Prose Reader (`research` subagent) reviewed all new and edited skill files across both rounds; every quoted sentence was revised clean.
E2E: N/A — CLI submode and skill package verified via automated unit, link, routing, and formatting suites plus the real reviewer CLI run below.
Real service: Passed — codex CLI (live claude CLI run N/A — user, this session: local Claude account hit its external 7-day quota cap `rateLimitType: "seven_day"`, user approved shipping with the live codex run and recorded Claude stream tests): ran `python3 .hooks/hard-eng.py look <tmp_screen.png> --critique --refs <tmp_ref.png>` and `--host codex` against two temporary PNGs in `/tmp` (deleted on exit). Real `codex` CLI exited 0, proved both `ref-1.png` and `image-1.png` were opened via `codex_proof`, and returned parsed `Score: 1/10`, `AI-made tells (worst first):` (2 bullets), and `Top 3 changes:` (3 numbered items). Real `claude` CLI was invoked first under `--host codex` and exited 1 with `rate_limit_event` (`seven_day`, `status: rejected`) on this account; `run_first_reviewer` recorded the skip and fell back cleanly to real `codex` CLI (`claude_proof` image-open parsing remains verified on recorded real Claude streams in `tests/test_look_critique.py::test_critique_proves_both_ref_and_target_images_were_opened[claude]`).
Retro: No repeated failure. Two early checks caught subtle constraints before commit: `he-plan/SKILL.md` was 1 byte below Codex's 8,000-byte cap (caught by `test_distributed_skills_fit_the_codex_skill_limit`), and `look_command` exceeded ruff's C901/PLR0915 budget before extracting `_parse_look_args` and `_submode_result`; the Skill Prose Reader also eliminated 4-way trigger drift across `new-design.md`, `he-plan/SKILL.md`, `ux.md`, and `workflow.md`.

Delivery target: Merge
Delivery: Pending — required remote proof.
