# A review round after new code is open for that code, not closing

Status: Complete

## Outcome + scope

`challenge` runs a closing round only when every code file that changed since the last review is one that review cited. When the change since that review holds another code file, the round is open, so code that no round has opened gets an open review. Plan files, other Markdown files and tests do not make a round open. A change that `git diff` cannot read, such as a review of a commit that a rewrite dropped, also gives an open round. An open round starts its focus at the head of the last open round, not at a closing round's head, since a closing round only checks old points. Non-goal: same-model results (#940).

## Sources + coverage

Sources: hard-eng issue #1093 with its 2 comments, read in full
Reviewer: N/A — one source.
Deliverables: None

- When the change since the last open round holds code beyond the fixes for its points, run the next round as open: In scope — A round after a code file the last review never cited is open
- Proof: the reproduction as a failing test: In scope — A round after a code file the last review never cited is open
- Near miss: a closing round over fix-only commits: In scope — A round after fixes to the cited files stays closing
- Start an open round's focus at the head of the last open round: In scope — An open round after a closing round starts its focus at the last open round
- The rebase case (comment of 9 Dec), where a rebase brings code that the last review never cited, so the round is open: In scope — A round after a code file the last review never cited is open
- The joined-branches case (comment of 10 Dec): In scope — A round after a code file the last review never cited is open

## Repository context

Owners: `challenge_bundle` prepares the open and closing bundles and now decides which kind a round is; `challenge.prompt_for`, `closing_prompt` and `save` ask it.
Same cause: `closing_points` read only the last review's verdict, never what changed after it.
Single source: `challenge_bundle.closing_points` gives the one answer to the prompt and to the saved record.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults; every change gets an open review.

Review declined: .hooks/challenge_bundle.py:49 .hooks/challenge_carry.py:266 a submodule set to `ignore = all` whose pin changes in a fix-only follow-up is left out of the changed-file listing, so the round stays closing :: it needs both that submodule setting and a pin bump inside a review fix; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).
Review declined: .hooks/challenge.py:629 a newest review over 8,000 bytes makes the next open round focus from the branch point, so the bounded bundle may fill with older changes before the fixes :: the 8,000-byte fallback is on develop unchanged, it widens the focus instead of hiding code, and the reviewer still reads any file; a closing review that long is rare, and the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).
Review declined: .hooks/challenge.py:118 .hooks/challenge.py:758 `challenge --base <clean closing commit>` limits the eligible files to the range after that commit :: an explicit `--base` names a revision with its own completed review, so the caller asks for the changes after that revision only; plain `challenge`, the form that the ship steps name, takes the focus from the last open review; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).
Review declined: .hooks/challenge_bundle.py:49 Git's rename detection lists only the new path, so a fix that moves a production helper into `tests/` keeps the round closing :: it needs a review fix that moves production code into a test folder; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).
Review declined: .hooks/challenge.py:632 after a rebase rewrites the last open review's commit, the bundle starts at the branch point while the assignment names the old review commit :: the bundle then holds more of the branch, not less, and the reviewer still reads any file; a rebase that drops the review history gives a full open round, as on this branch; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).

## Acceptance + steps

- [x] A round after a code file the last review never cited is open → `tests/test_challenge_closing_scope.py::test_a_round_after_new_code_is_open`: failed before the fix, passes after it.
- [x] A round after fixes to the cited files stays closing → `tests/test_challenge_closing_scope.py::test_a_round_after_fixes_to_the_cited_files_stays_closing`: passes. Nine older tests made their "repair" in a file the review never cited; they now fix the cited file through one `repair` helper, and still prove the closing round.
- [x] An open round after a closing round starts its focus at the last open round → `tests/test_challenge_closing_scope.py::test_an_open_round_after_a_closing_round_focuses_from_the_last_open_round`: failed first (focus at the closing round head), then 268 challenge tests and 465 prompt reader tests passed; Semgrep 0 findings.

- [x] Long closing reviews that fill the review history do not move an open round's focus back to the branch point → `tests/test_challenge_closing_scope.py::test_an_open_round_after_long_closing_rounds_focuses_from_the_last_open_round`: failed first (focus at the branch point), then 240 challenge tests passed.
- [x] A plain round after a clean closing round lists the files fixed before it → `tests/test_challenge_closing_scope.py::test_a_plain_round_after_a_clean_closing_round_lists_the_fixed_files`: failed first (the range started at the clean closing round's commit), passes after `clean_start` skips a closing record.
- [x] The challenge reference states when a round is closing → N/A — an agent judge run, not a test: agent question case `closing-round-scope` with `--judge`: PASS on Claude and on Codex; the Writing Great Skills Reader's points were fixed first.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

A round after a rebase is open, which costs one more model review than a closing round. A fix that edits a file the review did not cite, such as a shared helper, makes the round open; the open round reviews the fix again. Undo: revert the commits.

## ux_reference

N/A — no visible UI; the kind of a review round.

## Verification

Result: Passed
Evidence: The 50 test files that name challenge or closing rounds: 1,675 passed.
E2E: N/A — a command's round choice, proved by tests on a real Git repository with saved reviews.
Real service: N/A — no outside service is called.
AI calls: N/A — the tests save review records; no model runs.
Retro: repeat failure, three times (9 and 10 Dec, and this branch on 11 Dec): code added after a review went out with only a closing round; this check removes it.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
