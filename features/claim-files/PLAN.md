# The Trello coordinator claim carries only its own named files, and a refused push shows Git's reason

Status: Complete

## Outcome + scope

The claim commit takes only the files the coordinator owns, named in one place: `handover.md`, `posted.log` and `state.json`. A worker log or note in the state folder never goes in, so one large log can no longer block every `finish` (#1321). When `origin` refuses the claim push, or cannot be reached, the error holds Git's own text. `restore` brings back the same named files, and an old claim commit that holds other files restores only the named ones. Non-goals: a size limit on the named files, and moving worker notes between machines.
Journeys: N/A — Hard Eng has no app UI; only the claim commit and two error texts change.

## Sources + coverage

Sources: issue #1321, read in full; the coordinator's brief of 14 Dec 2026, read in full.
Reviewer: a second reader on 14 Dec 2026, given only the two sources and this plan: 11 of 18 points covered. Repaired: the branch, base and PR target are named under Delivery; the new test file and its reason are named in Verification; the Complete, review and PR text results are recorded in Verification. The other gaps were this Reviewer line and the steps still to run when it read the plan.
Deliverables: None

- The claim takes only named files: In scope — A large stray log in the state folder stays out of the claim tree
- A refused push shows Git's text: In scope — A refused claim push shows Git's refusal text
- Restore keeps working on old claims: In scope — an old claim with extra files restores only the named files
## Repository context

Owners: `trello_board.state` writes `state.json` and `posted.log`, and now names the coordinator's memory files once; `trello_board.claim` builds, pushes and restores the claim commit.
Same cause: every claim call to Git that failed dropped Git's text: `remote_sha` ("origin could not be reached"), `hold` ("could not be taken"), `fetch_commit` and `plumbing`; each now carries it. `restore` picked files by suffix the same way; it now takes only the named files. No other code picks state-folder files by suffix. The review also found that the privacy check read `origin`'s fetch URL while the push goes to every push URL; it now reads all push URLs and counts more than one as not private.
Single source: `state.MEMORY_FILES`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief of 14 Dec 2026 under the owner's standing goal: fix the open faults.

Review declined: .agents/skills/trello-coordinator/scripts/trello_board/claim.py:211 show a mirror's refusal when the first claim reaches the main push URL :: an `origin` with more than one push URL never gets memory, the claim on the main URL is real and held, and the next `finish` that saves shows the mirror's refusal text; `check` only takes or confirms the claim

## Acceptance + steps

- [x] Regression: A large stray log in the state folder stays out of the claim tree, and an old claim with extra files restores only the named files → `tests/test_trello_claim_files.py::test_only_the_named_memory_files_travel_in_the_claim` fails before the fix in `.agents/skills/trello-coordinator/scripts/trello_board/claim.py` and passes after
- [x] Regression: A refused claim push shows Git's refusal text → `tests/test_trello_claim_files.py::test_a_refused_claim_push_shows_the_git_refusal` fails before the fix in `.agents/skills/trello-coordinator/scripts/trello_board/claim.py` and passes after
- [x] Regression: An unreachable origin shows Git's text → `tests/test_trello_coordinator.py::test_an_unreachable_origin_stops_the_run` fails before the fix in `.agents/skills/trello-coordinator/scripts/trello_board/claim.py` and passes after
- [x] Regression: A refused first claim, a failed claim fetch and a failed claim read show Git's text → `tests/test_trello_claim_files.py::test_a_refused_first_claim_shows_the_git_refusal` and `tests/test_trello_claim_files.py::test_a_failed_claim_read_shows_the_git_text` fail before the fix in `.agents/skills/trello-coordinator/scripts/trello_board/claim.py` and pass after
- [x] Regression: A public push URL beside a private fetch URL, or as a second push URL, keeps memory home → `tests/test_trello_coordinator.py::test_only_a_github_remote_can_be_private` fails before the fix in `.agents/skills/trello-coordinator/scripts/trello_board/claim.py` and passes after
- [x] The commands reference names the three memory files instead of the suffix rule, and says `takeover` replaces only those and memory goes only to a private push URL → N/A — rule text, read by `tests/test_trello_health.py` and `tests/test_skill_links.py` and checked by the shipped-format gate

## Baseline + execution

Result: Passed
Evidence: 2026-12-14, the test commit on develop 7535ca05d with no fix: all three tests fail by assertion (the claim tree held `check.log` and `worker-notes.md`; the push error was only "origin refused the claim push"; the reach error was only "origin could not be reached").
Execution: The task owner, this session.

## Risks + recovery

A worker note that used to travel with the claim now stays on its machine; workers keep their notes in their own worktree or thread, and the coordinator's own record is `handover.md`. Undo: revert the commits.

## ux_reference

N/A — no visible UI.

## Verification

Result: Passed
Evidence: the new tests sit in a new file, `tests/test_trello_claim_files.py`, because both existing claim test files were at 997 and 999 of the 1,000 lines a file may hold; the claim test helpers moved once into `tests/trello_fixtures.py` so both files share one copy. After the review fixes, `tests/test_trello_claim_files.py`, `test_trello_coordinator.py`, `test_trello_board.py`, `test_trello_health.py`, `test_skill_links.py` and `test_instruction_text.py`: 266 passed and 1 failed on a Git wording the test had guessed; the test now matches the object name in Git's text, and the claim file tests pass (4 passed). ruff, format and pyrefly pass on every changed Python file. The first Complete check passed every code gate and refused only this plan (second reader, coverage words). `challenge --local` at 60c269445 found five points, all fixed above: Git's text on the first claim and on a failed fetch or read, the push URL privacy check, the `takeover` reference entry, and the restore cleanup through `memory_files`. The closing review at ef409de46 found one more point, fixed with a failing test first: `git push origin` sends to every push URL, so a second, public push URL now counts as not private; the claim tests pass (143 passed). The second Complete check refused only the commit order: the review-round tests came after the first fix to `claim.py`, so the branch was rebuilt as plan, tests, fix and reference text, with the same final files. After the rebase onto develop af2ea92d6, the review at 9b0dd4859 found that `gh` was asked about `owner/repo` alone, so `GH_HOST` could point it at another server; it now asks about `github.com/owner/repo`, with a failing test first (49 claim tests passed). Its second point is declined above. `pr-text --body-file` passes. Complete and the closing review on the final head: recorded on the PR.
E2E: N/A — the claim is proved through the real `trello.py` commands against a local bare `origin`.
Real service: N/A — GitHub's 100 MB refusal is stood in for by a `pre-receive` hook that refuses the push.
AI calls: N/A — no AI call.
Retro: escaped bug from the base branch; the gate that should have caught it is the claim tests, which only ever put the coordinator's own files in the state folder. The new cases at that gate put a stray log and worker note there, and refuse a push at `origin`; each fails on the revision with the bug.
Delivery target: Merge
Delivery: Pending — branch `fix/claim-files-1321` from develop 7535ca05d; a PR into develop with `Closes #1321`.
