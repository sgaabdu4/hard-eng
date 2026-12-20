# The error of a failed reviewer

Status: Ready

## Outcome + scope

`challenge` and the look reviewer show the real error of a failed reviewer run, classify a quota, sign-in or connection failure, and write its delay record for every failed attempt, the host session's own reviewer included. Not in scope: the Antigravity failure forms (not installed here).
Journeys: N/A — `challenge` and `look` are command-line steps; no app screen or message changes.

## Sources + coverage

Sources: [#1365](https://github.com/sgaabdu4/hard-eng/issues/1365) read in full, with its design note of 20 Dec 2026; the round 4 review of the earlier batch read in full, its two lines on `.hooks/challenge.py:668` and `tests/test_challenge_quiet.py:169`; the coordinator's builder brief of 20 Dec 2026 read in full; the sections on ends, flow, commands and report of the batch 4 brief, which the builder brief names as part of the task, read in full.
Reviewer: A second reader (opus, given only the three sources and the plan) found 5 kinds of gaps. Accepted: the two round 4 lines on `.hooks/challenge_host.py` get a Later row (1.1); the hook paths that run the changed code get a row (1.2); the red-test proof row states the call-time rule and its pass lines (1.3); the host row names every failed attempt of `challenge`, the earlier ones too (1.4); Execution names the pick order, the picks left out, the plan stage of the runs and the steps not taken (1.5); the Antigravity row quotes the brief words that close the design and says no source names Antigravity (2.1); the rows from the batch 4 brief name it, and Sources lists its sections (2.2, 3, 4.1). Answered: the coordinator's rule for the Later form needs the standing words of `docs/adr/0003-the-codebase-is-the-agents-own.md` beside the brief's own words (2.1).
Deliverables: None.

- One owner for the error text of a failed reviewer run, used by `challenge` and the look reviewer (#1365, suggestion 1; design note 1): In scope — one reader in `.hooks/challenge_quiet.py` gives the error of a failed reviewer run to `challenge` and to the look reviewer
- The error read from stdout as well as stderr, for each reviewer's output format (#1365, suggestion 2; design note 1): In scope — the reason names the error that stdout holds for Claude text, Claude stream-json and Codex JSON, and the last stderr line that is no warning for Codex text, whose stdout is empty
- A warning on stderr is never shown as the failure (#1365, problem): In scope — a stderr warning is never the reason
- A test per reviewer with a failure on stdout and a warning on stderr; `failure_kind` classifies a quota and a sign-in failure (#1365, suggestion 3 and effect 2): In scope — a quota, a sign-in and a connection failure each write the delay record of their kind
- The Antigravity output form (#1365, suggestion 2, "for each reviewer's output format"): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator ruled on 20 Dec 2026: "This is its own branch, with a closed design." Open: no source names Antigravity, and the four closed points of the design name no Antigravity form; it is not installed on this machine, so its real failure output was not read and no test row holds it.
- The word list covers a weekly limit, an invalid API key and an expired sign-in token (design note 3): In scope — the classifier covers "You've hit your weekly limit", "Invalid API key" and "OAuth token has expired"
- Every failed attempt goes through the one recorder in `look`: an earlier attempt and the last attempt (design note 2): In scope — every failed look reviewer attempt records its failure through `note_reviewer_failure`, the last attempt too
- The two round 4 lines on `.hooks/challenge_host.py:390` and `:602`, the empty change (#1425): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator ruled on 20 Dec 2026: "its lines on `.hooks/challenge.py:668` and `tests/test_challenge_quiet.py:169` are yours" Open: they belong to #1425.
- Every failed attempt goes through the one recorder in `challenge`: an earlier attempt and the last attempt, which is the host session's own reviewer; the final failure of the host's own reviewer is classified and recorded through the same recorder as every other attempt (design note 2; round 4 review, `.hooks/challenge.py:668`; builder brief): In scope — the final failure of the host's own reviewer is classified and recorded through the same recorder as every other attempt
- Each test of the printed reason asserts the complete printed line of `challenge`, not a prefix; in the Codex case the warning comes after the error (design note 4; round 4 review, `tests/test_challenge_quiet.py:169`; builder brief): In scope — each test of the printed reason asserts the complete printed line of `challenge`, not a prefix
- No new module, option, check or printed line beyond the failure reason line (builder brief, "Nothing else changes."): In scope — No new module, option, check or printed line beyond the failure reason line
- No hook becomes slower (batch 4 brief, ends): In scope — No hook entry makes more calls than before
- Say which hook paths run the changed code (builder brief): In scope — the hook paths that run the changed code are named
- No check becomes weaker; the tests that prove the old stops still stop (batch 4 brief, ends): In scope — The old stops pass unchanged
- A test file that holds a `Regression:` test loads on the code before its fix (builder brief): In scope — each test file loads on every pre-fix tree
- No project, client or person name and no local path in a test, the plan, a commit message or a fixture (batch 4 brief, ends): In scope — The branch names no project, client or person and holds no local path
- Dead old code removed only in touched functions, with proof (batch 4 brief, ends): In scope — Dead code is removed only in the functions the fix touches
- A failing assertion prints no mapping built from the process environment (batch 4 brief, flow): In scope — No assertion of the new tests prints a mapping built from the process environment
- At most 16 commits (builder brief): In scope — The branch holds at most 16 commits

## Repository context

Owners: `.hooks/challenge.py` (`review`, `challenge`, `note_reviewer_failure`); `.hooks/challenge_quiet.py` (`FAILURE_WORDS`, now also `failure_text` and `failure_kind`); `.hooks/look_reviewer.py` (`run_reviewer`, `run_first_reviewer`). Real failure output of Claude (text and stream-json) and Codex (text and JSON) was captured on this machine with a model name that does not exist.
Same cause: `review` reads the last stderr line, and `failure_message` in the look reviewer reads only a Codex `error` object, so a Claude stream-json `result` error is missed there too. `challenge` skips the recorder when the failed reviewer is the host, and `run_first_reviewer` skips it for its last attempt. Searched `.hooks/` for `stderr.strip().rpartition`, `failure_message` and `note_reviewer_failure(`: no other copy and no other caller.
Single source: The failure text and kind live in `.hooks/challenge_quiet.py` beside `FAILURE_WORDS`; `failure_message` of `.hooks/look_reviewer.py` is merged into it. `note_reviewer_failure` of `.hooks/challenge.py` stays the one recorder.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026: "This is its own branch, with a closed design. A coordinator reviews, pushes and opens the pull request."

## Acceptance + steps

- [ ] Regression: one reader in `.hooks/challenge_quiet.py` gives the error of a failed reviewer run to `challenge` and to the look reviewer; in `challenge`, the reason names the error that stdout holds for Claude text, and the last stderr line that is no warning for Codex text, whose stdout is empty; a stderr warning is never the reason; a quota, a sign-in and a connection failure each write the delay record of their kind → `tests/test_challenge_quiet.py::test_a_failed_reviewer_names_its_stdout_error_not_its_stderr_warning_and_is_delayed` fails on develop and passes after the change to `.hooks/challenge.py`, `.hooks/challenge_quiet.py` and `.hooks/look_reviewer.py`.
- [ ] Regression: every failed attempt goes through the one recorder in `challenge`, the earlier ones as the first Regression row shows, and the final failure of the host's own reviewer is classified and recorded through the same recorder as every other attempt; `challenge --local` with one installed reviewer that is also the host, which exits 1 with a quota line on stdout, leaves its delay record → `tests/test_challenge_quiet.py::test_a_host_that_is_the_only_reviewer_and_fails_is_delayed_by_a_local_challenge` fails on develop and passes after the change to `.hooks/challenge.py`.
- [ ] Logic: the look reviewer reads the same error; with the first Regression row, the reason names the error that stdout holds for Claude text, Claude stream-json and Codex JSON, and the last stderr line that is no warning for Codex text, whose stdout is empty; for the look reviewer, the stderr warning is not the reason, and the failure writes its delay record → `tests/test_challenge_quiet.py::test_a_failed_look_reviewer_names_the_error_of_its_stream_and_is_delayed` fails before the change and passes after it.
- [ ] Logic: the classifier covers "You've hit your weekly limit", "Invalid API key" and "OAuth token has expired" through the one word list `FAILURE_WORDS`; each gives its kind and a delay record → `tests/test_challenge_quiet.py::test_a_failed_reviewer_names_its_stdout_error_not_its_stderr_warning_and_is_delayed` fails before the change for the three messages and passes after it.
- [ ] Logic: every failed look reviewer attempt records its failure through `note_reviewer_failure`, the last attempt too; the tests drive `run_first_reviewer` and read the delay record that it wrote, when the host is the only reviewer and fails, and when earlier attempts fail and the last one fails → `tests/test_challenge_quiet.py::test_a_failed_look_reviewer_names_the_error_of_its_stream_and_is_delayed` and `tests/test_challenge_quiet.py::test_each_failed_look_reviewer_attempt_is_delayed_the_last_one_too` fail before the change and pass after it.
- [ ] Logic: each test of the printed reason asserts the complete printed line of `challenge`, not a prefix; the Codex fake prints its warning after the error → `tests/test_challenge_quiet.py::test_a_failed_reviewer_names_its_stdout_error_not_its_stderr_warning_and_is_delayed` passes, and fails in a one-off run with the error text dropped from the printed line.
- [ ] The old stops pass unchanged: `tests/test_challenge_quiet.py::test_a_reviewer_that_prints_a_quota_line_and_goes_quiet_counts_as_a_quota_failure`, `tests/test_challenge_quiet.py::test_a_hung_quota_reviewer_is_never_counted_clean_when_every_reviewer_fails` and `tests/test_look.py::test_look_falls_back_when_the_other_agent_cannot_run` pass.
- [ ] No new module, option, check or printed line beyond the failure reason line → N/A — read in the whole branch diff at the end; the result is in Verification.
- [ ] No hook entry makes more calls than before: the fix runs only in `challenge` and `look` → N/A — a count and timing run, not a test, which the coordinator runs.
- [ ] the hook paths that run the changed code are named → N/A — a search of `.hooks/` for the callers of the changed functions; the paths are in Verification.
- [ ] each test file loads on every pre-fix tree: a test reads a name that a fix adds at call time, not at load time, so each `Regression:` test fails on an assertion, exit 1, on the tree before its fix → N/A — `red_proof.py` lays the head's test files over the tree before each fix commit; each line starts with `RED` and the last line is `bad: 0`; its lines are in Verification.
- [ ] The branch names no project, client or person and holds no local path in a test, this plan, a commit message or a fixture → N/A — read in the whole branch diff and `git log` at the end; the result is in Verification.
- [ ] Dead code is removed only in the functions the fix touches, each with a search that finds no other caller → N/A — the removed names and the searches are in Verification.
- [ ] No assertion of the new tests prints a mapping built from the process environment → N/A — read in the test diff: each assertion compares one value.
- [ ] The branch holds at most 16 commits → N/A — `git rev-list --count origin/develop..HEAD` at the end; the count is in Verification.

## Baseline + execution

Result: Passed
Evidence: Branch made from develop `5dc761adb`; `python3 .hooks/hard-eng.py check --plan-stage Ready --base origin/develop` on this plan: passed before the plan commit. Real failure output of the reviewer programs: Claude text gives `API Error: 400 unknown provider for model …` on stdout and only notices on stderr; Claude stream-json gives a `result` row with `is_error: true`; Codex text gives `ERROR: …` as the last stderr line and nothing on stdout; Codex JSON gives a `turn.failed` row with `error.message`.
Execution: One builder (this session), branch `fix/reviewer-failure-1365`. Order: this plan; the two red Regression tests, one commit each, as the regression-first check refuses a test added after any commit that changes a file its row names; `failure_kind` moves beside `FAILURE_WORDS` in `.hooks/challenge_quiet.py`, which gives `.hooks/challenge.py` room under 1,000 lines; the reader fix; for the word list and the last look attempt a red test commit and its fix commit; the fix of the host's own record; the test commit for the complete printed line. The seven commits of the first attempt are picked again in an order that keeps each test commit before its fix commit; no #1425, #1361 or #1483 commit is picked. The static and quick runs use `--plan-stage Ready`. No rebase, no push and no review start here. The coordinator runs `challenge`, the rest shard and the hook timing.

## Risks + recovery

- A failed text run that printed answer text before it failed shows the last line of that text as its error.
- The real Claude quota, sign-in and connection texts were not captured here; the tests use texts that `FAILURE_WORDS` holds.
- A failed host reviewer now writes a delay record too, so the next session of another host tries that reviewer after the rest; the record never grants a review, and a delayed reviewer is still tried when the others fail.
- The judge of the agent checks in `tests/agent_checks.py` keeps its own pattern for these messages; a hook cannot import a test file, so it is not merged with `FAILURE_WORDS`.

## ux_reference

N/A — no screen changes; `challenge` and `look` are command-line steps.

## Verification

Result: Pending
Evidence: Red first, each red test failed before its fix: on develop code, the 3 Claude rows of the stdout-error test and the 3 Claude rows of the look test, while their Codex rows passed, as the Codex fake then printed its warning before the error, and the host test, red on its `is_file` assertion; after the reader fix only the host test stayed red, as the guard skipped the recorder; the word list rows, 6 red before their fix; the look rows and the last-attempt test, 7 red before their fix; after the host fix all 25 tests of `tests/test_challenge_quiet.py` pass. The complete-line test passes, and two one-off runs kept out of the tree fail all 12 rows: one drops the error text from the printed line, one reads the last stderr line as before, which the Codex warning after the error breaks. Red-test proof against the branch point `5dc761adb`: `RED` for both Regression tests, on the tree before the `failure_kind` move, exit 1 with 12 and 1 failed; `bad: 0`. Focused tests after the host fix: the 22 test files that name a changed function, 658 passed. Picks: the seven commits of the first attempt, in their order; the look test pick keeps one `only_installed`, which also puts the test seal folder on the path. Real tool compare: 4 real failure outputs (Claude text and stream-json, Codex text and JSON); `failure_text` gives the real error for 4 of 4. Dead code: `failure_message` of `.hooks/look_reviewer.py` is removed; a search of `.hooks/` and `tests/` finds no user. Line counts: `.hooks/challenge.py` 982, `.hooks/challenge_quiet.py` 93, `.hooks/look_reviewer.py` 323, `tests/test_challenge_quiet.py` 264. Hook paths: the changed code runs only in the `challenge` command (`host_review`, `challenge`, `review`, `note_reviewer_failure`) and the `look` commands (`run_reviewer`, `run_first_reviewer`, through `look`, `look_critique`, `look_dispute` and `look_repair`); no Stop, pre-push, session or guard hook reaches it. The branch adds no module, option, check or printed line; no new test names a person, project or local path, and no assertion prints a mapping built from the process environment.
E2E: N/A — no user journey; the tests drive `challenge`, `look` and git on fixture repositories.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: (1) A fault on develop (#1365), past every gate on its PR; the gate that should have caught it is the test suite → the Regression rows' tests, each red on develop: `tests/test_challenge_quiet.py::test_a_failed_reviewer_names_its_stdout_error_not_its_stderr_warning_and_is_delayed` and `tests/test_challenge_quiet.py::test_a_host_that_is_the_only_reviewer_and_fails_is_delayed_by_a_local_challenge`; no new rule text and no new check, as the brief asks. (2) The first attempt's test checked the printed reason by its start only, and the Codex fake printed its warning first, so the old reading still passed → None — the complete-line test, proved by two one-off runs. (3) The look test pick merged with no conflict and left two helpers of one name → None — read in the diff after the pick.

Delivery target: Merge
Delivery: Pending — required remote proof.
