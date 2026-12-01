# Let an update remove a skill link when its checkout is reached through a linked folder

Status: Complete

## Outcome + scope

An update that removes a skill passes when the checkout that it works in is reached through a linked folder, as the temporary folder of macOS is (`/var` is a link to `/private/var`). The delete side of an update refuses a file that it would reach through a linked folder. Non-goals: changing what counts as a local edit of a skill link (a link that points anywhere else is still refused), changing where the update makes its temporary checkout, and repairing an updater that is already installed, which this release cannot reach because the installed updater is the code that runs the update.

## Sources + coverage

Sources: N/A — one report from an installed project is the only source; reproduced directly with the released revisions and checked against `.hooks/update.py` and `.hooks/hook_chain.py`.
Deliverables: None

## Repository context

Owners:
- `.hooks/update.py` (`update_plan`) owns the decision that a removed skill's link under `.claude/skills/` is Hard Eng's own link and may go, or is a local edit and stops the update.
- `.hooks/hook_chain.py` (`is_own`) owns the decision that a linked hook is Hard Eng's own.
- `.hooks/update_drops.py` (`dropped` and `reach`, new) owns which files an update deletes when a release stops shipping them. It deletes nothing through a link and it retires no link by itself. `update_plan` held this loop before; it moved out so that the plan function stays under the complexity limit and the file under 1000 lines. `contained` and `retired_parent` in `update.py` answer whether a path is reached through a linked folder and whether that link is one of Hard Eng's own retired links. `update_plan` alone decides which retired links an update removes, as before: those behind which the new release still ships a file. The write side of an update already refuses a linked path (`validate_destinations` in `setup.py`).
- `.hooks/update_runner.py` (`candidate_worktree`) makes the temporary checkout in which the background update and `update-pr` run. It names the folder as `tempfile` gives it, which on macOS starts with `/var`.

Same cause: Both owners compared a real path (`link.resolve()`) with a plain path built from the checkout root (`root / ...`); both now build that path from `root.resolve()`. The two agree only when no folder above the checkout is a link. The removed-skill branch of `update_plan` had no earlier fix; it first ran for every installed project with the release that removed two skills, and failed on macOS with `Local skill link differs`. Searched `.hooks/`, `setup.py` and `new_project.py` for every comparison of a `resolve()` result with a path built as `root / ...`: these two places, both fixed here. In the files of the update's own path (`update.py`, `update_runner.py`, `update_pr.py`, `hook_chain.py`, `agent_hooks.py`, `setup.py`), every other `resolve()` comparison gives both sides their real path: `prepare_skill_links` and the git-root check in `setup.py` (its root is `args.repository.resolve()`), `old_generation_files` in `update.py`, and the three `is_relative_to` checks in `hook_chain.py` and `agent_hooks.py`. Comparisons in files outside the update's path were not traced one by one.
Single source: N/A — the change adds no rule, value or text; each of the two checks keeps its one owner.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session to fix Hard Eng where an installed project shows that it is wrong, and to keep every rule strict.
- Review declined: tests/test_scaffold_replay.py:160 .hooks/update_drops.py:24 .hooks/update.py:908 the update that replaces a tracked old skill link with real files is not accepted by the update proof, because the proof does not list the removed link's own path; with one file dropped and the cache present, this change lets that update commit where it crashed before :: probed on the code before this change and on this change, with a tracked old skill link, a release that drops nothing or one file, and the cache present or absent. In seven of the eight runs the update commits, the diff holds the removed link, and the proof answers no; the two codes agree in each of those. So the proof has refused every update of such an old install since before this change, with or without a dropped file. The eighth run is the old code with one file dropped and the cache present: it queued the file behind the link for deletion and then crashed in `git add` on a path that no longer existed, with no message that names the cause. This change does not queue that file, so that run now ends like the other seven. That is one crash fewer and no new kind of result. The proof fails closed in all of them: the update is treated as an ordinary change and gets the project's full checks, and nothing is skipped or lost. Teaching the proof to accept a removed old link is a change to the proof itself, with its own tests, and does not belong in a fix for a path comparison and a delete guard.

## Acceptance + steps

- [x] An update to a release that no longer ships a skill removes the skill's files and its link when the checkout is reached through a linked folder, and still when it is reached by its own path → `tests/test_scaffold_replay.py::test_update_removes_a_skill_that_the_new_release_no_longer_ships`.
- [x] An update deletes nothing in the cache behind one of Hard Eng's retired links. When the skill still ships, the update retires the link, as before, writes real files in the checkout and leaves the dropped file in the cache. When the whole skill is dropped, nothing retires the link, so the update stops before it writes and the installed revision stays; it stops the same way in a checkout where the cache is absent and the link leads nowhere → `tests/test_scaffold_replay.py::test_an_update_never_deletes_in_the_cache_behind_a_retired_link`.
- [x] A linked hook that points at this checkout's own `.hooks/hard-eng.py` is Hard Eng's own when the checkout is reached through a linked folder, and a file that is not a launcher is still not → `tests/test_hook_chain.py::test_a_linked_hook_is_own_when_the_checkout_is_reached_through_a_linked_folder`.
- [x] A link that leads out of the checkout still stops the update before it writes, and the files behind the link stay: a `.claude/skills` link that the project pointed at a shared copy, a skill folder that is itself a link to a shared copy, and a folder inside a skill that is a link to a shared copy → `tests/test_scaffold_replay.py::test_a_skill_link_that_the_project_changed_still_stops_the_update`.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`e68a21fbc`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session in one worktree: reproduced the report with the released revisions, wrote the two failing tests, changed the two comparisons, ran the update and hook suites, the quick and static checks, the Complete check and `challenge`.

## Risks + recovery

- An installed project on macOS that still has the earlier updater cannot take this or any later release through its temporary checkout, because its own updater makes the comparison. The way through is to give that one update command its temporary folder by its real path: `TMPDIR="$(cd "${TMPDIR:-/tmp}" && pwd -P)"` in front of the command. That was run on the real case and it updated. The PR text and the release text carry this line.
- Only the checkout root gets its real path (`root.resolve() / ...`), as `old_generation_files` already does. The skill folder below it does not: a skill folder that is a link to a shared copy must not count as the checkout's own, because the update deletes the removed skill's files and would delete them in the shared copy.

- The delete side of an update had no guard against a linked folder, on any system: a shipped file inside a folder that a project linked to a shared copy was deleted in the shared copy when a release stopped shipping it. The update now refuses such a file with `<file> is reached through a linked folder; preserve it and ask before updating`, before it writes. A file behind one of Hard Eng's own retired links is not deleted either, because it can sit in a cache that other checkouts share. Where the update already retires that link, because the release still ships a file behind it, the link goes first and the cache keeps the dropped file. Where nothing retires the link, because the release dropped the whole skill, the update stops with the same message. Before this change the update deleted the files through the link in that case.
- Older and not changed here: the update proof does not accept an update that swaps a tracked old skill link for real files, so such an update is treated as an ordinary change. A probe showed the same answer before and after this change.
- An old install that still has such a link and meets a release that drops the whole skill must remove that link in the project before the update passes. The update does not remove it, because a removed link at a path that Hard Eng no longer ships is not a change that the update proof accepts, and the proof stays as it is.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — Python hook logic in `.hooks/` has no user interface.

## Verification

Result: Passed
Evidence: Real case before the fix: on a scratch copy of an installed project, the real update to release `44a99dd6f` in a temporary checkout under `/var/folders` failed with `Local skill link differs: .claude/skills/product-walkthrough-video`. With the one changed line of `update_plan` put into that project's own updater, the same update passed: `Updated Hard Eng to 44a99dd6f`. Red proof: both new tests failed before the fix, the update test with `ValueError: Local skill link differs: .claude/skills/client-report`. After the first fix: `pytest` on the ten update and hook test files passed 310 of 310. After the narrowed fix: `pytest` on six update and hook test files passed 227 of 227. After the delete guard: `pytest` on eleven update, install, setup and hook test files passed 489 of 489. After the move into `dropped`: `pytest` on twelve update, install, setup, hook and capture test files passed 532 of 532. After the last narrowing: `pytest` on the same twelve test files passed 534 of 534. The real case passed again with the narrowed line.
E2E: N/A — no interactive journey; the update test runs a real update between two real git repositories.
Real service: N/A — the change calls no outside service.
Retro: The check for a removed skill's link was written and tested only with a checkout that is reached by its real path, as pytest's temporary folders are. The real update works in a folder that `tempfile` names, and on macOS that name goes through a link. The branch then ran for the first time for every project when a release removed two skills, and it failed on macOS. The update test now runs both ways, so Linux CI covers the linked case too. For a later change to the update: a test of the update must reach its checkout the way the real update does. Round 1 of `challenge` showed that the first fix, which gave the whole skill path its real path, let the update delete files in a shared copy behind a linked skill folder; a new test reproduced that, and the fix now gives only the checkout root its real path. Round 1 also showed that one acceptance line cited a test that never changes a link; the line now cites a test that does. Round 2 showed the same loss one level down: a linked folder inside a skill. That fault was older than this change and not tied to macOS: the delete side of an update never looked for a linked folder, while the write side did. A test reproduced it, and the delete side now uses the existing `contained` check. Round 3 showed that the exception that the guard made for Hard Eng's own retired links kept the same loss for an old install whose skill is a link to a shared cache; a test reproduced that too. The delete step now lives in one function that never deletes through a link. Round 4 showed that my first answer to round 3, which let the delete step retire such a link by itself, made an update that the update proof rejects, and that it passed in silence where the link leads nowhere. The delete step now retires nothing: a file behind a link that the update does not already retire stops the update, whether or not the link leads anywhere. For a later change: a new kind of write in an update must be shown to the update proof in a test before it is kept, and a guard must not depend on whether the thing behind a link happens to be present.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
