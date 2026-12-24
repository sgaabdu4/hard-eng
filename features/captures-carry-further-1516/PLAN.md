# Captures carry further: repository files, comment edits of the capture tool, design text, and a stale server (#1516, #1517)

Status: Complete

## Outcome + scope

A capture stays valid over a change that gives it nothing new, and does not count when the server shows another build. Non-goals: a base capture that stays valid over backend, package or asset files; a map from a page to its files; places 1 and 2 of #1516.
Journeys: N/A — no person uses a screen here; an agent runs `browser capture` and reads the check text.

## Sources + coverage

Sources: issue 1516, read in full; issue 1517 with its comment, read in full; the coordinator's brief, read in full; the coordinator's list of open parts, read in full; the plan of the earlier change for these issues, read in full
Reviewer: a second reader still reads it; the coordinator thread does that at the end.
Reader: a second hostile reader found five ways in which a changed file that the app can read kept a capture (a link to it, a `yaml` fence of another form, a design file that a build file or a pattern loads, other kinds of build file) and two unclear rule lines; each is repaired with a test row, or named under Risks.
Deliverables: None

- #1516 place 3, a base capture after a rebase, the safe half: In scope — a commit that changes only repository files at their usual place keeps a capture
- #1516 place 3, backend, package, config and asset files: Later — user (the owner's coordinator), the list of open parts of 24 December 2026, row for place 3: only the safe half is built and the rest is a note
- #1516 place 4, a change to a capture tool file: In scope — a commit that changes only a comment or a docstring of a capture tool file keeps the capture
- #1516 place 5, an edit of DESIGN.md or UI-LIBRARY.md: In scope — an edit of DESIGN.md outside its front matter and fenced yaml blocks, or of UI-LIBRARY.md, keeps a capture
- #1517 point 2, a server that still serves an older build: In scope — With `browser.build_meta` set, a page that shows another build gives no image and no record
- The rule text of HE Ship for the new changes and the setting, and its agent case (in the rule-text branch): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1516, "Each narrower rule needs a near-miss test": In scope — a change of the code of a capture tool file, in the page script or in the Python around it, refuses the carried capture

## Repository context

Owners: `.hooks/capture_fresh.py` (which files can change a screen, whether a record counts at a commit); `.hooks/capture_inputs.py` (what a record read and ran); `.hooks/ui_measure.py` and `.hooks/browser_states.py` (the two places that write a record); `.hooks/browser.py` (`shoot_page`, which keeps an image); `.hooks/ui_scale.py` (the one reader of DESIGN.md in a capture)
Same cause: the earlier change for #1517 and #1516 added `app_loaded`, the search for a file that only its name makes screen-neutral, and it helped. This change gives the new neutral files to the same search. The other places of #1516 are places 1 and 2, done there.
Single source: "can this file change the screen" stays in `capture_fresh.screen_changes`; the record's own inputs are written by `capture_inputs.recorded_inputs`, which both record writers call. Searched `.hooks` for `engine_pins`, `screen_neutral`, `design_scale` and `TAKING_FILES`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover of 23 Dec 2026 orders the fix of #1517 and #1516, their review and their merge into `develop`, and says "Decide design questions yourself".
Decision: place 3 takes a closed list of files that no build and no server reads by custom, each only where its tool reads it: `.editorconfig`, `.mailmap`, `.prettierrc`, `.prettierrc.json`, `.prettierignore`, `.eslintignore`, `.vscode/` and `.idea/` at the repository root; `CODEOWNERS` there, in `.github/` or in `docs/`; `renovate.json` there, in `.github/` or in `.gitlab/`; and `.github/dependabot.yml`. A license or notice file is not in it, because an app can show one. The rest of `.github/` and the pre-commit config stay out, because the check already refuses a setup file that can change a page. A name search alone cannot prove that a file is not loaded: a framework loads pages, migrations, settings, assets and packages with no name. So the search is only a second guard on the list, and a file under `ui_paths` is never in it. For a file in `.vscode/` or `.idea/` it searches the folder name, because a pattern loads with no file name.
Decision: the search also reads `*.json`, `*.yml`, `*.yaml`, `*.toml`, `Dockerfile*`, `*.sh` and `Makefile`, which can copy a file into a build. A name there does not count for a test-named file, because these files name tests to run them. A tool's own settings file (the repository files above, the tools' settings, `.agents/`, `.claude/`, `.codex/`) counts for nothing, because it can name itself or its tool.
Decision: a file that a link of the head, or of a dirty checkout, reaches is a screen file, as the link's target or inside its target folder, since the app reads it under the link's name. A link that a Hard Eng update writes does not count.
Decision: a record stores a hash of the text of all capture tool files that ran, not of the page script alone. The Python side picks, filters and names values, so an equal page script does not prove equal values. A later check reads these files at the commit of the record with one `git cat-file --batch`, which must give the same hash, and compares their code with the head without comments, docstrings and layout. The answer is kept by the hash of what ran and the head. So a capture parses no file.
Decision: the new hashes and their rules have their own module, `.hooks/capture_inputs.py`, because `capture_fresh.py` is near the file size limit. It writes record fields and takes no part in a picture, so it is no capture tool file, and the test of that list names it.
Decision: a record stores a hash of the front matter and the fenced `yaml` blocks of DESIGN.md. The front matter holds each value that the capture hands to the page script; today's capture reads no fenced block. The design.md format also lets tokens stand in such blocks, so a build can make theme files from them, and they are in the hash. The other text is prose. With no front matter, or with a fence line that names yaml and that the block pattern does not take (in a list item, in a quote, `{.yaml}`), the hash covers the whole file.
Decision: no capture reads UI-LIBRARY.md, so only a record with these new fields carries over its edit.
Decision: DESIGN.md and UI-LIBRARY.md are stale on the base at each edit, so their rule is strict: they carry only when no tracked file, other than Markdown, Hard Eng's own files and dependency folders, names one of them or holds a Markdown pattern (`*.md`, `".md"`, `UI-*`, `../*.`). One `git grep` of the head answers it, only when one of them changed. A test file counts too.
Decision: the setting is `browser.build_meta` in `hard-eng.gates.json`, the name of a meta tag whose content is the commit id, whole or its first 7 characters or more. An older release ignores a key that it does not know under `browser`.
Decision: with the setting, a page served over HTTP that shows no such tag is refused, because a server from before the tag would pass. A `file:` page with no tag passes, so an HTML mock still works.
Decision: the build check is part of the capture, not of the later check, so a record needs no new field for it and a record from before the setting counts as before.

## Acceptance + steps

- [x] Regression: a commit that changes only a comment or a docstring of a capture tool file keeps the capture → `tests/test_capture_carry.py::test_a_comment_edit_of_a_capture_tool_file_keeps_the_capture`; fixed files `.hooks/capture_fresh.py` and `.hooks/capture_inputs.py`
- [x] Logic: a change of the code of a capture tool file, in the page script or in the Python around it, refuses the carried capture → `tests/test_capture_carry.py::test_a_code_edit_of_a_capture_tool_file_refuses_the_carried_capture`
- [x] Logic: a capture tool file under `ui_paths`, and a record with no code hash, are judged as before → `tests/test_capture_carry.py::test_a_comment_edit_still_refuses_where_the_rule_cannot_hold`
- [x] Logic: no capture tool file reads its own docstring → `tests/test_capture_carry.py::test_no_capture_tool_file_reads_a_docstring`
- [x] Logic: an edit of DESIGN.md outside its front matter and fenced yaml blocks, or of UI-LIBRARY.md, keeps a capture → `tests/test_capture_carry.py::test_a_design_text_edit_keeps_the_capture`
- [x] Logic: a changed value of DESIGN.md, a design file that app code names, one under `ui_paths`, and a record with no design hash refuse the carried capture → `tests/test_capture_carry.py::test_a_design_edit_that_can_change_the_capture_refuses_it`
- [x] Logic: a changed value in a fenced yaml block of DESIGN.md refuses the carried capture, and prose beside the block keeps it → `tests/test_capture_carry.py::test_a_value_in_a_yaml_block_of_the_design_file_refuses_the_carried_capture`
- [x] Logic: one Git process reads the capture tool files of a commit → `tests/test_capture_carry.py::test_the_capture_tool_files_of_a_commit_are_read_with_one_git_process`
- [x] Logic: a commit that changes only repository files at their usual place keeps a capture, also a base capture after the base moved → `tests/test_capture_carry.py::test_a_repository_file_change_keeps_the_capture`
- [x] Logic: a backend, package, asset or license file, a repository file at another place, one that app code or a build file names, and one under `ui_paths` refuse the carried capture → `tests/test_capture_carry.py::test_a_file_that_the_app_can_load_refuses_the_carried_capture`
- [x] With `browser.build_meta` set, a page that shows another build gives no image and no record → `tests/test_capture_build_stamp.py::test_a_page_of_another_build_gives_no_capture`
- [x] With the setting, a page that shows the commit of the checkout, and without it any page, is captured as before → `tests/test_capture_build_stamp.py::test_a_page_of_this_build_is_captured`
- [x] Logic: with the setting, a `file:` page with no tag passes and an HTTP page with no tag is refused → `tests/test_capture_build_stamp.py::test_only_a_file_page_may_show_no_build`

## Baseline + execution

Result: Passed
Evidence: On the base of this change, the new tests of each part failed before its fix: a comment edit of a capture tool file, an edit of DESIGN.md prose, a change of a license file and a page of another build were all judged as before.
Execution: One builder. Order: this plan, then for place 4, place 5, place 3 and #1517 a red test and its fix, then the record of the results. A new session with no context reviews through `challenge`.

## Risks + recovery

- A build can read DESIGN.md through a script that no code file names, and write a theme file that Git ignores. The token check keeps DESIGN.md and the token files equal, so a change of a value needs a change of a token file, which refuses the capture.
- The build tag proves the commit that the server started from, not that it reloaded each later edit.
- The build tag is read from the page. A script that the server, the browser or a service worker keeps from an earlier build can still run under a new tag.
- A build file that lists a Markdown or repository file, such as the `files` list of `package.json` with README.md or a workflow that names `.editorconfig`, makes each edit of it stale.
- For a Markdown file other than the two design files, and for a repository file, a build step in another kind of file, such as a `*.bash` or `*.mk` file, is not searched, and a pattern that names no file, such as `*.json` for `renovate.json`, is not seen.
- A tracked file that names DESIGN.md, also in a comment, or that holds `".md"`, keeps each edit of it stale.
- A value in a `json` block or a table of DESIGN.md is prose here, so its edit keeps the capture.
- A link that Git ignores, and a reader that builds a design file name from parts, are not seen.
- A link to a file that is neutral, such as `CLAUDE.md` to `AGENTS.md`, makes each edit of that file stale.
- Two older test rows changed with the rules: the design file test now changes a front matter value and names only DESIGN.md, and the capture tool list test names the new module.
- The change edits capture tool files. An update that brings it makes each older capture stale one time.
- An app can read a design file with a pattern that names no Markdown, such as `glob("../*")`, or build the name from parts. Such an edit keeps the capture.
- Recovery: revert the commits. An older release ignores the new record fields and the new setting.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On the branch over the base of this change. 71 test files that read the changed code gave 2330 passed and 6 failed. Three failures were the existing test of setup files that can change a page; the list of repository files was narrowed, and the two files with those rules then gave 169 passed. Three failures are `tests/test_tool_environment.py::test_check_passes_the_cache_to_all_uv_descendants`, which fails the same way on the base. `red_proof.py` against the base of this change: `order: None`, `bad: 0`. `check --static` passed and `check --quick` on its base had only the open plan. `check --shard rest` failed only on `source-freshness` (this machine may not read other repositories), `secrets-history` (commits of another branch in the same Git folder) and two late Regression rows of earlier plans of this group, which the compare with `origin/develop` causes. `hook_work.py` on its base: for stop, pre-push, session, guard and guard-sibling, the counts are not above the base and the CPU difference is inside the control band. A last reader with no context attacked the four joined changes: each earlier hole is closed, and what it found new is repaired with a test row or named under Risks. `hook_work.py` on the joined branch: for stop, pre-push, session, guard and guard-sibling the counts are not above the base. The 209 test files that name a module of the four joined changes gave 8,595 passed and 18 failed: 16 fail the same way on the base, one passes when run alone, and one showed a Git command too many for a change of plan files, which is repaired; the capture test files then gave 327 passed.
Not checked: the whole test suite, a real app with a dev server, and a real agent run of the case `capture-carries-further`, which is owed, as is the Writing Great Skills read of the changed rule text. A second reader then read the branch, and its points were repaired over the base of this change, each with a test row in a test commit: the 14 test files that name the repaired modules, the agent cases or the capture rule gave 567 passed; after a later change of one test row, `tests/test_capture_carry.py` gave 132 passed. `ruff`, `pyrefly`, `check --static` and `check --quick` on its base passed, and `red_proof.py` against the base of this change gave `bad: 0`. `check --shard rest` and `hook_work.py` were not run again after the repair. The repair of the second reader's points, again over the base of this change: the 14 test files that name the changed modules gave 604 passed and 1 failed, the test of the hook files that the dirty flag of a capture reaches, which now also reaches the link check; with that file in its list, `tests/test_capture_carry.py` and `tests/test_capture_freshness.py` gave 245 passed. A dirty checkout with a neutral changed file starts one `git ls-files` for the links. `ruff`, `pyrefly`, `check --static`, `check --quick` on its base and `red_proof.py` (`bad: 0`) passed again. The independent review through `challenge` is still owed.
E2E: N/A — no user journey; the tests run the capture record, the checks and the browser command.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — the product calls no model.
Retro: the first form of the repository file list made setup files neutral → `tests/test_base_capture_counts.py::test_a_setup_file_that_can_change_a_page_refuses_the_carried_capture`. A process cache for the code hash failed the `security` gate → the gate itself. `capture_fresh.py` passed the size limit → `check --static`. A pattern over a folder loaded a file with no name → `tests/test_capture_carry.py::test_a_file_that_the_app_can_load_refuses_the_carried_capture`. A file name counted as neutral at any place, and a license file, which an app can show, was on the list → the same test.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
