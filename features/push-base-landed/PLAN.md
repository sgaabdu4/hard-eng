# Check a reused branch only for what it adds to the base

Status: Complete

## Outcome + scope

The pre-push check of a branch whose name was used before, and whose earlier tip already landed on the base branch by a merge commit, now checks only what the push adds to the base. Before, it compared the push with the old remote tip of the branch. After a merge commit that tip stays in the history of the base, so the range held every task that was merged since. A Hard Eng update that changed no screen was then asked for screen captures and a design review at its own commit, because other tasks in the range had changed screens. `update-pr` hits this on every update of a project that merges with merge commits and keeps the merged branch on the remote, since the updater always pushes the branch `hard-eng/update`. Non-goals: what a push must prove, the screen evidence check, and the update flow itself. No rule is looser: every commit that the push adds to the base is still checked.

## Sources + coverage

Sources: a report from an installed project, read in full: `update-pr` refused to push twice, first for a missing measured capture and then for a missing look record, on an update commit that changes only Hard Eng's own files. The code of `push_base`, read in full, and a reproduction of both refusals in a throwaway repository. For the CI repair: the logs of the two failed `new project (scaffold-opennext)` checks of this PR, the advisories GHSA-6jpm-p5cq-9q44 and GHSA-37g9-w4hg-h9qr as OSV serves them, and the npm registry entries of the packages named below.
Reviewer: a subagent that saw only the sources of the CI repair, the plan and the two changed files compared them, in two reads. It confirmed both advisories, their times and fixed releases, the chain of packages, the pins and the changed files. Its first read found the text loose in four places, corrected now: the time before the run, the second range of the terser advisory, the wrapper release that first has a fixed terser, and the condition for an override to go. It named two risks with no line, which have lines now, and asked for proof that a new project obeys the override, which the real scaffold gives. Its second read found the proof cited from the wrong run and two runs that had stopped early left out; the Verification text now names each run and what it showed. The first part of the plan has one source.
Deliverables: None

- A branch that landed by a merge commit is checked from the base: In scope — Push base ignores an update branch that landed by a merge commit
- A branch pushed again before it lands keeps its narrow range: In scope — Push base of a branch pushed again before it lands is its remote tip
- A new OpenNext project locks no terser that the advisory covers: In scope — The OpenNext starter replaces the terser 5.46.0 that its minifier pins (GHSA-6jpm-p5cq-9q44) with ^5.51.3
- A new OpenNext project locks no ws that the advisory covers: In scope — The OpenNext starter replaces the ws 8.21.0 that Miniflare pins (GHSA-37g9-w4hg-h9qr) with ^8.23.0, for Miniflare only

## Repository context

Owners:
- `.hooks/ship_actions.py` (`push_base`) picks the diff base of one pushed ref for the pre-push check. Every later check takes that base: the plan checks, the changed-line rules, the secret scan and the local screen evidence check.
- `.agents/starters/opennext/package.json` holds the `overrides` of a new OpenNext project. It already replaces a glob, a sharp and an undici that packages of the template pin.

CI repair in the same PR: the `new project (scaffold-opennext)` check of this PR failed on Ubuntu and on macOS in the same step, on a fault that this change did not cause. Two advisories were published on 2026-12-01.
- terser, GHSA-6jpm-p5cq-9q44, published at 18:35 UTC, 27 minutes before the run. `@opennextjs/aws` 4.2.1 needs `@node-minify/terser` ^10.5.0, whose newest 10 release pins terser 5.46.0. For major 5 the fix is in 5.51.3. The newest `@opennextjs/cloudflare` (1.20.19) needs that chain, so every new OpenNext project fails the vulnerabilities check, and with it every pull request here. The starter now overrides terser to ^5.51.3 at the top level, as it does for glob and sharp. The wrapper only imports `minify` from terser, and the first release of the wrapper with a fixed terser (11.0.1) pins terser 5.51.4 for the same call.
- ws, GHSA-37g9-w4hg-h9qr, published at 18:12 UTC. The two CI runs did not report it; why is not known. A real scaffold on this machine with the terser override alone did: its lock file held ws 8.21.0, which Miniflare pins. For major 8 the fix is in 8.23.0. The starter now overrides ws to ^8.23.0 for Miniflare only, next to the undici override that is already there.

Same cause: `push_base` took the remote tip of the pushed branch as the base whenever that tip was an ancestor of the pushed commit. That is right for a task branch that is pushed again before it lands. It is wrong once the tip has landed on the base branch and the branch name is used again from the new base. For a rebase or squash merge the old tip is no ancestor, and the code already fell through to the merge base with the base branch; `test_push_base_ignores_a_merged_update_branch_left_on_the_remote` covers that. For a merge commit the old tip stays an ancestor, and no test covered it. Searched for other places that take the remote tip of the pushed branch as a base: `replaceable_remote` in `.hooks/update_pr.py` uses it as the lease of the forced push, which is right and stays.

Decision: `push_base` keeps the remote tip as the base only while that tip is not in the base branch (`landed_base`, new). Once it is, the base is the point where the pushed commit leaves the base branch, as this checkout last fetched it. That range holds every commit that the push adds to the base, so nothing goes unchecked. The first form of the fix asked the remote for the tip of the base branch; an existing test, which guards that a repeat push makes no network call, failed on it. So the decision uses the remote-tracking ref of the base branch. A view of the base branch that is behind gives a wider range, never a narrower one, and a base branch that is not known here keeps the old range.
Single source: one function, `landed_base`, next to `push_base`.

Escaped bug: the fault of `push_base` is on `main`; the CI repair answers two advisories that OSV published on 2026-12-01 and is no escaped bug of Hard Eng's code. The gate that should have caught it is the unit test of `push_base` for a merged update branch, which had the rebase case and not the merge commit case. The new case failed first on that code.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the faults that reports from this installed project show to be fixed.

## Acceptance + steps

- [x] Push base ignores an update branch that landed by a merge commit → `tests/test_ship_actions.py::test_push_base_ignores_an_update_branch_that_landed_by_a_merge_commit`
- [x] Push base of a branch pushed again before it lands is its remote tip → `tests/test_ship_actions.py::test_push_base_of_a_branch_pushed_again_before_it_lands_is_its_remote_tip`
- [x] The OpenNext starter replaces the terser 5.46.0 that its minifier pins (GHSA-6jpm-p5cq-9q44) with ^5.51.3 → `tests/test_new_project.py::test_opennext_replaces_the_vulnerable_terser_its_minifier_pins`
- [x] The OpenNext starter replaces the ws 8.21.0 that Miniflare pins (GHSA-37g9-w4hg-h9qr) with ^8.23.0, for Miniflare only → `tests/test_new_project.py::test_opennext_replaces_the_vulnerable_ws_miniflare_pins`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`2df30f835`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- The pre-push hook runs the code of the checkout that pushes. The update that brings this fix is therefore still pushed by the old code and can be refused once more in the same way. Deleting the merged `hard-eng/update` branch on the remote before that update avoids it: the push is then a first push of the branch, which already takes the right base.
- The decision reads the base branch as the checkout last fetched it. When that view is behind the remote, the range can hold commits of the base branch that the checkout has not seen as landed; they are checked again, which is the safe side.
- A push whose old remote tip has landed is now checked from the merge base with the base branch. That range is the old one without the commits that are already in the base branch.
- The terser override moves the minifier of OpenNext to a newer minor release than its wrapper pins, and the ws override does the same for Miniflare. Each stays in the major release that the package was built for. An override is needless once `@opennextjs/aws` needs wrapper 11.0.1 or newer, and once Miniflare pins ws 8.23.0 or newer. Nothing tracks that; a needless override does no harm while the package stays in the same major release.
- A later wrapper built for terser 6, or a later Miniflare built for ws 9, would be held back to the older major release by its override, and could break in a new project. The `new project (scaffold-opennext)` check builds a new project on every pull request, so a broken build shows there; a fault that only shows when the minifier or Miniflare runs would not.
- The two starter tests read the text of the override. They cannot tell whether the package manager obeys it. The proof of that is the real scaffold named under Verification, and the `new project (scaffold-opennext)` check of this PR.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the new merge commit case failed on the old code, which returned the old remote tip (log `pushbase-red.log` of the session); the guard for a branch pushed again passed before and after. A reproduction in a throwaway repository, with the hooks of the release, gave both refusals of the report word for word from the old base, and no refusal from the merge base: an update commit that changes one Hard Eng file, on a base branch that had merged the earlier update by a merge commit and then a task with a screen file. After the change the ship test file passes, 48 of 48, and the twelve test files of push, pre-push and update pass, 303 of 303. On the first form of the fix one of those tests failed, `test_a_policy_without_the_key_runs_the_same_commands_as_before`, because that form added a network call to a repeat push; the final form adds none. A second form failed a test that stands in for Git with a fixed answer, since it took that answer for a commit; the final form takes only a commit id as a base. The independent review gave one finding, taken: the guard test for a branch pushed twice had no remote-tracking ref of the base branch, so it never reached the ancestry check. It now pushes the base branch first, and with the two sides of that check swapped on purpose it fails, as does the merge commit case. The three cases share their setup, since the duplicate check found the first form of the new case to be a copy of the older one. The CI repair: each of the two starter tests failed first, and the starter test file passes, 23 of 23. `release_canary.py HEAD --ci --target scaffold-opennext`, the command of the failed check, was run on this machine on the commit with both overrides and passed its full check. Its log shows the update of the new project moving ws from 8.21.0 to 8.23.1 and terser from 5.46.0 to 5.51.4, and its vulnerabilities check passing: "OSV validated 465 package records; no reported vulnerabilities". Two earlier runs on this machine stopped before their checks, on a fault of the session and not of Hard Eng: the session had put a shim of `node` ahead of the real one on its path. Their new projects were still made. OSV-Scanner, run by hand on the lock file of the first, which had the terser override alone, reported ws 8.21.0; that is how the second advisory was found. Run by hand on the lock file of the second, which had both overrides, it reported no issue. The wrapper of the minifier, run once by hand with terser 5.51.4, minified a small function.
E2E: N/A — no interactive journey; the tests run real Git repositories with a real remote.
Real service: N/A — no outside service; the check reads Git objects and one remote ref of a local remote.
Retro: A base that is right for one way of merging was tested for that way alone. A test of a Git range should cover each way a branch can land: merge commit, rebase and squash.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
