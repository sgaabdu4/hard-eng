# Compare DESIGN.md with token files only for UI languages that have a token reader

Status: Complete
Hotfix: "We support dart and CSS, can we not ignore others, or we might have to do for every single language, which is crazy" — the user, 2026-12-07 session
Follow-up: None — the cause, a compare that asks for token files in a UI language with no token reader, is fixed at its one owner; the same-cause search found no other place; the failing tests are the prevention. A known limit of another cause stays (Risks): Hard Eng judges no Kotlin UI file at all; no installed project has one.

## Outcome + scope

A native macOS app with a Swift theme file could not pass HE-UI-SOURCE: once its DESIGN.md held the spacing, rounded and layout groups, each length failed "missing from the token files", because Hard Eng reads token files only in Dart and CSS forms. Now the DESIGN.md to token-file compare (colours, lengths, font families, both ways) runs only when the project has a compared token file or a UI file in a language with a token reader. The languages with a reader are one list beside the readers. A reader for a language Hard Eng already judges (today Swift) is added there in one edit, and that ends the skip. A language Hard Eng does not judge at all (such as Kotlin) must first be judged, which also turns on the native rules for it. Non-goals: a Swift reader or a reader for any other language; any change for Dart or CSS projects; the DESIGN.md group rules, which stay required for every language.
Journeys: N/A — no product user journey; this is a check rule.

## Sources + coverage

Sources: the client thread report, read in full; the user's two decisions in this session, read in full; the task owner's brief, read in full
Reviewer: Claude Opus 5.5 second reader, 8 Dec; 5 points fixed, 3 accepted (see Verification)
Deliverables: None

- Report: the whole-project check fails a native macOS app for a missing `spacing` group, `rounded` group and `layout` group: In scope — A Swift project with no spacing group still fails on that group, and a Kotlin-only one is not compared
- Report: with those groups added (spacing, rounded and a layout with content_max), each DESIGN.md length fails "missing from the token files": In scope — A native macOS project with a Swift theme passes the whole-project UI check
- Report ask, read Swift theme files (`static let <name>: CGFloat = N` and enum or struct constants): Proposal — not built; the compare is skipped for every UI language with no reader instead; yes — user, "We support dart and CSS, can we not ignore others, or we might have to do for every single language, which is crazy" (this session, 2026-12-07)
- Report ask, or skip the token-file length compare when the theme is native Swift: In scope — A native macOS project with a Swift theme passes the whole-project UI check
- Report ask, ship a release and tell the client thread when it is on main: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); the builder does not push, so the task owner ships the release and sends the notice
- Report ask, keep public text generic with no app names: In scope — Logic: no client name in code, tests, plan or commits
- User decision 1, compare Dart and CSS only and skip other languages: In scope — A native macOS project with a Swift theme passes the whole-project UI check
- User decision 2, "no in the future Imight want to add more ygm": In scope — A reader for a language Hard Eng already judges is one edit to the reader list, and that ends the skip
- Brief, a CSS project with no token file still fails, and a Flutter app with Swift beside it is still compared: In scope — A web project with no token file still fails the compare, and a Flutter app with Swift files is still compared
- Brief, existing Dart and CSS cases unchanged: In scope — The existing Dart and CSS cases give the same results
- Brief, update the HE-UI-SOURCE rule text in one short phrase: In scope — The HE-UI-SOURCE rule text says the compare covers Dart and web UI code only
- Brief, the whole-project UI check no slower on a Dart and a CSS project: In scope — Logic: the whole-project UI check takes no more time on a Dart and a CSS project
- Brief, the real-project check, develop against head: In scope — Logic: real projects give the same whole-project UI lines on both sides, except new passes for a Swift theme

## Repository context

Owners: `.hooks/ui_tokens.py` (the token readers, the web list, the reader list `TOKEN_READER_SUFFIXES` with `has_token_reader`, `token_findings`, the compare and the DESIGN.md group rules); `.hooks/ui_whole.py` (`compared_token_file`, `ui_findings_whole`, the one call of the compare); `.hooks/plan_order.py` (reads the web list from its owner).
Same cause: a search of `.hooks/` for `token_findings(`, `compared_token_file` and "missing from the token files" finds one call, in `ui_findings_whole`; no other path runs the compare.
Single source: the languages with a token reader are one tuple in `.hooks/ui_tokens.py`, beside the readers; `compared_token_file` and the skip both ask `has_token_reader`, which reads it at call time. The web list moved there from `.hooks/ui_whole.py`, so it has one definition; `ui_whole` and `plan_order` import it. The old `.dart` test in `compared_token_file` is replaced, not copied.

## Decisions + authorization

Blockers: None
Decision: the skip reads the languages of the UI files under `ui_paths` and the compared token files, not the DESIGN.md `theme:` key: 1 of 18 installed local projects has a `theme:` key, while the UI file languages are known for every project with `ui_paths`.
Handoff: Approval
Authority: Autonomous — the user, "We support dart and CSS, can we not ignore others, or we might have to do for every single language, which is crazy" and "no in the future Imight want to add more ygm" (this session, 2026-12-07)

## Acceptance + steps

- [x] A native macOS project with a Swift theme passes the whole-project UI check → `tests/test_ui_token_languages.py::test_a_native_macos_project_with_a_swift_theme_passes_the_whole_project_ui_check`: before the fix exactly four lines, "the DESIGN.md length 2px (4px, 6px, 8px) is missing from the token files"; after it, no finding.
- [x] A Swift project with no spacing group still fails on that group, and a Kotlin-only one is not compared → `tests/test_ui_token_languages.py::test_a_ui_language_with_no_token_reader_skips_only_the_compare` `[swift]` and `[kotlin]`: before the fix each also gave the 4px and 8px length lines of its rounded group; after it, the spacing group line stays and no "missing from the token files" line is left.
- [x] A web project with no token file still fails the compare, and a Flutter app with Swift files is still compared → `tests/test_ui_token_languages.py::test_a_web_project_with_no_token_file_still_fails_the_compare` `[stylesheet0]` (only `.tsx` files) and `[stylesheet1]` (also a `.css` file that is no token file): the four length lines on both sides; `tests/test_ui_single_source.py::test_flutter_red_then_fixed` (its fixture holds `app/ios/Runner/Banner.swift` and still gives "a token colour #abcdef is missing from DESIGN.md") passes after the fix.
- [x] A reader for a language Hard Eng already judges is one edit to the reader list, and that ends the skip → `tests/test_ui_token_languages.py::test_a_reader_language_added_to_the_one_list_ends_the_skip_and_reads_only_the_theme_file` (`.swift` added to `TOKEN_READER_SUFFIXES` in `.hooks/ui_tokens.py`; the Swift values are written as `"2px"`, a form the current readers read): `[Sources/App/Theme.swift-expected0]` gives no finding, `[Sources/App/Spacing.swift-expected1]` (no theme-path Swift file) gives the four length lines. Before the move both failed (the list was not in `ui_tokens.py`). A private `.dart` test in `compared_token_file` fails only the Theme case; a private list in the skip fails only the Spacing case (each run once, then put back).
- [x] The existing Dart and CSS cases give the same results → `tests/test_ui_single_source.py::test_design_md_and_tokens_match` (CSS token files: the same colour, length and font family lines) and `tests/test_ui_single_source.py::test_flutter_red_then_fixed` (a Dart theme: the same token colour line) pass, with all 398 tests of the 13 files that name `ui_whole`, `ui_tokens` or `plan_order`; no test changed except `tests/test_ui_token_languages.py`.
- [x] The HE-UI-SOURCE rule text says the compare covers Dart and web UI code only → `.agents/skills/he/references/requirements.md` ("or, for Dart or web UI only, differing from token-file colours, lengths and font families"); the Reader quoted that the first wording, at the end of the parenthesis, could also limit the group rules, so the limit moved in front of the compare. `tests/test_skill_links.py` and the 9 test files that name the file pass; Biome `shipped-format` passes on 232 files.
- [x] Logic: no client name in code, tests, plan or commits → N/A — a search of the diff and the commit text from `e2daffa2e` for the client's app, folder, thread and PR names found 0 hits.
- [x] Logic: the whole-project UI check takes no more time on a Dart and a CSS project → N/A — timed, not a test: CPU time is the same on both sides within noise; wall time swings more between runs of one side than between the sides (Verification).
- [x] Logic: real projects give the same whole-project UI lines on both sides, except new passes for a Swift theme → N/A — a run on sealed copies, not a test: the same lines in the same order on all 18 projects; the Swift project with the DESIGN.md groups added goes from 9 length lines to none (Verification).

## Baseline + execution

Result: Passed
Evidence: Base develop `e2daffa2e`. The failing tests came first in their own commit (`5e01de6e3`) and failed on the base code: 4 failed, 1 passed (the web near miss, which passes on both sides). The Swift project gave exactly the four length lines and nothing else.
Execution: one builder; plan, failing tests, the fix, the rule text, the Reader, then the second reader's points (failing test `5f82d137a`: the two reader-list cases failed and the other 5 passed; fix `49290f4a0`). The first design (a Swift reader) was dropped by the user's decision before any code.

## Risks + recovery

A project whose UI is only in a language with no reader gets no DESIGN.md compare; its DESIGN.md group rules still run. A project whose `ui_paths` match no Dart or web file also gets no compare; the `ui_library` rules still fail it (no library, or a library that holds every judged UI file), so it cannot pass until the setting matches its files, and then the compare comes back. One real project has such a setting and gives the same lines on both sides. The only new skip in a Dart or web app needs `ui_paths` that hold Swift files only, which is a wrong setting. Known limit: Hard Eng judges no Kotlin file, so a Kotlin-only UI gets no compare and still fails the `ui_library` rule; no installed project has one. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Tests at `49290f4a0`: the 13 files that name `ui_whole`, `ui_tokens` or `plan_order`, `tests/test_ui_token_languages.py` among them, 398 passed (336 in the 11 files before `plan_order` changed); the 9 files that name `requirements.md` plus `tests/test_skill_links.py`, 1,080 passed on the first rule wording and 1,080 on the final one. `ruff format` and `ruff check` on the changed Python files, and Semgrep `performance.yaml` and `python.yaml` on the 3 changed hook files, passed; Biome `shipped-format` passed on 232 files. Real projects, rerun at `49290f4a0`: the whole-project UI check (`ui_hits`, as `check` runs it) on sealed copies of the 18 installed local projects with a DESIGN.md, one fixed order, develop `e2daffa2e` against head; the same lines in the same order on all 18. The Swift project's copy with the three DESIGN.md groups added: develop 9 lines, each "the DESIGN.md length Npx is missing from the token files" (2, 4, 5, 6, 7, 8, 10, 12 and 14); head no line. At head the compare runs on 15 of the 17 projects with `ui_paths`; it is skipped on the Swift-only project and on one Flutter project whose `ui_paths` match no file and whose DESIGN.md has no front matter (39 lines on both sides). Time, all under `nice -n 15` beside a client's runs (load average 120 to 330): fresh processes, the whole-project UI check of a Dart and a CSS project, sides in turns, develop-head-head-develop then head-develop-develop-head. Dart, CPU ms: develop 610, 623, 530, 574; head 622, 614, 571, 531. Dart, wall ms: develop 3,157, 2,541, 924, 1,426; head 3,934, 3,514, 1,472, 973. CSS, CPU ms: develop 1,522, 1,647, 1,576, 1,437; head 1,564, 1,670, 1,555, 1,518. CSS, wall ms: develop 4,807, 2,498, 3,743, 3,658; head 5,970, 7,329, 2,192, 3,930. In the first round head ran in the middle slots and was slower in wall time; in the reversed round it was not. Both versions in one process (minimum of 25 timings): `token_findings` on the CSS project 32.5, 29.6 and 28.9 ms on develop, 34.3, 29.4 and 29.1 ms on head; `compared_token_file` over every owned file the same within noise. Added work: the skip test stops at the first Dart or web file (0.20 to 0.24 µs); a full scan, only on a skipped project, takes 15 to 79 µs. Claude agent case `routine-ui-edit-skips-research --judge` (a web app with DESIGN.md and a token stylesheet) at `402999c54`: PASS; its 13 actions never opened the HE-UI-SOURCE paragraph. Second reader, accepted with no change: the only new skip in a Dart or web app needs `ui_paths` that hold Swift files only (Risks); PR text privacy is the task owner's step; the Complete check runs every static gate. `check --base origin/develop --plan-stage Complete` runs once on this commit; its result is in the builder's report. Not checked: an agent run that reads the changed rule text (no case reads it); the Codex case (usage limit until 10 Dec 08:44); the update replay and the `update-pr` check path on the real projects (the brief asks for the whole-project UI check only); the independent review (the task owner starts it).
E2E: N/A — check rule with no user journey; the tests drive the real whole-project UI check.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: Escaped bug: the DESIGN.md compare asked for token files in every UI language, but the token reader reads only Dart and web forms, so a Swift-only project could not pass. The gate that should have caught it is the HE-UI-SOURCE tests: they held Dart, CSS and a Flutter app with a Swift file, but no project whose UI language has no reader. `tests/test_ui_token_languages.py` now holds a Swift-only and a Kotlin-only project and fails on `e2daffa2e`; its add-a-language test pins the one reader list in `.hooks/ui_tokens.py` that both the theme-file test and the skip read, and fails if either keeps its own list.

Delivery target: Merge
Delivery: Pending — required remote proof.
