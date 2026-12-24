# Design system, next slice: parts in more forms, and styles that change a library part (#1737, #1718)

Status: Complete

## Outcome + scope

The library reader sees Dart and Kotlin parts in the forms below. The full check names each page style that changes the look of a library part, and each root switch with many rules over parts that exist. Both read code and CSS with no model. Non-goals: a new setting, a hook, a waiver, and every row marked Later.
Journeys: N/A — a local check reads source files. No screen or message flow.

## Sources + coverage

Sources: issue #1737, read in full; issue #1718 with its three comments, read in full; the coordinator's batch note for this batch, read in full; the shared builder rules of the coordinator, read in full; the coordinator's task message of 23 Dec 2026, read in full; the coordinator's repair message of 23 Dec 2026, read in full; the coordinator's task on false findings of 24 Dec 2026, read in full
Reviewer: A fresh second reader read the sources and the plan. It found: the third comment also names a part's size, and the code lets width and height pass; source items with no row; a wrong reason for the count that is owed; a dark switch with typed values that passes; and three choices with no reason. Repaired: a row for each item, the true reason, the limit with the rule that finds typed values, and Table 4. A text reader found unclear rule text; it was rewritten and compared with the code. On 24 Dec 2026 a third reader ran the real functions on small made-up projects. It found eight faults in the two style rules: a state class such as `.active` of a router link was taken for a part; a page's own class in an object key, over several lines, near an apostrophe or with no quotes was not seen; the finding named another part whose file only holds the word, as in `type="button"`; a comma inside `:is()` cut a selector; a Less mixin was read as a rule; an `@at-root` block was tied to the wrong part; a file with blocks that never close, or a very long selector list, took minutes or filled the memory; and a later string of `cn(…)` was not read. Each is repaired, with a test that failed first.
Deliverables: None

- #1737, "Take the class modifiers of each language from a closed list, in one place.": In scope — A form that is a part is in the list of parts
- #1737, the reproduction with `final class StatRing`: In scope — A form that is a part is in the list of parts
- #1737, "Nested parameters, such as `<Map<K, V>>`" and "A prefixed base, such as `w.StatelessWidget`": In scope — A form that is a part is in the list of parts
- #1737, "Add one table test with a row for each form above: is a part, or is a stated limit with its reason.": In scope — A form that is a stated limit is in no list
- #1737, `actual`, `expect` and `override`: In scope — An `expect` function and its `actual` functions are one part
- #1737, "Before this lands, count on the installed projects how many names become parts": In scope — The count of the new rules on 34 installed projects is in Verification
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
- #1718 third comment, rule 3, "changes its colour, size, padding": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: width and height pass, because they also place a part, and a false stop is worse. A change of a part's size stays open.
- #1718 third comment, rule 7, "gets a finding early, at the first commit": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: the full check gives the finding, at a push and in CI. No commit runs it, and a hook may not get slower.
- #1718 part 2, a renamed part needs a yes: In scope — A renamed part needs a yes, from slice 1
- #1718 part 2, a removed part needs a `new` entry: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: slice 1 asks for no yes when a part goes. That stays until a new ruling.
- #1718, "The same project gives the same findings with Claude, Codex and Antigravity.": In scope — The two new rules read files only, and no agent name
- #1718, a real run of the two new rules with each agent: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: no such run was made.
- #1718, "A project cannot switch the rule off with a setting or an ignore comment.": In scope — An ignore comment and an empty `ui_paths` do not turn the rules off
- #1718, a project that deletes all its `shipping` settings: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: then no UI rule of the whole project runs. This is older than this batch.
- #1718, "A screen folder that moves into `ui_library` must fail too, unless a person said yes.": In scope — A screen folder that moves into `ui_library` fails with no yes, from slice 1
- #1718, "Each finding names the file, the rule and the existing part to use.", for the two new rules: In scope — A page style that changes the button's background gives a finding that names the button and the file
- #1718, the same words for the older UI rules: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: some of them, such as the one for a base element, name no part.
- #1718 third comment, "in each supported agent", for a Flutter and a SwiftUI app: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: it follows the Flutter and SwiftUI fixtures, which are open.
- #1718, "Read-only runs on copies of installed apps show no false findings before release.": In scope — The count of the new rules on 34 installed projects is in Verification
- #1718 first comment, a `Decision:` line that no person gave: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: a stated limit of slice 1. In CI, nothing shows who gave the words.
- #1718 first comment, a base with no `ui_library`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 23 Dec 2026: "Add an open row for each source item that has none". Why it is open: slice 1 does not judge new parts and folders there. The two new rules do not compare with a base.
- False findings task, "compare the tag of the last selector part with the tags that the part's own file draws": In scope — A selector with an element that the part never draws passes
- False findings task, "Keep the finding when the part may pass a tag on or the reader cannot tell": In scope — A part that may pass a tag on keeps the finding
- False findings task, "Make the printed sentence honest for a selector with an outer part": In scope — A selector with an outer part only says can set
- False findings task, the part that never stands inside the outer class, "The text cannot prove it. Do not try to.": In scope — The limit of the outer part is in Risks
- False findings task, the count result: In scope — The count of false findings is in Verification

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
| Dart nested type parameters, four levels | part | the same class |
| Dart prefixed base, `w.StatelessWidget` | part | the same base |
| Dart prefixed base whose prefix is an import of `package:pdf` | no part | it draws in a PDF, and PDF code is exempt |
| Dart base from `package:pdf` with no prefix | part, as before | the base name is the same as that of a screen widget |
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
| each class is in one library part file of the same package, and at least one of them begins a selector part in a library stylesheet and is used by no screen | yes | finding |
| only a state class: the library styles it only together with another class, as `.active` in `.tab.active` | yes | pass |
| one of the two above | no, only place or custom properties | pass |
| any other: a tag, `*`, a class of a page element, a class that a screen also uses | any | pass |

Look property = `color`, `fill`, `stroke`, `background*`, `padding*`, `border*` without `border-collapse` and `border-spacing`, `box-shadow`, `font*`, `letter-spacing`, `line-height`, `text-transform`, `text-decoration*`, `text-shadow`. Width and height count as place.

A selector whose last part names an element (`a.btn`) is judged by the files that can draw that element. The name counts in any case of letters.

| Name in the last part | Part file | Result of that part |
| --- | --- | --- |
| none, or one built with `#{…}` | any | as in the table above |
| a name | no `.tsx` or `.jsx` file | as in the table above |
| a name | `.tsx` or `.jsx` that may pass a tag on, or that this reader cannot tell | as in the table above |
| a name | any other `.tsx` or `.jsx` that draws this element | as in the table above |
| a name | any other `.tsx` or `.jsx` that does not draw this element | pass |

A file may pass a tag on, or the reader cannot tell, when one of these is true:

- It holds `asChild`, `Slot`, `Slottable`, `createElement`, `cloneElement`, `styled`, `dangerouslySetInnerHTML`, `innerHTML`, `useRender`, `render`, `renderProp`, `renderProps`, `children(` or `export … from`.
- A name with a capital letter is another name for a component, or a wrapped component.
- It has a member or namespace element, such as `<motion.div`.
- It has a component that is not inside an element, that no import line binds (a variable element, also from an `as` prop), or whose tag has `class` or a spread.
- It draws no element, or its opening and closing tags do not match in number.

The printed verb of a finding:

| Selector | Verb |
| --- | --- |
| no combinator, also not inside brackets | `sets` |
| a combinator (space, `>`, `+`, `~`), also inside brackets | `can set` |

### Table 3, many rules under one root switch (rule 7)

A root switch = a class or an attribute on `html`, `body` or `:root`, or a class or `data-` attribute that the code puts on `<html>`, `<body>`, `document.documentElement` or `document.body`. A rule counts when the switch is before the last part of its selector, each class of the last part is in one library part file, no screen uses these classes, and it sets a paint property: `color`, `fill`, `stroke`, `background*`, `border*` or `box-shadow`. Library stylesheets and token files count too.

| Switch | Rules that count, in one package | Result |
| --- | --- | --- |
| its name or value holds `dark`, `light` or `contrast`, or has the word `dir`, `rtl`, `ltr`, `lang` or `locale` | any | pass |
| any other | 0 to 9 | pass |
| any other | 10 or more | one finding for each stylesheet that holds some |

### Table 4, decisions of this plan

No source asks for these. The builder chose them.

| Decision | Reason |
| --- | --- |
| One finding for each stylesheet, not for each rule | the repair is in that file, and one line for each of many rules hides the other findings |
| A limit of 10 rules in one package | a few exceptions under a switch are normal; the project of the third comment had 2,215 rules |
| A contrast switch passes | it serves a need of the reader, as a dark theme does |
| A direction switch passes | it changes sides, not the look |
| A language switch passes | a script can need other type and lines |

## Acceptance + steps

- [x] Regression: A form that is a part is in the list of parts → `tests/test_ui_library_forms.py::test_a_form_that_is_a_part_is_listed`, fixed in `.hooks/ui_library.py`
- [x] Logic: A form that is a stated limit is in no list → `tests/test_ui_library_forms.py::test_a_form_that_is_a_limit_is_not_listed`
- [x] Logic: An `expect` function and its `actual` functions are one part → `tests/test_ui_library_forms.py::test_an_expect_part_and_its_bodies_are_one_part`
- [x] Logic: Each part that the reader saw before is still a part → `tests/test_ui_library_forms.py::test_each_form_that_was_a_part_is_still_one`
- [x] Logic: A page style that changes the button's background gives a finding that names the button and the file → `tests/test_ui_part_style.py::test_a_page_style_that_changes_a_part_is_named`
- [x] Logic: A page style that sets only the place of a part passes → `tests/test_ui_part_style.py::test_a_page_style_that_changes_no_part_passes`
- [x] Logic: A state class that a part also uses passes → `tests/test_ui_part_style.py::test_a_state_class_that_a_part_also_uses_passes`
- [x] Logic: A class that a page element carries in any form passes → `tests/test_ui_part_style.py::test_a_class_that_a_page_element_carries_in_any_form_passes`
- [x] Logic: The finding names the part that carries the class → `tests/test_ui_part_style.py::test_the_part_that_carries_the_class_is_named`
- [x] Logic: A selector list in brackets, a Less mixin and an `@at-root` block pass → `tests/test_ui_part_style.py::test_a_selector_list_in_brackets_and_a_mixin_pass`
- [x] Logic: The finding shows the whole selector → `tests/test_ui_part_style.py::test_the_whole_selector_with_a_list_in_brackets_is_named`
- [x] Logic: A stylesheet with blocks that never close stays small → `tests/test_ui_part_style.py::test_a_stylesheet_with_blocks_that_never_close_stays_small`
- [x] Logic: Each string of the class value that a screen gives to a part counts → `tests/test_ui_part_style.py::test_a_class_that_is_not_the_first_string_is_named`
- [x] Logic: Many paint rules under one root switch over parts give one finding for each stylesheet → `tests/test_ui_part_style.py::test_many_rules_under_one_root_switch_are_named`
- [x] Logic: A theme of tokens, a dark theme, a direction, a language and a few rules pass → `tests/test_ui_part_style.py::test_a_root_switch_that_paints_no_second_look_passes`
- [x] Logic: The same button, written once, passes → `tests/test_ui_part_style.py::test_the_full_check_refuses_the_paint_and_passes_the_rebuilt_part`
- [x] Logic: A renamed part needs a yes, from slice 1 → `tests/test_design_change.py::test_moves_renames_and_removals`
- [x] Logic: A screen folder that moves into `ui_library` fails with no yes, from slice 1 → `tests/test_design_change.py::test_the_folder_bypass_fails`
- [x] Logic: An ignore comment and an empty `ui_paths` do not turn the rules off → `tests/test_ui_part_style.py::test_no_comment_and_no_empty_setting_turns_the_rules_off`
- [x] Logic: A dark switch with typed colours passes the switch rule, and the typed colour rule names each one → `tests/test_ui_part_style.py::test_typed_colours_under_a_dark_switch_are_named_by_the_colour_rule`
- [x] Logic: The two new rules read files only, and no agent name → N/A — no agent name is an input of `.hooks/ui_part_style.py`; read the module.
- [x] Logic: Only the full check loads the new module → N/A — one import, inside `ui_findings_whole`, which only the full check calls; read the diff.
- [x] Logic: A selector with an element that the part never draws passes → `tests/test_ui_part_style.py::test_a_tag_that_the_part_never_draws_passes`
- [x] Logic: A selector with an element that the part draws is named → `tests/test_ui_part_style.py::test_a_tag_that_the_part_draws_is_named`
- [x] Logic: A part that may pass a tag on keeps the finding → `tests/test_ui_part_style.py::test_a_part_that_may_pass_a_tag_on_keeps_the_finding`
- [x] Logic: A component inside an element of the part hides no element name → `tests/test_ui_part_style.py::test_a_component_inside_an_element_of_the_part_hides_no_tag`
- [x] Logic: Of two parts with one class, the one that draws the element is named → `tests/test_ui_part_style.py::test_the_part_that_draws_the_tag_is_named`
- [x] Logic: A part file that is no JSX file keeps the finding → `tests/test_ui_part_style.py::test_a_file_that_is_no_jsx_file_keeps_the_finding`
- [x] Logic: A selector with an outer part only says can set → `tests/test_ui_part_style.py::test_a_style_with_an_outer_part_only_can_set`
- [x] Logic: An outer part inside brackets counts → `tests/test_ui_part_style.py::test_an_outer_part_inside_brackets_counts`
- [x] Logic: The limit of the outer part is in Risks → N/A — plan text; read Risks + recovery.
- [x] Logic: The count of false findings is in Verification → N/A — the coordinator made the count; read Verification.
- [x] Logic: The count of the new rules on this repository and its two submodules is in Verification → N/A — one run of the two new functions on the three trees.
- [x] Logic: The count of the new rules on 34 installed projects is in Verification → N/A — one read-only run on a clone of each project.
- [x] Logic: The rules file tells the two new findings and the forms that count → N/A — rule text in `.agents/skills/he/references/ui-source.md`; read the diff.
- [x] Logic: an agent case reads the changed rule text and leaves the answer to the judge (`library-part-style`) → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge`

## Baseline + execution

Result: Passed
Evidence: On the unchanged base, `library_parts` gives no part for `final class`, nested type parameters, a prefixed base and `expect`, and it gives one for a plain class. No rule names a page style over a library part.
Execution: One builder. First the forms of #1737, then the page style rule, then the root switch rule, then the rule text.

## Risks + recovery

- An installed project can get new findings after the update: a part with no row in `UI-LIBRARY.md` (`ui-library --write` adds it), a page style over a part, and a root switch. The debt record can hold old ones. The count on 34 installed projects is in Verification.
- Limits of the page style rule: it does not read `@apply`, a `<style>` block, a CSS module (its import on a screen is a finding today), a tag selector such as `.hero button`, a class that a screen gives to a part from a package import, a part with no import line, or a class built from a value. A library stylesheet that styles a part for one place is not judged.
- A stylesheet with a block that is not closed at its end: the last rule is not read. A rule inside more than 30 open blocks, or with more than 1,000 selectors from nested lists, is not judged.
- More limits of the page style rule: a part class inside `:is()` or `:where()`, a Less mixin, an `@at-root` block, a Vue part written as `<base-chip>`, a class set by an object key, and a class that the library styles only after a tag or another class (`button.btn`, `.btn.primary`, `&--sale`), when the page names that class alone.
- A finding for a selector with an outer part can be false. The text of the code does not show that the part ever stands inside `.hints` in `.hints .done`, or under `.work` in `.work > .main`. The finding says only `can set`.
- The element name is not judged for a `.vue`, `.svelte`, `.astro` or `.js` part file, and not for the root switch rule. An element that a component of the part draws is not seen when its tag has no `class` and no spread. A wrapper that is not written as `const Name = wrap(Component)` can also hide an element.
- A part whose class no library stylesheet styles, and which no screen names, gives no finding: the page stylesheet can be its only style.
- A class that is always on `<body>`, such as `app`, is a root switch by the definition of Table 3. A library stylesheet with 10 or more paint rules under it gets the finding, although no second look exists.
- Limits of the switch rule: a class that a screen also uses, a switch set through a variable, and a second look that is named `dark`. With two classes or attributes on the root element, one of them decides: classes before attributes, and classes in the order of the alphabet.
- A dark or light switch with typed paint values passes the switch rule. The typed colour rule of the full check names each typed colour there, but not in a theme or token file. No rule names a second look under `dark` that uses tokens.
- Recovery: revert the commit of the rule. No data and no setting changes.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on the joined `develop`: static and quick pass. In the rest shard all gates pass but `source-freshness`, which gets HTTP 403 on this machine because it cannot read other repositories; CI runs it. `hook_work.py` on all five entries (stop, pre-push, session, guard, guard-sibling), measured on the commit before that split: the counts are not above the base and the CPU time is inside the band.
Agent case, 24 Dec 2026: a new agent got only the `ui-source.md` text and a task, one agent the old text and another the new text. Another new agent graded the replies with a rubric and was not told which text each one had. Old text: 2 of 6 points. New text: 6 of 6. The old text does not name the restyle of a part, the root switch and the dark theme that passes. One run for each text, all with one model family. After that run, four short additions went into the rule text: the state class, the class that no screen uses, three forms that are not read, theme files, and a selector that names an element. The case ran again on the final text in the same way, graded blind beside the old reply: old text 2 of 6, final text 6 of 6. The grader called one of the six points, the root switch, borderline, because the reply names a condition. This is not the run of `tests/agent_checks.py --judge`: no agent client is signed in on this machine, so this plan does not claim that run. Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only".
Count on 34 installed projects: 32 get no new finding. One gets three parts that its list does not hold; the form that the reader now knows makes them visible. One gets 77 page style findings: its library button and text field have no style of their own, and the page stylesheet paints them. Five of these classes were read by hand in its code, and each is on the library part. The debt record of the update holds old findings.
Count of false findings on 34 projects, made by another thread: before the repair of the element name, 32 get no new finding, one gets 3, all true, and one gets 103: 93 true and 10 false. 7 of the 10 name an element that the part never draws. 3 name a part that never stands inside the outer class. With the repair, and again with the repairs of the last reader: the same 32, the same 3, and 96; exactly the 7 are gone, no true one is lost, and the 3 stay with the words "can set". After this count the reader of the drawn elements was only split into small functions: the code before and after the split gives the same answer on 708 real component files and on 60,000 made inputs.
Last reader: a new agent probed only the repair of the element name. It found four forms in which a true finding got lost and two slow cases on broken long lines (100 KB took 5 s and 103 s). 10 new rows failed before that fix and pass after it; `tests/test_ui_part_style.py` gives 138 passed. Limits it named: a component chosen by a condition, `tw.a`, `jsx("a")` and a class handed on in a prop with another name are not seen, so a finding with an element name can be missing there; an icon with a class inside a button keeps a finding that can be false.
Red first for the false findings: 21 of 121 rows of `tests/test_ui_part_style.py` failed before the fix, and 2 more rows for an outer part inside brackets failed before their repair.
Red first: 14 of 44 rows of `tests/test_ui_library_forms.py` and 19 of 55 rows of `tests/test_ui_part_style.py` failed before the fixes. The other rows hold the pass forms. For the repairs of the third reader, 11, 5 and 3 rows failed before their fixes.
Count of the new rules on this repository and its two submodules: 0 changed part names in 88 source files and 0 style findings, with `ui` and `components` folders taken as the library. This count ran again after the repair of the element name. Of 526 Dart, Kotlin and Swift examples in the skills, 1 is a new part: `final class ContentView`, the form that the Flutter skill recommends.
Real tools: for 110 Dart class forms, the reader and the Dart analyzer agree on each one: a listed form can be placed, a form that is not listed cannot. For 146 stylesheets and hand-made inputs, the rule reader and Chromium give the same selectors in 139. In 6 of the other 7 Chromium drops a rule whose selector or value it does not know, and in 1 the last block is not closed.
Time: 3,000 page rules and 1,000 screens take 0.9 s. 500 stylesheets with 100,000 rules, 200 parts and 1,000 screens take 2 to 4 s on a busy machine, and one more stylesheet of 1 MB adds less than 1 s. A selector list of 100,000 items took 118 s before the repair and takes under 0.1 s now.
E2E: N/A — a local check of source files, no application journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Judged case, 24 Dec 2026, on a machine with a signed-in Claude, with `--judge --judge-agent claude`: `PASS     library-part-style #1    agent and judge are both claude`. Codex case: not run. The owner decided on 24 Dec 2026: 'No, test with Claude only'.
Retro: The part reader knew only the plain class form, so parts in other forms were in no list → `tests/test_ui_library_forms.py::test_a_form_that_is_a_part_is_listed`. The changed rule text is part of this change.

Delivery target: Merge
Delivery: Pending — the review, the pull request run and the merge.
