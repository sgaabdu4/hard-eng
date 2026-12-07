# Layout roles, clean hosted E2E data, complete test guides, and screens with no styling

Status: Complete

## Outcome + scope

Issue #909 part A, #910 and #911 are fixed on one branch. HE-UI-SOURCE knows fixed layout roles. It fails page-made boxes and page width limits outside `ui_library`, and copies of one painted box. DESIGN.md needs a `layout` group with `ui_paths`. A hosted E2E job needs a leftovers command and a cleanup step, and a helper tags each run's rows. The `client-report` build refuses a test guide step with no link, login or test card. Screens outside `ui_library` hold no styling; near-copy library parts fail; `UI-LIBRARY.md` gives each part a layer, and a lower layer may not import a higher one. Non-goals: the measured layout rules, wide and extra capture widths, the app-wide sweep and `disabled-no-reason` from #909; no edit of `ui_alignment.py`, `ui_measure.py`, `ui_shape.py`, `ui_spacing.py`, `browser.py`, `local_ui_proof.py` or `look*.py`.
Journeys: N/A — Hard Eng has no app screens; the change is static checks, a CLI helper and a skill script.

## Sources + coverage

Sources: issue #909 body and its two comments, read in full; issue #910 body, read in full; issue #911 body, read in full
Reviewer: A second reader read only the three issues and this plan. It found 13 source items with no row, 9 rows whose line did not fully prove the item, and 1 acceptance line that carried a plan limit. Repaired: rows for each acceptance bullet of the three issues, the old-code rule, the `ui.md` rule and the page-made box half; Proposal rows for the measured and capture acceptance of #909, journey removal, the Jaccard limit, the variant list, raw atom imports and the full-check time; acceptance words now name the six roles, "or country", "by default", counts per rule and no false hits. Declined: people and screens named only in the problem text (the person, a tester, staff, the console, the dashboard, the guide page), since they ask for no outcome; the seven problem findings, whose fixes are the Proposal rows of #909.
Deliverables: None

- #909 fix 1: wide capture at 1920 and a project's own widest screen: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 fix 2: a `layout` group in DESIGN.md with `content_max`, `list`, `detail` and `form`, required with `ui_paths`: In scope — A DESIGN.md `layout` group that is missing, partial or not valid fails
- #909 fix 3: the measured rules `stretched-content`, `narrow-on-wide`, `dead-scroll`, `no-way-back` and `detail-pattern`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 fix 4: app-wide drift through `browser sweep`, carried until pixels change: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 acceptance: a DESIGN.md with `ui_paths` and no `layout` group fails with the missing keys named: In scope — A DESIGN.md `layout` group that is missing, partial or not valid fails
- #909 comment 1 item 1: fixed layout roles in HE-UI-SOURCE, each defined once in `ui_library`: In scope — duplicate layout roles in the library fail
- #909 comment 1 item 2: no page-made boxes or page width limits outside `ui_library`: In scope — A page-made box or page width limit outside the library fails
- #909 comment 1 item 2: two boxes with the same painted look fail as copies: In scope — Duplicate painted box definitions anywhere fail as copies
- #909 comment 1 item 3: the `disabled-no-reason` measured rule: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 comment 2: measure every width from 320 to 3840 px, a project may add sizes but not remove these, save pictures only at 320, 768, 1280, 3840 and widths with a finding, and `look` reads only those: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 comment 2: `page-overflow`, `box-overflow`, and the wide rules at each width up to 3840: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 comment 2: `max_empty_share` in the DESIGN.md `layout` group: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 comment 2: extra widths reuse one open page; the measure time per width stays within noise: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 acceptance: fixture pages for each new measured rule fail and a near miss of each passes: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 acceptance: two list pages styled differently fail app-wide drift: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 acceptance: measure time within noise on the 1,244-element page, and sweep reuses unchanged captures: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #909 comment 2 acceptance: `page-overflow` at 320, `box-overflow` at 768, a page within `content_max` at 3840, and their near misses: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the join brief takes issue 909 part A only, and issue 909 stays open for its measured and capture parts
- #910 fix 1: each hosted E2E journey tags what it creates: In scope — The run tag helper writes a run tag and finds older tags
- #910 fix 1: each journey removes what it made at the end, also on failure: Proposal — Hard Eng gives the tag helper, the rule text and the leftovers check; each project's own journeys do the removal; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #910 fix 1: a check after the CI E2E job fails when tagged rows older than the run remain: In scope — The leftovers check fails with the table and count, and passes on zero
- #910 acceptance: a run that leaves a tagged row fails naming the table and count; a run that removes its rows passes: In scope — The leftovers check fails with the table and count, and passes on zero
- #910 fix 1: where removal is not possible, a test-only tenant that staff screens hide: In scope — The hosted E2E data rule is in the e2e skill reference
- #910 fix 2: a test guide step that says open, sign in or pay carries its link, login or test card, or a "Links and logins" entry: In scope — Guide steps without links, logins or test cards are refused
- #910 acceptance: a guide step to open a page with no link fails; with the link or a table entry it passes: In scope — Guide steps with inline details, or a "Links and logins" table, and near misses pass
- #910 fix 2: secrets come from a local file at build time, never through chat: In scope — The client-report build reference says where the guide's secrets come from
- #911 fix 1: a screen holds no stylesheet, CSS module, utility class or `style` object (the `ui.md` rule that screens use only library parts): In scope — A screen with a CSS import, utility classes and a style prop fails three times
- #911 the rule holds for old apps: the full check judges the whole project, old lines included, with no waiver: In scope — The full check judges the whole project, old lines included
- #911 fix 2: two library parts with the same root and mostly the same styles fail as copies: In scope — Library near-copy parts fail, and a single part with a variant passes
- #911 acceptance: `PrimaryButton` and `Button` sharing most styles fail; one `Button` with a `variant` prop passes: In scope — Library near-copy parts fail, and a single part with a variant passes
- #911 fix 2: "mostly the same style set": Proposal — near-copy means the same root or role and a Jaccard score of 0.6 or more on 3 or more style tokens; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #911 fix 2: each part's variants are listed in `UI-LIBRARY.md`, derived by `ui-library --write` from typed props: In scope — The library index lists each part's variants from its typed props
- #911 fix 3: atomic layers in `UI-LIBRARY.md`; a lower layer importing a higher one fails; layout parts get a layer: In scope — A lower layer importing a higher one fails
- #911 acceptance: a fixture atom importing a molecule fails: In scope — A lower layer importing a higher one fails
- #911 fix 3: screens import templates and organisms, not raw atoms for layout: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR
- #911 fix 4: the same for Flutter and SwiftUI screens: In scope — Flutter and SwiftUI screen styling outside the library fails
- #911 acceptance: a Flutter screen with `Padding(` and `BoxDecoration(` outside the library fails: In scope — Flutter and SwiftUI screen styling outside the library fails
- #911 acceptance: read-only runs on scratch copies of installed web and Flutter apps report counts per rule, each hit judged: In scope — Read-only runs on 3 installed web projects and 2 installed Flutter projects, each hit judged
- #911 acceptance: quick-check time within noise: In scope — The quick check stays within noise; the full check UI step adds about 6 ms
- #911 acceptance: full-check time within noise: Proposal — the full check UI step adds about 6 ms on a 65-file fixture, in both rounds; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `.hooks/ui_library.py` (HE-UI-SOURCE roles and boxes), `.hooks/ui_tokens.py` (the DESIGN.md `layout` group), `.hooks/ui_whole.py` and `ui_findings_whole` (the full check UI step), `.hooks/ui_atomic.py` (#911, loaded lazily with `box_findings`), `.hooks/e2e_cleanup.py` (`e2e-tag`, `e2e-cleanup`, `e2e.leftovers` in `hard-eng.gates.json`), `e2e/references/hosted-data.md` (the hosted E2E data rule; the join moved it out of the e2e `SKILL.md` to keep that file under its size limit), `client-report/scripts/check_report.py` and `client-report/references/build.md` (guide completeness), `.agents/skills/he/templates/DESIGN.md`, `ux.md`, `ui.md` and `requirements.md`.
Same cause: N/A — new rules; HE-UI-SOURCE knew base elements and a few fixed roles but no layout role.
Single source: each layout role is defined once in `ui_library`; the box readers reuse the raw-value scanner's CSS, CSS module, Tailwind and inline-style readers; the allowed utility classes are the CSS classes defined in `ui_library`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] HE-UI-SOURCE knows the layout roles (`PageFrame`/`Page`, `Card`, `ListCard`, `FormCard`, `SplitView`/`SidePanel`, `DetailDialog`); duplicate layout roles in the library fail; compound sub-parts and distinct layout roles pass → `tests/test_ui_layout_roles.py::test_duplicate_layout_roles_in_library_fail` + `tests/test_ui_layout_roles.py::test_compound_subparts_and_distinct_layout_roles_pass`
- [x] A page-made box or page width limit outside the library fails with "make it a library part", in CSS, Tailwind and inline styles → `tests/test_ui_layout_roles.py::test_page_made_css_box_and_page_width_limit_outside_library_fail` + `tests/test_ui_layout_roles.py::test_page_made_tailwind_box_and_width_limit_outside_library_fail` + `tests/test_ui_layout_roles.py::test_page_made_inline_style_box_and_width_limit_outside_library_fail`
- [x] Duplicate painted box definitions anywhere fail as copies; non-box styles and distinct library boxes pass → `tests/test_ui_layout_roles.py::test_duplicate_painted_box_definitions_anywhere_fail_as_copies` + `tests/test_ui_layout_roles.py::test_non_box_styles_and_distinct_library_boxes_pass`
- [x] A DESIGN.md `layout` group that is missing, partial or not valid fails; valid variants and a project with no `ui_paths` pass; the template names the group → `tests/test_ui_layout_roles.py::test_design_md_layout_group_missing_or_partial_or_invalid_fails` + `tests/test_ui_layout_roles.py::test_design_md_layout_group_valid_variants_and_no_ui_paths_pass` + `tests/test_ui_layout_roles.py::test_design_template_names_layout_group`
- [x] The run tag helper writes a run tag and finds older tags → `tests/test_e2e_cleanup.py::test_run_tag_and_older_tag_helper`
- [x] The leftovers check fails with the table and count, and passes on zero (#910 acceptance) → `tests/test_e2e_cleanup.py::test_leftovers_check_fails_with_table_and_count_and_passes_on_zero`
- [x] A hosted E2E job without a leftovers command or cleanup step fails; with both, or a local E2E job, it passes → `tests/test_e2e_cleanup.py::test_hosted_e2e_job_without_leftovers_config_or_step_fails` + `tests/test_e2e_cleanup.py::test_hosted_e2e_job_with_leftovers_and_cleanup_step_and_local_e2e_pass`
- [x] The hosted E2E data rule is in the e2e skill reference: tag, remove also on failure, and use a test-only tenant or country that staff screens hide by default where removal is not possible → N/A — rule text; Reader result in Verification
- [x] Guide steps without links, logins or test cards are refused (#910 acceptance) → `tests/test_client_report.py::test_guide_steps_without_links_logins_or_test_cards_are_refused`
- [x] Guide steps with inline details, or a "Links and logins" table, and near misses pass → `tests/test_client_report.py::test_guide_steps_with_inline_details_or_links_and_logins_table_and_near_misses_pass`
- [x] The client-report build reference says where the guide's secrets come from: a local file at build time, never chat → N/A — rule text in `client-report/references/build.md`; Reader result in Verification
- [x] A screen with a CSS import, utility classes and a style prop fails three times (#911 acceptance); the same screen built only from library parts passes → `tests/test_ui_atomic.py::test_screen_with_css_import_utility_classes_and_style_prop_fails_three_times` + `tests/test_ui_atomic.py::test_screen_built_only_from_library_parts_and_exposed_layout_classes_passes`
- [x] Library near-copy parts fail, and a single part with a variant passes (same root or role, Jaccard 0.6 or more on 3 or more style tokens) → `tests/test_ui_atomic.py::test_library_near_copy_parts_fail_and_single_part_with_variant_passes`
- [x] A lower layer importing a higher one fails; a higher layer importing a lower one passes; the library index gives each part a layer, layout roles included → `tests/test_ui_atomic.py::test_atomic_layer_lower_importing_higher_fails_and_higher_importing_lower_passes` + `tests/test_ui_atomic.py::test_ui_library_index_assigns_atomic_layers_including_layout_roles`
- [x] The library index lists each part's variants from its typed props: `ui-library --write` reads union props and `cva` variant maps, lists nothing for a plain string prop, and a changed type updates the list and keeps the use line → `tests/test_ui_atomic.py::test_ui_library_write_lists_variants_from_typed_props_only`
- [x] Flutter and SwiftUI screen styling outside the library fails; library widgets pass → `tests/test_ui_atomic.py::test_flutter_and_swiftui_screen_styling_outside_library_fails_and_library_passes`
- [x] The full check judges the whole project, old lines included, with no waiver → N/A — the read-only runs below counted hits in old code of each project
- [x] Read-only runs on 3 installed web projects and 2 installed Flutter projects, each hit judged, counts per rule, no false hits after 2 false-positive kinds were fixed → N/A — real-project runs outside the suite; counts in Verification
- [x] The quick check stays within noise; the full check UI step adds about 6 ms → N/A — a timing, not a test; measured in Verification

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). The notes record no separate starting run. Every focused suite failed first on the base code, then passed. Timing ran base against head with `exit=0` on both.
Execution: one builder; one commit each for #909 part A, #910 and #911.

## Risks + recovery

- Installed projects get real findings on their next update. Web projects have 9 to 22 page-made boxes and no `layout` group. Two Flutter projects have 94 and 596 direct styling hits. They fix these when next worked on.
- Recovery: revert the commits.

Rule text checks before review: recorded once for all rule text of this branch in `features/agent-turns/PLAN.md` (Risks + recovery).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Focused suites, all red first, then green: `tests/test_ui_layout_roles.py` 10 passed, `tests/test_ui_atomic.py` 6, `tests/test_e2e_cleanup.py` 4, `tests/test_client_report.py` 21, `tests/test_ui_design_scale.py` 9, `tests/test_ui_library_refusals.py` 5, `tests/test_ui_text_rows.py` 7, `tests/test_ui_single_source.py` 75, `tests/test_skill_links.py` 14; total 151 passed in 13.96 s. Static gates 16 of 16 pass; hot-paths 0; Semgrep performance rules on the 10 changed hook files: 12 rules, 0 findings. Touched files all under 635 lines. Hook timing, base against head, 30 runs x 2 rounds, compiled: Stop 77.02 / 73.99 ms and 101.24 / 89.87 ms; quick check 14,051.53 / 13,676.51 ms and 11,772.96 / 11,642.62 ms; full check UI step on a 65-file fixture 178.70 / 184.77 ms (+6.07) and 194.33 / 199.98 ms (+5.65); PR hook 61.10 / 60.51 ms and 65.73 / 66.59 ms; UI import and `token_findings` 89.97 / 88.52 ms and 93.87 / 90.01 ms. Real projects, read-only scratch copies, after fixing 2 false-positive kinds (prose `max-width` on text tags and `ch`, and sibling JSX elements in one file): part A web project 1: 9 page-made boxes, 3 page width limits, 3 duplicate box groups, 1 missing `layout` group; web project 2: 10, 1, 0, 1; web project 3: 22, 1, 1, 1; all judged real. Part C web project 1: 7 screen CSS imports, 1 style prop; web project 2: 2 CSS imports; web project 3: 3 CSS imports, 39 utility-class hits, 4 style props; Flutter project 1: 94 direct styling hits (78 outside its widget folder); Flutter project 2: 596 (no `ui_library` yet); 0 near-copies and 0 layer imports; all judged real. Readers (fresh reviewer on every changed prose block): part A round 1 no quotes; part B 4 rounds, then no quotes; part C 5 rounds, then no quotes. Not checked: the full suite locally (CI runs it), `challenge`, `look`, `tests/agent_checks.py --judge`, push, PR and merge.
E2E: N/A — static check, helper and script behavior, proved by focused tests.
Real service: N/A — Hard Eng calls no outside service here: the leftovers check runs the project's own command, and the guide check reads generated HTML.
AI calls: N/A — no AI or paid-media call.
Retro: Two false-positive kinds on real projects (prose `max-width`, sibling JSX elements) → the near-miss rows in `tests/test_ui_layout_roles.py::test_non_box_styles_and_distinct_library_boxes_pass`. Static gates flagged complexity, dead code and duplicates in part C → fixed in the part C commit. Hook timing needed the new modules loaded lazily → `ui_atomic` and `e2e_cleanup` load only on use.

Delivery target: Merge
Delivery: Pending — required remote proof.
