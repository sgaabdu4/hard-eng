# Compare DESIGN.md with token files only for UI languages that have a token reader

Status: Ready
Hotfix: "We support dart and CSS, can we not ignore others, or we might have to do for every single language, which is crazy" — the user, 2026-12-07 session
Follow-up: None — the cause, a compare that asks for token files in a UI language with no token reader, is fixed at its one owner; the same-cause search found no other place; the failing tests are the prevention.

## Outcome + scope

A native macOS app with a Swift theme file could not pass HE-UI-SOURCE: once its DESIGN.md held the spacing, rounded and layout groups, each length failed "missing from the token files", because Hard Eng reads token files only in Dart and CSS forms. Now the DESIGN.md to token-file compare (colours, lengths, font families, both ways) runs only when the project has a compared token file or a UI file in a language with a token reader. The languages with a reader are one list; a reader added there later ends the skip with no other edit. Non-goals: a Swift reader or a reader for any other language; any change for Dart or CSS projects; the DESIGN.md group rules, which stay required for every language.
Journeys: N/A — no product user journey; this is a check rule.

## Sources + coverage

Sources: the client thread report, read in full; the user's two decisions in this session, read in full; the task owner's brief, read in full
Reviewer: Pending
Deliverables: None

- Report: the whole-project check fails a native macOS app for a missing `spacing` group, `rounded` group and `layout` group: In scope — A Swift project with no spacing group still fails on that group, and a Kotlin-only one is not compared
- Report: with those groups added (spacing, rounded and a layout with content_max), each DESIGN.md length fails "missing from the token files": In scope — A native macOS project with a Swift theme passes the whole-project UI check
- Report ask, read Swift theme files (`static let <name>: CGFloat = N` and enum or struct constants): Proposal — not built; the compare is skipped for every UI language with no reader instead; yes — user, "We support dart and CSS, can we not ignore others, or we might have to do for every single language, which is crazy" (this session, 2026-12-07)
- Report ask, or skip the token-file length compare when the theme is native Swift: In scope — A native macOS project with a Swift theme passes the whole-project UI check
- Report ask, ship a release and tell the client thread when it is on main: Later — user, the task owner ships the release and sends the notice (brief: "Do not push")
- Report ask, keep public text generic with no app names: In scope — Logic: no client name in code, tests, plan or commits
- User decision 1, compare Dart and CSS only and skip other languages: In scope — A native macOS project with a Swift theme passes the whole-project UI check
- User decision 2, "no in the future Imight want to add more ygm": In scope — A reader language added to the one list ends the skip with no other edit
- Brief, a CSS project with no token file still fails, and a Flutter app with Swift beside it is still compared: In scope — A web project with no token file still fails the compare, and a Flutter app with Swift files is still compared
- Brief, update the HE-UI-SOURCE rule text in one short phrase: In scope — The HE-UI-SOURCE rule text says the compare covers Dart and web UI code only
- Brief, the whole-project UI check no slower on a Dart and a CSS project: In scope — Logic: the whole-project UI check takes no more time on a Dart and a CSS project
- Brief, the real-project check, develop against head: In scope — Logic: real projects give the same whole-project UI lines on both sides, except new passes for a Swift theme

## Repository context

Owners: `.hooks/ui_whole.py` (`compared_token_file`, `ui_findings_whole`, the one call of the compare); `.hooks/ui_tokens.py` (`token_findings`, the compare and the DESIGN.md group rules).
Same cause: a search of `.hooks/` for `token_findings(`, `compared_token_file` and "missing from the token files" finds one call, in `ui_findings_whole`; no other path runs the compare.
Single source: the languages with a token reader are one tuple in `.hooks/ui_whole.py`; `compared_token_file` and the skip both read it at call time. The old `.dart` test in `compared_token_file` is replaced by it, not copied.

## Decisions + authorization

Blockers: None
Decision: the skip reads the languages of the UI files under `ui_paths` and the compared token files, not the DESIGN.md `theme:` key: 1 of 18 installed local projects has a `theme:` key; every project has UI files.
Handoff: Approval
Authority: Autonomous — the user, "We support dart and CSS, can we not ignore others, or we might have to do for every single language, which is crazy" and "no in the future Imight want to add more ygm" (this session, 2026-12-07)

## Acceptance + steps

- [ ] A native macOS project with a Swift theme passes the whole-project UI check → `tests/test_ui_token_languages.py::test_a_native_macos_project_with_a_swift_theme_passes_the_whole_project_ui_check`: the four length lines before the fix, no finding after.
- [ ] A Swift project with no spacing group still fails on that group, and a Kotlin-only one is not compared → `tests/test_ui_token_languages.py::test_a_ui_language_with_no_token_reader_skips_only_the_compare`: the group line stays; no "missing from the token files" line after the fix.
- [ ] A web project with no token file still fails the compare, and a Flutter app with Swift files is still compared → `tests/test_ui_token_languages.py::test_a_web_project_with_no_token_file_still_fails_the_compare` and `tests/test_ui_single_source.py::test_flutter_red_then_fixed` (its fixture holds a Swift file and a token colour finding).
- [ ] A reader language added to the one list ends the skip with no other edit → `tests/test_ui_token_languages.py::test_a_reader_language_added_to_the_one_list_ends_the_skip`: with `.swift` added to the list, the Swift project gives the length lines again.
- [ ] The HE-UI-SOURCE rule text says the compare covers Dart and web UI code only → `.agents/skills/he/references/requirements.md`, `tests/test_skill_links.py` and the test files that name that file.
- [ ] Logic: no client name in code, tests, plan or commits → N/A — a search of the diff and commit text for the client names.
- [ ] Logic: the whole-project UI check takes no more time on a Dart and a CSS project → N/A — timed, not a test.
- [ ] Logic: real projects give the same whole-project UI lines on both sides, except new passes for a Swift theme → N/A — a run on sealed copies, not a test.

## Baseline + execution

Result: Pending
Evidence: Base develop `e2daffa2e`.
Execution: one builder; plan, failing tests, the fix, the rule text.

## Risks + recovery

A project whose UI is only in a language with no reader gets no DESIGN.md compare; its DESIGN.md group rules still run. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — check rule with no user journey; the tests drive the real whole-project UI check.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
