# Remove the two video skills

Status: Complete

## Outcome + scope

Hard Eng no longer ships the `marketing-video` and `product-walkthrough-video` skills, and an update removes them from an installed project. Non-goals: changing any check, changing what PR evidence the ship step accepts (an image or a video still counts), changing the Flutter recorded-proof guide, and changing the `Deliverables:` plan line, on which a project can still name a video that it makes with its own tools.

## Sources + coverage

Sources: N/A — the maintainer's request in session is the only source; checked directly against every tracked file that names either skill.
Deliverables: None

## Repository context

Owners:
- `.agents/skills/marketing-video/` and `.agents/skills/product-walkthrough-video/` held the two skills; `.claude/skills/marketing-video` and `.claude/skills/product-walkthrough-video` were their links.
- `.agents/skills/e2e/SKILL.md` owns the route for recorded proof of a web journey. It pointed at the walkthrough skill.
- `README.md` owns the list and count of the bundled skills.
- `.hooks/update.py` (`update_plan`) owns what an update removes from an installed project: every shipped file of the installed release that the new release no longer ships, and the link of each removed skill.
- `.agents/skills/.gitignore` (new) owns the ignore rules for what is left of a removed skill's folder. It ships with the skills, so an update installs it like any other shipped file and the update proof covers it.

Same cause: N/A — this is a removal on the maintainer's decision, not a fix of a fault.
Single source: The names of the two skills. Searched every tracked file outside the two folders for `product-walkthrough`, `marketing-video`, `Product Walkthrough` and `walkthrough video`: `.agents/skills/e2e/SKILL.md` (two route lines and two link lines, changed), `README.md` (the count and one table row, changed), `tests/test_scaffold_replay.py` (one test edited a lock file of a removed skill; it now edits a file of a skill that stays). `features/skill-script-paths/PLAN.md` is the record of a finished change to one of the skills and stays as history. `.agents/skills/he/references/requirements.md` and `tests/test_plan_coverage.py` use "a walkthrough video" as an example of a client deliverable; they name no skill and stay. No hook, gate or workflow names either skill. The proof that an update removed a skill (deleted files, no folder, no link, other skills kept) lives once in `tests/conftest.py` (`assert_skill_removed`); the older test in `tests/test_updates.py` and the new test both call it. The list of a checkout's skills (a folder, or a link to one, also a broken link) lives once in `tests/conftest.py` (`skill_folders`); the four loops in `tests/test_skill_links.py` and `tests/test_skill_routing.py` call it. It leaves out a folder that git ignores → `tests/test_skill_links.py::test_a_leftover_folder_that_git_ignores_is_not_a_skill_and_a_broken_link_still_is`.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session to remove both video skills because they are not needed.
- Review declined: .agents/skills/.gitignore:1 a project that already tracks its own `.agents/skills/.gitignore` gets `already differs; ask before replacing it` and the update stops :: that refusal is the existing rule for every file that Hard Eng starts to ship at a path where a project has its own file (`scaffold_changes` in `setup.py`). It is loud, it names the file, and it changes nothing in the project. A silent merge of two ignore files would decide for the project which of its rules still hold. How the owner frees that path is a decision in that project, on its base branch, as for any other shipped file that meets a project file; this plan gives no recipe for it.
- Review declined: tests/test_skill_links.py:286 the test still passes when the command scan opens a leftover folder before it drops the files :: the check depends on the list that the scan returns, and the test proves that list. Opening a leftover folder costs time on one developer machine and changes no result. A test that counts folder reads would fix how the scan is written, not what it returns.

## Acceptance + steps

- [x] The two skill folders and their two links are gone, and every link in the skills that stay resolves → `tests/test_skill_links.py::test_distributed_skill_links_resolve`.
- [x] The web route for recorded proof names the runner's own video or trace of the same test, and no route offers a polished video → `tests/test_skill_links.py::test_distributed_skill_links_resolve` and `tests/test_skill_routing.py`.
- [x] An update to a release that no longer ships a skill removes that skill's files and its link from an installed project, in the update commit, and keeps the other skills → `tests/test_scaffold_replay.py::test_update_removes_a_skill_that_the_new_release_no_longer_ships`.
- [x] A project that ran the recorder skill's setup keeps a clean checkout after the update: the packages and recordings in the removed folder stay on disk and out of git, and the update still passes the update proof → `tests/test_scaffold_replay.py::test_files_that_a_removed_skill_hid_stay_hidden_after_the_update`.
- [x] The proof of an update still holds after a project restores, by hand, a shipped skill file that it had edited → `tests/test_scaffold_replay.py::test_update_that_restores_edited_skill_files_is_proven`. This test edited a file of a removed skill; it now edits a file of a skill that stays.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop`, the `Hard Eng` and `Canary` workflows passed.
Execution: One session in one worktree: removed the two folders and the two links, changed the route in the test skill and the README list, moved one test to a file of a skill that stays, added the update test, then ran the focused suites, the quick and static checks, the Complete check and `challenge`.

## Risks + recovery

- An installed project that edited a file of one of the two skills gets the existing refusal `Local scaffold edit in <file>; preserve it and ask before updating`. That is the existing rule for every removed file, and it stays.
- A project that used the walkthrough recorder for recorded web proof must now record with its own test runner. No check asked for that recorder, so no check gets weaker.
- The recorder skill had its own `.gitignore` for `node_modules/` and `artifacts/`, which its setup filled. The update removes that file with the skill. Without a replacement, those files would show as new untracked files in a project with no wider ignore rule, and the update proof would fail there. Hard Eng now ships `.agents/skills/.gitignore`, which keeps what is left of the two removed folders out of git. Nothing on disk is deleted, because the folder can hold recordings; the file's first line tells the reader to delete the folder when it is not needed.
- A later skill with one of the two old names would be ignored by that file. Its author would see that on the first `git add` in Hard Eng's own repository.

Recovery: revert the commit on `develop`; the next update gives the two skills back to installed projects.

## ux_reference

N/A — the change removes skill files and edits Markdown; it has no user interface.

## Verification

Result: Passed
Evidence: `pytest` on the ten files for updates, setup, install, skill links, skill routing, plan coverage, hook setup and change size: 406 of 406 pass (399 in the full run, then the 6 skill tests that failed there pass after their fix, and one new test: 19 of 19 in their two files, also with a real leftover folder in the checkout that holds a package README with a dead link and an unknown command). Red proof for the leftover files: with the two rules taken out of `.agents/skills/.gitignore`, `test_files_that_a_removed_skill_hid_stay_hidden_after_the_update` failed, because the update proof refused the checkout; with the rules, it passes. The test for a dropped skill passed on its first run, because `update_plan` already removes each file that a release stops shipping; it names the case and is not a red-first fix.
E2E: N/A — no interactive journey; the update test runs a real update between two real git repositories.
Real service: N/A — the change calls no outside service.
Retro: This is a removal on the maintainer's decision, so there is no fault to learn from in the request itself. Two points came out of the work. First, the update already removed a dropped skill and its link, but no test named that case; one test names it now. Second, round 1 of `challenge` showed that a removed skill can leave files behind that only its own `.gitignore` kept out of git. A first fix moved those rules into the project's root `.gitignore`; that broke the update proof, which accepts only files that the release ships. The fix that stayed is a shipped `.agents/skills/.gitignore`. Its tests then showed that four test loops read every entry of the skills folder as a skill; they now share one helper, `skill_folders`, which still reports a broken submodule link. Round 1 also showed that one acceptance line said more than its test proves; the line now says what the test proves. Round 2 showed that a Hard Eng checkout that once ran the recorder keeps an ignored leftover folder, and the skill tests counted it as a skill with no `SKILL.md`. `skill_folders` now leaves out a folder that git ignores, and a new test proves that a broken link is still reported. Round 2 also asked to merge the shipped ignore file into a project's own file at that path; that is declined above, because the existing refusal is the rule. Rounds 3 to 5 each found a hole in a step-by-step way out that the decline had named for that case. The decline needs its reason, not a recipe for a project state that only its owner can see, so the recipe is gone. Round 6 showed that the link scan and the command scan still walked into the packages of such a leftover folder, where a package README with a dead link failed the link test. The link scan now walks only the folders that `skill_folders` returns; the same test proves that with a package README that holds a dead link. Round 7 showed that the command scan still opened the leftover folder before it dropped its files; it now starts at each skill folder, and on this repository it returns the same 57 files as before. The test proves the list that the command scan returns, not which folders it opens.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
