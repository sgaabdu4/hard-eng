# The library reader sees `export { Name }` and `export default Name` (#1718, first comment)

Status: Complete

## Outcome + scope

A web part that a file declares first and exports later is in the list of parts, so a new one needs its yes. Non-goals: a wrapped default export and each row marked Later.
Journeys: N/A — a local check reads source files. No screen or message flow.

## Sources + coverage

Sources: issue #1718 with its three comments, read in full; the coordinator's batch note, read in full; the shared builder rules of the coordinator, read in full; the coordinator's task message of 24 Dec 2026, read in full; the plan and the code of slice 2 on its own branch, read in full
Reviewer: On 24 Dec 2026 a second agent, which did not build this branch, read the issue, the batch note and this plan, and then ran inputs of its own against the code. It found one fault: a part of the base with Windows line ends and `export default Name` without a semicolon was called new. It is repaired here.
Deliverables: None

- First comment, "A part exported by `export { Name }` or `export default Name` is not read.": In scope — A part in one of the two export forms is in the list of parts
- Task message, "so that a new part in that form also needs its yes": In scope — A new part in one of the two export forms fails with no yes
- Builder rules, "No check becomes weaker": In scope — Each export that was a part is still one, in the same place of the list
- A default export inside a call, such as `export default memo(Name)`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: a call can return another part, and one file does not show which one. The two named forms are done.
- Each other part of #1718: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); coordinator ruling, 24 Dec 2026: "Each other part of #1718 stays an open row with a reason." Why it is open: `features/page-template-1718/PLAN.md` holds one row and one reason for each of them.

## Repository context

Owners: `.hooks/ui_library.py` (`_declared`, `library_parts`): the one reader of parts for the list, the duplicate rule, the role rule and the yes of slice 1.
Same cause: #1035 added Swift and Kotlin parts, and #1737 adds Dart and Kotlin forms on its own branch (both help). The same cause is a pattern that knows too few forms. The web pattern is fixed here, the others there.
Single source: the pattern of an export list was in `.hooks/ui_whole.py` with its own split of the names. Both move to the new module `.hooks/ui_exports.py`, which `.hooks/ui_library.py` loads only for a script of the library, so a hook with no such file loads nothing more. `.hooks/ui_whole.py` and `.hooks/ui_page_template.py` use them.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, as the coordinator's builder rules state. The coordinator owns the push, the pull request and the merge.

### Table 1, export forms of a `.tsx`, `.jsx` or `.js` file

The name is declared at the start of a line of the same file with `function`, `class`, `const`, `let` or `var`. One declaration is one part.

| Form | Result | Reason |
| --- | --- | --- |
| `export { Name }`, one name or several, one line or several | part `Name` | a screen can import it |
| `export { inner as Name }` | part `Name` | a screen imports this name |
| `export { Name as default }`, `export default Name` | part `Name` | the declared name is the only one in the file |
| the name is exported in two forms, or also under a second name | one part `Name`, its own name | it is one part |
| `export { name }`, a small first letter | no part | no component name |
| `export { type Name }`, `export type { Name }`, or a name declared with `type` or `interface` | no part | it draws nothing |
| `export { Name } from "./file"`, or a name that the file only imports | no part | the other file holds the part |
| `export default memo(Name)` and each other call | limit | see the row in Sources + coverage |
| each form in a `.ts` file | no part | a `.ts` file is the place for a name that draws nothing |

## Acceptance + steps

- [x] Regression: A part in one of the two export forms is in the list of parts → `tests/test_ui_export_forms.py::test_a_part_in_an_export_form_is_listed`, fixed in `.hooks/ui_library.py`
- [x] Logic: A form that is no part or a limit is in no list → `tests/test_ui_export_forms.py::test_a_form_that_is_no_part_is_not_listed`
- [x] Logic: A new part in one of the two export forms fails with no yes → `tests/test_ui_export_forms.py::test_a_new_part_in_an_export_form_needs_a_yes`
- [x] Logic: A part of the base with Windows line ends is no new part → `tests/test_ui_export_forms.py::test_a_part_of_the_base_with_windows_line_ends_is_no_new_part`
- [x] Logic: Each export that was a part is still one, in the same place of the list → `tests/test_ui_export_forms.py::test_the_older_forms_keep_their_place`
- [x] Logic: Two parts of one file each keep their own renders → `tests/test_ui_export_forms.py::test_a_part_that_builds_on_another_in_its_file_is_no_second_one`
- [x] Logic: The rules file tells the forms → N/A — rule text in `.agents/skills/he/references/ui-source.md`; read the diff.

## Baseline + execution

Result: Passed
Evidence: On the unchanged base, `library_parts` gives no part for `function Button() {}` with `export { Button }` and with `export default Button`.
Execution: One builder. The tests first, then the fix, then the rule text.

## Risks + recovery

- A part of the base needs no yes when its file changes, moves or is split. Three rare changes still ask for one: `export default memo(Name)` that becomes `export { Name }`, an export line that loses its indent, and `export default Name` that joins `export { Name as Other }`.
- An installed project whose library uses these forms gets a missing row in `UI-LIBRARY.md` for each part. `ui-library --write` adds the rows, and a person or agent writes the use lines. It can also get a finding for two parts of one role or one name. `adopt` of the update records the old ones.
- Codex case: not run, so Codex is not tested. The owner decided on 24 Dec 2026: "No, test with Claude only". Judged Claude case, 24 Dec 2026, one run each: a new agent answered from the new text, another from the old text, and a third graded both without knowing which was which: 5 of 5 points with the new text, 4 of 5 with the old. The tasks were answered on paper, not in a project, and this is not the run of `tests/agent_checks.py --judge`.
- Recovery: revert the commit of the fix. No data and no setting changes.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, `tests/test_ui_export_forms.py` gives 74 passed. `check --static` and `check --quick` passed.
Parts of the base: 12 changes of a base part ran through the rule. Eight ask for no yes, one was the repaired fault, and three are the rare changes in the risks.
Red first: 55 of 72 rows failed before the fix. The other 17 hold the forms that are no part. The row for Windows line ends is a Logic row, because the fault was made on this branch and was never on `develop`. It failed in its own commit before the repair.
Repair after the group review: `HoverCard` and `BreadcrumbPage` of shadcn/ui filled a layout role by their last word. They fill none now, and the files of its three style sets give no layout finding.
Real tool: for the 661 `.tsx`, `.jsx` and `.js` files of ten public projects, the reader and the TypeScript 5 parser give the same exported parts in 660. In the last file, the older inline form matches a line inside a text; this change does not touch that form.
E2E: N/A — a local command reads source files, no application journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Escaped bug — the reader on `develop` missed a part that a file exports in a later line; prevention `tests/test_ui_export_forms.py::test_a_part_in_an_export_form_is_listed`. The builder's rows held no Windows line ends → `tests/test_ui_export_forms.py::test_a_part_of_the_base_with_windows_line_ends_is_no_new_part`.

Delivery target: Merge
Delivery: Pending — the pull request run and the merge.
