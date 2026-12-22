# Design system, next slice: parts in more forms, and styles that change a library part (#1737, #1718)

Status: Ready

## Outcome + scope

The library reader sees Dart and Kotlin parts in the forms below. The full check names each page style that changes the look of a library part, and each root switch with many rules over parts that exist. Both read code and CSS with no model. Non-goals: a new setting, a hook, a waiver, and every row marked Later.
Journeys: N/A — a local check reads source files. No screen or message flow.

## Sources + coverage

Sources: issue #1737, read in full; issue #1718 with its three comments, read in full; the coordinator's batch note for this batch, read in full; the shared builder rules of the coordinator, read in full; the coordinator's task message of 23 Dec 2026, read in full
Reviewer: The builder rules forbid a subagent, so the builder read the sources a second time against this plan. That read added the form rows of #1737 one by one, the two fixtures of the third comment and the count that is owed on installed projects.
Deliverables: None

- #1737, "Take the class modifiers of each language from a closed list, in one place.": In scope — A form that is a part is in the list of parts
- #1737, the reproduction with `final class StatRing`: In scope — A form that is a part is in the list of parts
- #1737, "Nested parameters, such as `<Map<K, V>>`" and "A prefixed base, such as `w.StatelessWidget`": In scope — A form that is a part is in the list of parts
- #1737, "Add one table test with a row for each form above: is a part, or is a stated limit with its reason.": In scope — A form that is a stated limit is in no list
- #1737, `actual`, `expect` and `override`: In scope — An `expect` function and its `actual` functions are one part
- #1737, "Before this lands, count on the installed projects how many names become parts": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "say that a count on installed private projects is owed."
- #1737, "follow `extends` through the library files until a known widget base is found, or leave the form as a stated limit": In scope — A form that is a stated limit is in no list
- Task message, "keep the pass forms of today's code": In scope — Each part that the reader saw before is still a part
- Third comment rule 3, "Only the owner styles a part.": In scope — A page style that changes the button's background gives a finding that names the button and the file
- Third comment, "A page style that sets only the button's place in the layout passes.": In scope — A page style that sets only the place of a part passes
- Third comment rule 7, "No layer of paint as a method.", and the batch note, "many rules under one root switch over existing parts are a finding": In scope — Many paint rules under one root switch over parts give one finding for each stylesheet
- Third comment, "A normal light and dark theme that uses tokens gives no finding": In scope — A theme of tokens, a dark theme, a direction, a language and a few rules pass
- Third comment, "The same button, written once with the new tokens, passes.": In scope — The same button, written once, passes
- Builder rules, "count what it would report on this repository and on its two skill submodules": In scope — The count of the new rules on this repository and its two submodules is in Verification
- Builder rules, "No hook gets slower": In scope — Only the full check loads the new module
- #1718 part 1, one owner for each fact: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 2, a changed picture needs a new yes, the closest part in the entry, and each new variant: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 3, the screen register and `design-gaps`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 4, one template for each page, one dialog part for a pop-up, and a page body of library parts only: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 5, the generated parts page: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 6, the `parts` command, the plan step and the board block: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 7, two looks and the end of the switch: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 8, design boards as a view: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 part 9, emails, PDFs, link pictures, icons and start screens: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718, the fast part in the edit hook, and the adoption steps: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 first comment, `export { Name }` and `export default Name`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 second comment, items 1 to 6 (structure compare, cut pictures, old layout gone, repainted file, type on the page, two window rules): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 third comment, rule 1, one part holds one look, with a list and an end date: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open. It needs the `next` look of part 7
- #1718 third comment, rules 2, 4, 5 and 6 (library first, kinds match the board, pictures of states, numbers for "rebuilt"): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open.
- #1718 third comment, the same rules for a Flutter and a SwiftUI fixture: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: every other part of #1718 stays open. A Dart theme override has no class name that ties it to a part

## Repository context

Owners: `.hooks/ui_library.py` (`DART_PART`, `KOTLIN_PART`, `library_parts`) for the forms. `.hooks/ui_whole.py` (`ui_findings_whole`) joins the whole-project UI rules. `.hooks/ui_atomic.py` holds the screen style rules and has 897 lines. New owner: `.hooks/ui_part_style.py`, which styles touch a library part. `ui_lost_utility.py` reads one-class rules only, and `_css_rules` in `ui_atomic.py` drops nesting, so neither can give a full selector.
Same cause: #1035 added Swift and Kotlin parts, and an earlier fix added `<T>` for Dart (both helped). The same cause, a pattern that knows too few forms, was searched in each pattern of `.hooks/ui_library.py`: Dart modifiers, Dart and Kotlin nested type parameters, the Dart prefix and Kotlin `expect` are fixed here. The others are stated limits below.
Single source: `library_parts` stays the one reader of parts; the list, the duplicate rule, the yes of slice 1 and the new rules use it. `CLASS_STRING`, `STRING_TOKEN`, `IMPORT_CLAUSE` and `package_dir` are reused.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, as the coordinator's builder rules state. The coordinator owns the push, the pull request and the merge.

### Table 1, forms of a part (#1737)

| Form | Result | Reason |
| --- | --- | --- |
| Dart `class`, `base class`, `final class`, `interface class` with a base that ends in `Widget` | part | a screen can place it |
| Dart nested type parameters, three levels | part | the same class |
| Dart prefixed base, `w.StatelessWidget` | part | the same base |
| Dart prefixed base whose prefix is an import of `package:pdf` | no part | it draws in a PDF, and PDF code is exempt |
| Dart `abstract` and `sealed`, alone or with another modifier | limit | no screen can place it |
| Dart base of the project with another name end, mixin alias, function that returns a widget | limit | one file does not show that it is a widget |
| Kotlin nested type parameters | part | the same function |
| Kotlin `expect` | part | it declares the part for all platforms |
| Kotlin `actual` | no second part | it is the body of the `expect` part; two would be a false duplicate |
| Kotlin `override`, a composable in an object, a composable in a `val`, a `View` class | limit | a member or a value is no top-level part |
| Kotlin `private`, Swift `private` and `fileprivate` | limit | no screen can use it |
| Swift `View` in an extension, on the next line, nested, `UIViewRepresentable`, `UIView`, `ViewModifier` | limit | not in this batch note; no case was counted |

An `expect` part takes no part in the role rule as a second holder, because its body is in another file.

### Table 2, a page style over a library part (rule 3)

A rule is judged when it is in a `.css`, `.scss` or `.less` file inside `ui_paths` and outside `ui_library`. A CSS module, a token file, an exempt file and a rule for print or forced colours are not judged.

| Last part of the selector | Sets a look property | Result |
| --- | --- | --- |
| each class is one that a screen of the same package gives to an imported library part, or one of that part's own classes | yes | finding |
| each class is in one library part file of the same package, a library stylesheet styles one of them, and no screen uses them | yes | finding |
| one of the two above | no, only place or custom properties | pass |
| any other: a tag, `*`, a class of a page element, a class that a screen also uses | any | pass |

Look property = `color`, `fill`, `stroke`, `background*`, `padding*`, `border*` without `border-collapse` and `border-spacing`, `box-shadow`, `font*`, `letter-spacing`, `line-height`, `text-transform`, `text-decoration*`, `text-shadow`. Width and height count as place.

### Table 3, many rules under one root switch (rule 7)

A root switch = a class or an attribute on `html`, `body` or `:root`, or a class or `data-` attribute that the code puts on `<html>`, `<body>`, `document.documentElement` or `document.body`. A rule counts when the switch is before the last part of its selector, each class of the last part is in one library part file, no screen uses these classes, and it sets a paint property: `color`, `fill`, `stroke`, `background*`, `border*` or `box-shadow`. Library stylesheets and token files count too.

| Switch | Rules that count, in one package | Result |
| --- | --- | --- |
| its name or value has the word `dark`, `light`, `contrast`, `dir`, `rtl`, `ltr`, `lang` or `locale` | any | pass |
| any other | 0 to 9 | pass |
| any other | 10 or more | one finding for each stylesheet that holds some |

## Acceptance + steps

- [ ] Regression: A form that is a part is in the list of parts → `tests/test_ui_library_forms.py::test_a_form_that_is_a_part_is_listed`, fixed in `.hooks/ui_library.py`
- [ ] Logic: A form that is a stated limit is in no list → `tests/test_ui_library_forms.py::test_a_form_that_is_a_limit_is_not_listed`
- [ ] Logic: An `expect` function and its `actual` functions are one part → `tests/test_ui_library_forms.py::test_an_expect_part_and_its_bodies_are_one_part`
- [ ] Logic: Each part that the reader saw before is still a part → `tests/test_ui_library_forms.py::test_each_form_that_was_a_part_is_still_one`
- [ ] Logic: A page style that changes the button's background gives a finding that names the button and the file → `tests/test_ui_part_style.py::test_a_page_style_that_changes_a_part_is_named`
- [ ] Logic: A page style that sets only the place of a part passes → `tests/test_ui_part_style.py::test_a_page_style_that_changes_no_part_passes`
- [ ] Logic: Many paint rules under one root switch over parts give one finding for each stylesheet → `tests/test_ui_part_style.py::test_many_rules_under_one_root_switch_are_named`
- [ ] Logic: A theme of tokens, a dark theme, a direction, a language and a few rules pass → `tests/test_ui_part_style.py::test_a_root_switch_that_paints_no_second_look_passes`
- [ ] Logic: The same button, written once, passes → `tests/test_ui_part_style.py::test_the_full_check_refuses_the_paint_and_passes_the_rebuilt_part`
- [ ] Logic: Only the full check loads the new module → N/A — one import, inside `ui_findings_whole`, which only the full check calls; read the diff.
- [ ] Logic: The count of the new rules on this repository and its two submodules is in Verification → N/A — one run of the two new functions on the three trees.
- [ ] Logic: The rules file tells the two new findings and the forms that count → N/A — rule text in `.agents/skills/he/references/ui-source.md`; read the diff.

## Baseline + execution

Result: Passed
Evidence: On the unchanged base, `library_parts` gives no part for `final class`, nested type parameters, a prefixed base and `expect`, and it gives one for a plain class. No rule names a page style over a library part.
Execution: One builder. First the forms of #1737, then the page style rule, then the root switch rule, then the rule text.

## Risks + recovery

- An installed project can get new findings after the update: a part with no row in `UI-LIBRARY.md` (`ui-library --write` adds it), a page style over a part, and a root switch. The debt record can hold old ones. The count on installed private projects is owed before a release.
- Limits of the page style rule: it does not read `@apply`, a `<style>` block, a CSS module (its import on a screen is a finding today), a tag selector such as `.hero button`, a part from a package import, a part with no import line, or a class built from a value. A library stylesheet that styles a part for one place is not judged.
- A part whose class no library stylesheet styles, and which no screen names, gives no finding: the page stylesheet can be its only style.
- Limits of the switch rule: a class that a screen also uses, a switch set through a variable, and a second look that is named `dark`.
- Recovery: revert the commit of the rule. No data and no setting changes.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Pending
Evidence: Pending — written after the build.
E2E: N/A — a local check of source files, no application journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — written at the task end.

Delivery target: Merge
Delivery: Pending — remote checks and merge.
