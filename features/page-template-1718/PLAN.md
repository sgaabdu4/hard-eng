# Design system: each page uses a template (#1718, part 4, first point)

Status: Ready

## Outcome + scope

The full check names each page of a web app that uses no template of its library, and the template to use. A page that the reader cannot follow gives no finding. Non-goals: a setting, a waiver, a hook, a model, and each row marked Later.
Journeys: N/A — a local check reads source files. No screen or message flow.

## Sources + coverage

Sources: issue #1718 with its three comments, read in full; the coordinator's batch note, read in full; the shared builder rules of the coordinator, read in full; the coordinator's task message of 24 Dec 2026, read in full; the plan and the code of slice 2 on its own branch, read in full
Reviewer: N/A — the coordinator sends a second reader after the build.
Deliverables: None

- Part 4, "Each route root renders exactly one library part of the layer `template`, directly or through its layout.", the page with no template: In scope — A page that uses no template gives one finding that names the page and the template
- Task message, "Only where the project's library has a template layer with at least one part.": In scope — A library with no template that the page can use gives no finding
- Issue, the example `app/billing/page.tsx: the page uses no template. Use PageFrame.`: In scope — A page that uses no template gives one finding that names the page and the template
- Acceptance, "It passes after `PromoSpinner` is removed and `PageFrame` is used.": In scope — A page that uses a template, directly or through its layout, gives no finding
- Task message, "Decide in a closed table which files are route roots": In scope — A file that is no judged page gives no finding
- Task message, "When the reader cannot tell, there is no finding": In scope — A page that the reader cannot follow gives no finding
- Task message, "Old gaps must be recordable debt (HE-DEBT-SHRINK-ONLY)" and "new pages are refused": In scope — A recorded page passes and a new page fails
- Builder rules, "count what it would report on this repository and on its two skill submodules": In scope — The count on this repository and its two submodules is in Verification
- Issue, "The same project gives the same findings with Claude, Codex and Antigravity.": In scope — The rule reads files only, and no agent name
- A count of the new rule on installed private projects: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: this machine holds none of them. The coordinator owns that count before the release.
- Part 4, "exactly one", the page with two templates: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: a page frame that holds a list with a side panel is two parts of the layer `template`, and one inside the other is right. Two that show in turn, one for loading and one for data, are right too.
- Part 4, a pop-up uses the one dialog part: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it needs its own reader of pop-ups. A base `<dialog>` on a screen is a finding today.
- Part 4, a page body holds no local component that draws something: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it would refuse most installed pages, so it needs a count first. Styled local components are a finding today.
- Part 1, one owner for each fact: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it is the sum of the other parts.
- Part 2, a changed picture, the closest part and a new variant: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it needs pictures of parts, which part 5 gives.
- Part 3, the screen register and `design-gaps`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it is a slice of its own. The page reader here gives it the list of routes.
- Part 5, the generated parts page: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it is a slice of its own.
- Part 6, first point, the `parts` command: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: it has its own plan, `features/parts-command-1718/PLAN.md`.
- Parts 7, 8 and 9, two looks, design boards and the other surfaces: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: each is a slice of its own, and 7 and 8 need new settings.
- Second comment, items 1 to 6, and third comment, rules 1, 2, 4, 5 and 6: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: they need approved pictures or the `next` look.
- Third comment, rules 3 and 7: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: they are built in slice 2, on its own branch.
- The fast part in the edit hook, and the adoption steps for the register: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: a hook may not get slower. The debt record of an update holds old pages today.
- Flutter and SwiftUI fixtures of this case: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: their routes are in code, and one file does not show the frame above a screen.

## Repository context

Owners: `.hooks/ui_whole.py` (`ui_findings_whole`) joins the whole-project UI rules. New owner: `.hooks/ui_page_template.py`, which file is a page and which template it reaches. `.hooks/ui_whole.py` and `.hooks/ui_atomic.py` have no room for it.
Same cause: N/A — a new rule, not a fix of a fault in code.
Single source: `feature` in `.hooks/plan_features.py` stays the one owner of what a route file is. `part_layer` and the layers of `UI-LIBRARY.md` stay the owner of a part's layer. `IMPORT_CLAUSE`, `EXPORT_LIST`, `module_files` and `package_dir` are reused. Slice 2 reads imports to tie a class to a part; it does not follow a page to its parts, so nothing is built twice.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, as the coordinator's builder rules state. The coordinator owns the push, the pull request and the merge.

### Table 1, which file is a page

A Next app is the nearest folder above the file whose `package.json` names `next`, or that holds a `next.config` file. With no `package.json` above the file, it is the root.

| File | Judged | Where its layout is |
| --- | --- | --- |
| Next: `page` with `.tsx`, `.jsx`, `.js` or `.ts` in `app/**`, also in `src/app`, that has a default export | yes | each `layout` and `template` file in a folder above it |
| Next: a script in `pages/**`, also in `src/pages`, that has a default export | yes | `_app` |
| `src/app` or `src/pages` when `app` or `pages` stands beside `src` | no | Next ignores it |
| Next: a folder whose name starts with `_` | no | it is no route |
| Next: a page in a `@slot` or a `(.)` folder | no | it is a piece of another page, often a pop-up |
| Next: `_app`, `_document`, `_error`, `404`, `500`, `pages/api`, `route`, `not-found`, `error`, `loading` | no | no page of the app |
| Next: a page in `pages` when the settings name `pageExtensions` | no | the settings decide which file is a page |
| SvelteKit: `+page.svelte` | yes | each `+layout.svelte` and `+layout@….svelte` in a folder above it |
| Astro: `.astro` in `pages`, no name that starts with `_` | yes | none, an Astro page names its layout |
| Nuxt pages, `.md` and `.mdx` | no | settings give the layout and the parts, with no import |
| React Router, TanStack Router, Vite with routes in code, Flutter, SwiftUI | no | the frame above a screen is in code |
| a test, a generated file, an exempt file, a file outside `ui_paths` or inside `ui_library` | no | |

### Table 2, what the page reaches

The reader starts at the page and at each layout of Table 1. It follows each import that the code uses, each re-export, each import for its effect only, each `import("…")` with a plain path and each library part with no import. A type import counts as nothing.

| The files that it reaches | The page draws | Result |
| --- | --- | --- |
| name a template of the library in any place but its own declaration, or reach a library file in a `templates` folder or with the file name of a page frame | any | pass |
| name none, and one step cannot be read | any | pass, the reader cannot tell |
| name none, and each step is read | nothing: a redirect, a not-found call, no element, or only parts of an outside package | pass |
| name none, and each step is read | an element or a part that draws one | finding |

A step cannot be read when: the path of an import is found in no file of the package and in no dependency; a path is built from a value; `import.meta.glob` or `require.context` is used; the import is an `.mdx` or `.md` file; a file of the package can stand behind the name of an outside package; a tag has no import, no declaration and no library part; or a file of another package of the repository is not clearly the holder of the name.

### Table 3, which template the finding names

A page can use a template in its own package, in a package above it, or in a package that its `package.json` names. With none, there is no finding. A template counts here when it is in a `templates` folder, when `UI-LIBRARY.md` moves it to that layer, or when its name is `Page` or ends in `PageFrame`, `PageShell` or `PageLayout`. `LoginPage` and `SidePanel` have the layer only by the end of their name, so no page is told to use them. A `.vue`, `.svelte` or `.astro` template is not named for a Next page. The finding names the page frame first, else the first name of the alphabet. One name keeps the words of a recorded finding the same when the library gets a second template.

## Acceptance + steps

- [ ] Logic: A page that uses no template gives one finding that names the page and the template → `tests/test_ui_page_template.py::test_a_page_with_no_template_is_named`
- [ ] Logic: Each kind of page in Table 1 is judged → `tests/test_ui_page_template.py::test_each_kind_of_page_is_judged`
- [ ] Logic: A page that uses a template, directly or through its layout, gives no finding → `tests/test_ui_page_template.py::test_a_page_that_uses_a_template_passes`
- [ ] Logic: A file that is no judged page gives no finding → `tests/test_ui_page_template.py::test_a_file_that_is_no_judged_page_passes`
- [ ] Logic: A page that the reader cannot follow gives no finding → `tests/test_ui_page_template.py::test_a_page_that_the_reader_cannot_follow_passes`
- [ ] Logic: A page that draws nothing gives no finding → `tests/test_ui_page_template.py::test_a_page_that_draws_nothing_passes`
- [ ] Logic: A library with no template that the page can use gives no finding → `tests/test_ui_page_template.py::test_a_library_with_no_template_for_the_page_gives_no_finding`
- [ ] Regression: A use of a template that is hard to see gives no finding → `tests/test_ui_page_template.py::test_a_use_that_is_hard_to_see_gives_no_finding`, fixed in `.hooks/ui_page_template.py`
- [ ] Regression: A part that is no frame for each page is not named → `tests/test_ui_page_template.py::test_a_part_that_is_no_frame_for_each_page_is_not_named`, fixed in `.hooks/ui_page_template.py`
- [ ] Regression: A template of another framework is not named → `tests/test_ui_page_template.py::test_a_template_of_another_framework_is_not_named`, fixed in `.hooks/ui_page_template.py`
- [ ] Logic: A plain import hides no missing template → `tests/test_ui_page_template.py::test_a_plain_import_hides_no_missing_template`
- [ ] Logic: The finding names the page frame first → `tests/test_ui_page_template.py::test_the_page_frame_is_named_first`
- [ ] Logic: A recorded page passes and a new page fails → `tests/test_ui_page_template.py::test_a_recorded_page_passes_and_a_new_page_fails`
- [ ] Logic: The rule reads files only, and no agent name → N/A — no agent name is an input of `.hooks/ui_page_template.py`; read the module.
- [ ] Logic: The count on this repository and its two submodules is in Verification → N/A — one run of the rule on the three trees.
- [ ] Logic: The rules file tells the new finding → N/A — rule text in `.agents/skills/he/references/ui-source.md`; read the diff.

## Baseline + execution

Result: Passed
Evidence: On the unchanged base, `ui_findings_whole` gives no finding for the page of the issue that uses no template.
Execution: One builder. The tests first, then the rule, then the rule text.

## Risks + recovery

- An installed project can get one finding for each page with no template. `adopt` of the update records them. A page that a later change adds is refused.
- A renamed or removed template changes the words of each recorded page finding. The change that renames it must then move those pages to a template.
- Missed on purpose: a page that imports a file which names a template for another reason, and each step in Table 2 that cannot be read.
- Recovery: revert the commit of the rule. No data and no setting changes.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Pending
Evidence: Pending — the tests and the checks at the end of the build.
E2E: N/A — a local command reads source files, no application journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.

Delivery target: Merge
Delivery: Pending — the review, the pull request run and the merge.
